use firmware_core::settings::Settings;
use firmware_ui::{AppId, Availability, Dirty, UiApp};

use crate::services::files::{Files, FsState};
use crate::services::storage::Store;

pub struct Persist {
    pub store: Option<Store>,
    pub settings: Settings,
    pub files: Files,
}

impl Persist {
    pub fn files_availability(&self) -> Availability {
        match self.files.state() {
            FsState::Ready => Availability::Ready,
            FsState::Unformatted | FsState::Failed => Availability::NotConnected,
        }
    }

    pub fn sync_availability(&self, app: &mut UiApp) -> Dirty {
        app.set_availability(AppId::Files, self.files_availability())
    }
}
