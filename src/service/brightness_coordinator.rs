use std::sync::Arc;

use tracing::warn;

use crate::config::AppConfig;
use crate::model::{
    AppError, BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus, ScheduleEntry, UserSettings,
};
use crate::ports::{AutostartGateway, DisplayBackend, SettingsRepository};
use crate::service::scheduler::TimeOfDayScheduler;

// Tüm monitör parlaklık, bağlı mod, zamanlayıcı ve ayar akışını yöneten servis
// Application coordinator orchestrating monitors, linked mode, schedules, and settings
pub struct BrightnessCoordinator {
    backend: Arc<dyn DisplayBackend>,
    settings_repo: Arc<dyn SettingsRepository>,
    autostart: Arc<dyn AutostartGateway>,
    config: AppConfig,
    monitors: Vec<MonitorInfo>,
    settings: UserSettings,
}

impl BrightnessCoordinator {
    pub fn new(
        backend: Arc<dyn DisplayBackend>,
        settings_repo: Arc<dyn SettingsRepository>,
        autostart: Arc<dyn AutostartGateway>,
        config: AppConfig,
    ) -> Result<Self, AppError> {
        let mut settings = settings_repo.load()?;
        // Başlangıçta kayıt defterindeki gerçek otomatik başlatma durumuyla senkronize et
        // Reconcile stored autostart flag with the actual Windows Registry state on startup
        match autostart.is_enabled() {
            Ok(actual) => settings.autostart = actual,
            Err(err) => {
                warn!(error = %err, "failed to query OS autostart state; keeping stored setting");
            }
        }
        Ok(Self {
            backend,
            settings_repo,
            autostart,
            config,
            monitors: Vec::new(),
            settings,
        })
    }

    pub fn monitors(&self) -> &[MonitorInfo] {
        &self.monitors
    }

    pub fn settings(&self) -> &UserSettings {
        &self.settings
    }

    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    // Donanımdan monitörleri yeniden keşfederken kullanıcı ofsetlerini korur
    // Refreshes hardware monitor list while preserving configured per-monitor offsets
    pub fn refresh_monitors(&mut self) -> Result<&[MonitorInfo], AppError> {
        let discovered = self.backend.discover_monitors()?;
        self.monitors = discovered;
        Ok(&self.monitors)
    }

    // Bağlı mod açıksa tüm çevrimiçi monitörleri, kapalıysa yalnızca hedef monitörü günceller
    // Updates all online monitors when linked, or only the target monitor when unlinked
    pub fn set_monitor_brightness(
        &mut self,
        id: &MonitorId,
        target: BrightnessLevel,
    ) -> Result<(), AppError> {
        let clamped = self.clamp_to_config(target);
        if self.settings.linked {
            return self.set_linked_brightness(clamped);
        }
        let idx = self.find_monitor_idx(id)?;
        self.apply_single_monitor(idx, clamped)
    }

    // Kontrast her zaman monitöre özeldir; bağlı moddan etkilenmez ve sınırlandırılır
    // Contrast is always per-monitor (never linked), clamped to configured bounds
    pub fn set_monitor_contrast(
        &mut self,
        id: &MonitorId,
        target: BrightnessLevel,
    ) -> Result<(), AppError> {
        let clamped = self.clamp_to_config(target);
        let idx = self.find_monitor_idx(id)?;
        match self.backend.set_contrast(id, clamped) {
            Ok(()) => {
                self.monitors[idx].contrast = Some(clamped);
                self.monitors[idx].status = MonitorStatus::Online;
                Ok(())
            }
            Err(err) => {
                warn!(monitor = %id, error = %err, "monitor contrast write failed");
                self.monitors[idx].status = MonitorStatus::Recovering;
                Err(err)
            }
        }
    }

    // Aktif monitörlere ofset ve yapılandırma sınırlarını koruyarak parlaklık uygular
    // Applies brightness across all non-offline monitors with per-monitor offsets and config bounds
    pub fn set_linked_brightness(&mut self, target: BrightnessLevel) -> Result<(), AppError> {
        let base = self.clamp_to_config(target);
        let min = self.config.brightness.min_brightness;
        let max = self.config.brightness.max_brightness;

        self.apply_to_active_monitors(|monitor, offsets| {
            let offset = offsets.get(&monitor.id).copied().unwrap_or(0);
            base.apply_delta(i16::from(offset), min, max)
        })
    }

    pub fn toggle_linked(&mut self, linked: bool) -> Result<(), AppError> {
        let mut next = self.settings.clone();
        next.linked = linked;
        self.settings_repo.save(&next)?;
        self.settings = next;
        Ok(())
    }

