use embassy_time::Timer;
use firmware_core::settings::Settings;
use firmware_ui::{Command, Dirty, UiApp};
use log::{error, info, warn};

use crate::drivers::console::ConsoleCommand;
use crate::services::files::BOOT_LOG;
use crate::services::storage;
use crate::services::wifi::{self, WifiCommand};
use crate::ui::persist::Persist;

pub enum Outcome {
    Continue(Dirty),
    Reboot,
}

pub async fn run_command(command: Command, app: &mut UiApp, persist: &mut Persist) -> Outcome {
    match command {
        Command::Reboot => {
            info!("ui: reboot requested");
            Timer::after_millis(100).await;
            Outcome::Reboot
        }
        Command::ResetSettings => {
            info!("ui: settings reset requested");
            persist.settings = Settings::default();
            match persist.store.as_mut() {
                Some(store) => {
                    storage::save(store, &persist.settings);
                }
                None => warn!("settings: storage unavailable, reset kept in RAM"),
            }
            Outcome::Continue(app.show_toast("Settings reset"))
        }
        Command::FormatStorage => {
            info!("ui: format requested");
            let mut dirty = match persist.files.format() {
                Ok(()) => app.show_toast("Storage formatted"),
                Err(e) => {
                    error!("files: format failed: {e:?}");
                    app.show_toast("Format failed")
                }
            };
            dirty.merge(persist.sync_availability(app));
            dirty.merge(refresh_files(app, persist));
            Outcome::Continue(dirty)
        }
        Command::ListFiles => Outcome::Continue(refresh_files(app, persist)),
        Command::WifiScan => {
            send_wifi(WifiCommand::Scan);
            Outcome::Continue(Dirty::NONE)
        }
        Command::WifiConnect(index) => {
            if let Some(network) = app.network(index) {
                send_wifi(WifiCommand::Connect(network.ssid.clone()));
            }
            Outcome::Continue(Dirty::NONE)
        }
    }
}

fn send_wifi(command: WifiCommand) {
    if wifi::COMMANDS.try_send(command).is_err() {
        warn!("wifi: command queue full");
    }
}

pub fn refresh_files(app: &mut UiApp, persist: &Persist) -> Dirty {
    match persist.files.list() {
        Ok(entries) => {
            info!("files: {} entries", entries.len());
            app.set_files(entries)
        }
        Err(e) => {
            warn!("files: list failed: {e:?}");
            app.set_files([])
        }
    }
}

pub fn run_console(command: ConsoleCommand, persist: &Persist) {
    match command {
        ConsoleCommand::ExportLog => match persist.files.export(BOOT_LOG) {
            Ok(bytes) => info!("files: exported {BOOT_LOG}, {bytes} bytes"),
            Err(e) => warn!("files: export failed: {e:?}"),
        },
        ConsoleCommand::ListFiles => match persist.files.list() {
            Ok(entries) => {
                for e in &entries {
                    info!("  {:<12} {:>8} bytes", e.name.as_str(), e.size);
                }
                info!("files: {} entries", entries.len());
            }
            Err(e) => warn!("files: list failed: {e:?}"),
        },
    }
}
