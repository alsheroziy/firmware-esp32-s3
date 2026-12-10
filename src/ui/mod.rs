mod commands;
mod draw;
mod info;
mod persist;
mod wifi_link;

use core::fmt::Write;
use embassy_time::{Duration, Instant, with_timeout};
use firmware_ui::{AppId, Availability, Dirty, Screen, UiApp};
use heapless::String;
use log::info;

use crate::drivers::buttons::EVENTS;
use crate::drivers::console::COMMANDS;
use crate::drivers::display::Tft;
use crate::services::wifi;

pub use info::StaticInfo;
pub use persist::Persist;

use commands::Outcome;
use draw::draw;

pub const POLL_MS: u64 = 100;
pub const STATS_PERIOD_MS: u64 = 1000;
pub const TZ_OFFSET_S: u64 = 5 * 3600;

pub async fn run(mut tft: Option<Tft>, statics: StaticInfo, mut persist: Persist) -> ! {
    let mut app = UiApp::new(env!("CARGO_PKG_VERSION"));
    persist.sync_availability(&mut app);
    match statics.nfc {
        Some((major, minor)) => {
            app.set_availability(AppId::Nfc, Availability::Planned(5));
            let mut sub: String<20> = String::new();
            let _ = write!(sub, "PN532 v{major}.{minor}");
            app.set_subtitle(AppId::Nfc, &sub);
        }
        None => {
            app.set_availability(AppId::Nfc, Availability::NotConnected);
        }
    }
    if statics.wifi {
        app.set_availability(AppId::Wifi, Availability::Ready);
    }
    let mut wifi_link = wifi_link::WifiLink::default();
    draw(&mut tft, &app, Dirty::FULL);

    let events = EVENTS.receiver();
    let mut last: (Screen, bool) = (app.screen(), app.has_dialog());
    let mut next_stats = Instant::now();
    info!("ui: {:?}", last.0);

    loop {
        let mut dirty = Dirty::NONE;

        if let Ok(event) = with_timeout(Duration::from_millis(POLL_MS), events.receive()).await {
            info!("button {} {}", event.button.name(), event.action.name());
            let out = app.handle(event);
            dirty.merge(out.dirty);
            if let Some(command) = out.command {
                match commands::run_command(command, &mut app, &mut persist).await {
                    Outcome::Continue(more) => dirty.merge(more),
                    Outcome::Reboot => {
                        draw(&mut tft, &app, dirty);
                        esp_hal::system::software_reset();
                    }
                }
                next_stats = Instant::now();
            }
        }

        while let Ok(event) = wifi::EVENTS.try_receive() {
            dirty.merge(wifi_link.apply(&mut app, event));
        }

        while let Ok(command) = COMMANDS.try_receive() {
            commands::run_console(command, &persist);
        }

        let now = Instant::now();
        dirty.merge(app.tick(now.as_millis()));
        if now >= next_stats {
            next_stats = now + Duration::from_millis(STATS_PERIOD_MS);
            app.set_time_of_day(wifi::unix_time().map(|t| ((t + TZ_OFFSET_S) % 86_400) as u32));
            dirty.merge(app.set_uptime(now.as_secs() as u32));
            dirty.merge(app.set_system_info(info::system_info(&statics, &persist.settings)));
        }

        let current = (app.screen(), app.has_dialog());
        if current != last {
            if current.1 {
                info!("ui: {:?} + dialog", current.0);
            } else {
                info!("ui: {:?}", current.0);
            }
            last = current;
        }

        draw(&mut tft, &app, dirty);
    }
}
