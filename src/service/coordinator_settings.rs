use tracing::{info, warn};

use crate::model::{AppError, ScheduleEntry, UserSettings};
use crate::ports::AutostartGateway;
use crate::service::brightness_coordinator::BrightnessCoordinator;
use crate::service::scheduler::TimeOfDayScheduler;

// Taşınmış veya güncellenmiş exe için Run girdisini onarır; hata başlangıcı engellemez
// Repairs the Run entry for a moved or updated exe; failures never block startup
pub(super) fn repair_autostart(autostart: &dyn AutostartGateway) {
    match autostart.repair() {
        Ok(true) => info!("autostart entry repaired to current executable path"),
        Ok(false) => {}
        Err(err) => warn!(error = %err, "failed to repair autostart entry"),
    }
}

impl BrightnessCoordinator {
    pub fn toggle_linked(&mut self, linked: bool) -> Result<(), AppError> {
        let mut next = self.settings.clone();
        next.linked = linked;
        self.settings_repo.save(&next)?;
        self.settings = next;
        Ok(())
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
        // Yalnız başarılı yazımdan sonra dilimi işaretle; hata durumunda sonraki yoklama yeniden dener
        // Mark the slot only after a successful write so failures retry on the next poll
        scheduler.mark_applied(&self.settings.schedules);
        Ok(Some(due))
    }
}
