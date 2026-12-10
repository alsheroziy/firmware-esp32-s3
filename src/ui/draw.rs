use embassy_time::Instant;
use firmware_ui::{Dirty, UiApp};
use log::{info, warn};

use crate::drivers::display::Tft;

pub const SLOW_RENDER_MS: u64 = 50;

pub fn draw(tft: &mut Option<Tft>, app: &UiApp, dirty: Dirty) {
    if dirty.is_empty() {
        return;
    }
    if let Some(tft) = tft.as_mut() {
        let started = Instant::now();
        if app.render(tft, dirty).is_err() {
            warn!("ui: render failed");
        }
        let ms = started.elapsed().as_millis();
        if ms > SLOW_RENDER_MS {
            info!("ui: slow render {ms} ms {dirty:?}");
        }
    }
}
