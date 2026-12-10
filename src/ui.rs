use embassy_time::{Duration, Instant, Timer, with_timeout};
use firmware_core::settings::Settings;
use firmware_ui::{Command, Dirty, Screen, SystemInfo, UiApp};
use heapless::String;
use log::{info, warn};

use crate::drivers::buttons::EVENTS;
use crate::drivers::display::Tft;
use crate::services::storage::{self, Store};

pub const POLL_MS: u64 = 100;
pub const STATS_PERIOD_MS: u64 = 1000;

pub struct StaticInfo {
    pub psram_kb: u32,
    pub cpu_mhz: u32,
    pub reset: String<16>,
}

pub struct Persist {
    pub store: Option<Store>,
    pub settings: Settings,
}

fn system_info(s: &StaticInfo, settings: &Settings) -> SystemInfo {
    let used = esp_alloc::HEAP.used() as u32;
    let free = esp_alloc::HEAP.free() as u32;
    SystemInfo {
        heap_used: used,
        heap_total: used + free,
        psram_kb: s.psram_kb,
        cpu_mhz: s.cpu_mhz,
        boot_count: settings.boot_count,
        reset: s.reset.clone(),
    }
}

fn draw(tft: &mut Option<Tft>, app: &UiApp, dirty: Dirty) {
    if dirty.is_empty() {
        return;
    }
    if let Some(tft) = tft.as_mut() {
        let started = Instant::now();
        if app.render(tft, dirty).is_err() {
            warn!("ui: render failed");
        }
        let ms = started.elapsed().as_millis();
        if ms > 50 {
            info!("ui: slow render {ms} ms {dirty:?}");
        }
    }
}

pub async fn run(mut tft: Option<Tft>, statics: StaticInfo, mut persist: Persist) -> ! {
    let mut app = UiApp::new(env!("CARGO_PKG_VERSION"));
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
            match out.command {
                Some(Command::Reboot) => {
                    info!("ui: reboot requested");
                    draw(&mut tft, &app, dirty);
                    Timer::after_millis(100).await;
                    esp_hal::system::software_reset();
                }
                Some(Command::ResetSettings) => {
                    info!("ui: settings reset requested");
                    persist.settings = Settings::default();
                    match persist.store.as_mut() {
                        Some(store) => {
                            storage::save(store, &persist.settings);
                        }
                        None => warn!("settings: storage unavailable, reset kept in RAM"),
                    }
                    next_stats = Instant::now();
                }
                None => {}
            }
        }

        let now = Instant::now();
        dirty.merge(app.tick(now.as_millis()));
        if now >= next_stats {
            next_stats = now + Duration::from_millis(STATS_PERIOD_MS);
            dirty.merge(app.set_uptime(now.as_secs() as u32));
            dirty.merge(app.set_system_info(system_info(&statics, &persist.settings)));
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