    // Tüm aktif monitörleri verilen adım farkı kadar güvenli biçimde kaydırır
    // Steps all non-offline monitors by relative delta while clamping to configured bounds
    pub fn step_all(&mut self, delta: i16) -> Result<(), AppError> {
        let min = self.config.brightness.min_brightness;
        let max = self.config.brightness.max_brightness;
        self.apply_to_active_monitors(|monitor, _| monitor.brightness.apply_delta(delta, min, max))
    }

    // Bağlı mod açık olsa bile yalnızca hedef monitörün parlaklığını adım kadar değiştirir
    // Steps only the specified monitor by relative delta, intentionally bypassing linked mode
    pub fn step_monitor_individual(&mut self, id: &MonitorId, delta: i16) -> Result<(), AppError> {
        let idx = self.find_monitor_idx(id)?;
        let min = self.config.brightness.min_brightness;
        let max = self.config.brightness.max_brightness;
        let next = self.monitors[idx].brightness.apply_delta(delta, min, max);
        self.apply_single_monitor(idx, next)
    }

    // Kayıt defteri geçidini ve kalıcı ayarları birlikte senkronize eder
    // Synchronizes Windows autostart registry gateway and persisted user settings
    pub fn set_autostart(&mut self, enabled: bool) -> Result<(), AppError> {
        self.autostart.set_enabled(enabled)?;
        let mut next = self.settings.clone();
        next.autostart = enabled;
        self.settings_repo.save(&next)?;
        self.settings = next;
        Ok(())
    }

    pub fn update_settings(&mut self, next: UserSettings) -> Result<(), AppError> {
        self.settings_repo.save(&next)?;
        self.settings = next;
        Ok(())
    }

    // Yeni bir zaman dilimi geldiyse tüm çevrimiçi monitörlere takvim parlaklığını uygular
    // Applies scheduled brightness to all online monitors when a new schedule slot is due
    pub fn apply_due_schedule(
        &mut self,
        scheduler: &mut TimeOfDayScheduler,
    ) -> Result<Option<ScheduleEntry>, AppError> {
        let Some(due) = scheduler.evaluate(&self.settings.schedules) else {
            return Ok(None);
        };
        self.set_linked_brightness(due.brightness)?;
        Ok(Some(due))
    }

    fn find_monitor_idx(&self, id: &MonitorId) -> Result<usize, AppError> {
        self.monitors
            .iter()
            .position(|monitor| &monitor.id == id)
            .ok_or_else(|| AppError::BrightnessWrite {
                monitor: id.to_string(),
                reason: "monitor not found".to_string(),
            })
    }

    fn clamp_to_config(&self, target: BrightnessLevel) -> BrightnessLevel {
        BrightnessLevel::clamped(
            target.value(),
            self.config.brightness.min_brightness,
            self.config.brightness.max_brightness,
        )
    }

    // Kısmi donanım hatalarında diğer monitörlerin güncellenmesini engellemez; Recovering monitörleri yeniden dener
    // Isolates per-monitor hardware failures and retries Recovering monitors so they can return Online
    fn apply_to_active_monitors<F>(&mut self, mut compute_target: F) -> Result<(), AppError>
    where
        F: FnMut(&MonitorInfo, &std::collections::BTreeMap<MonitorId, i8>) -> BrightnessLevel,
    {
        let targets: Vec<(usize, BrightnessLevel)> = self
            .monitors
            .iter()
            .enumerate()
            .filter(|(_, monitor)| monitor.status != MonitorStatus::Offline)
            .map(|(idx, monitor)| (idx, compute_target(monitor, &self.settings.per_monitor_offsets)))
            .collect();

        let mut failures = Vec::new();
        for (idx, level) in targets {
            if let Err(err) = self.apply_single_monitor(idx, level) {
                failures.push(err.to_string());
            }
        }

        if failures.is_empty() {
            return Ok(());
        }
        Err(AppError::BrightnessWrite {
            monitor: format!("{} monitor(s)", failures.len()),
            reason: failures.join("; "),
        })
    }

    fn apply_single_monitor(
        &mut self,
        idx: usize,
        level: BrightnessLevel,
    ) -> Result<(), AppError> {
        let id = self.monitors[idx].id.clone();
        match self.backend.set_brightness(&id, level) {
            Ok(()) => {
                self.monitors[idx].brightness = level;
                self.monitors[idx].status = MonitorStatus::Online;
                Ok(())
            }
            Err(err) => {
                warn!(monitor = %id, error = %err, "monitor brightness write failed");
                self.monitors[idx].status = MonitorStatus::Recovering;
                Err(err)
            }
        }
    }
}
