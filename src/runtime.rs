use embassy_time::{Duration, Ticker};
use esp_hal::peripherals::TIMG1;
use esp_hal::time::Duration as HalDuration;
use esp_hal::timer::timg::{MwdtStage, MwdtStageAction, TimerGroup, Wdt};

pub const WATCHDOG_TIMEOUT_S: u64 = 5;
pub const WATCHDOG_FEED_MS: u64 = 1000;

pub fn watchdog(timg1: TIMG1<'static>) -> Wdt<TIMG1<'static>> {
    let mut wdt = TimerGroup::new(timg1).wdt;
    wdt.set_timeout(
        MwdtStage::Stage0,
        HalDuration::from_secs(WATCHDOG_TIMEOUT_S),
    );
    wdt.set_stage_action(MwdtStage::Stage0, MwdtStageAction::ResetSystem);
    wdt.enable();
    wdt.feed();
    wdt
}

#[embassy_executor::task]
pub async fn watchdog_task(mut wdt: Wdt<TIMG1<'static>>) -> ! {
    let mut ticker = Ticker::every(Duration::from_millis(WATCHDOG_FEED_MS));
    loop {
        wdt.feed();
        ticker.next().await;
    }
}
