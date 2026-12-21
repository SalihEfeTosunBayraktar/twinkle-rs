use std::sync::Arc;

use tracing::{debug, warn};

use crate::config::AppConfig;
use crate::model::{
    AppError, BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus, UserSettings,
};
use crate::ports::{AutostartGateway, DisplayBackend, SettingsRepository};
use crate::service::coordinator_settings::repair_autostart;
use crate::service::coordinator_profiles::ProfileState;
use crate::service::override_stack::OverrideStack;
use crate::service::ramp::Ramp;

// Tüm monitör parlaklık, bağlı mod, zamanlayıcı ve ayar akışını yöneten servis
// Application coordinator orchestrating monitors, linked mode, schedules, and settings
pub struct BrightnessCoordinator {
    pub(super) backend: Arc<dyn DisplayBackend>,
    pub(super) settings_repo: Arc<dyn SettingsRepository>,
    pub(super) autostart: Arc<dyn AutostartGateway>,
    pub(super) config: AppConfig,
    pub(super) monitors: Vec<MonitorInfo>,
    pub(super) settings: UserSettings,
    // Sürmekte olan zamanlı/boşta geçiş / In-flight scheduled or idle ramp
    pub(super) ramp: Option<Ramp>,
    // Geçici geçersiz kılma katmanları / Temporary override layers
    pub(super) overrides: OverrideStack,
    // Uygulama profili durumu (Q25) / App profile state (Q25)
    pub(super) profiles: ProfileState,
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
            Ok(actual) => {
                settings.autostart = actual;
                if actual {
                    repair_autostart(autostart.as_ref());
                }
            }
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
            ramp: None,
            overrides: OverrideStack::default(),
            profiles: ProfileState::default(),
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
        self.begin_manual_change();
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
                debug!(monitor = %id, value = clamped.value(), "monitor contrast written");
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
        self.ramp = None;
        let base = self.clamp_to_config(target);
        let min = self.config.brightness.min_brightness;
        let max = self.config.brightness.max_brightness;

        self.apply_to_active_monitors(|monitor, offsets| {
            let offset = offsets.get(&monitor.id).copied().unwrap_or(0);
            base.apply_delta(i16::from(offset), min, max)
        })
    }

    pub(super) fn find_monitor_idx(&self, id: &MonitorId) -> Result<usize, AppError> {
        self.monitors
            .iter()
            .position(|monitor| &monitor.id == id)
            .ok_or_else(|| AppError::BrightnessWrite {
                monitor: id.to_string(),
                reason: "monitor not found".to_string(),
            })
    }

    pub(super) fn clamp_to_config(&self, target: BrightnessLevel) -> BrightnessLevel {
        BrightnessLevel::clamped(
            target.value(),
            self.config.brightness.min_brightness,
            self.config.brightness.max_brightness,
        )
    }
}
