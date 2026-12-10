#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use core::fmt::Write;

use embassy_executor::{SpawnError, SpawnToken, Spawner};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::psram::{Psram, PsramConfig, PsramMode};
use esp_hal::system::reset_reason;
use esp_hal::timer::timg::TimerGroup;
use heapless::String;
use log::{error, info, warn};
use rust_firmware::board::Board;
use rust_firmware::drivers::buttons::{self, Buttons};
use rust_firmware::drivers::display;
use rust_firmware::runtime;

extern crate alloc;

esp_bootloader_esp_idf::esp_app_desc!();

fn spawn<S>(spawner: &Spawner, name: &str, token: Result<SpawnToken<S>, SpawnError>) {
    match token {
        Ok(token) => spawner.spawn(token),
        Err(e) => error!("failed to spawn {name}: {e:?}"),
    }
}

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    info!(
        "{} v{} boot",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION")
    );
    match reset_reason() {
        Some(reason) => info!("Reset reason: {reason:?}"),
        None => warn!("Reset reason: unknown"),
    }

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 65552);

    let board = Board::new(peripherals);

    let psram = Psram::new(
        board.psram,
        PsramConfig {
            mode: PsramMode::OctalSpi,
            ..Default::default()
        },
    );
    let (_, psram_size) = psram.raw_parts();
    if psram_size == 0 {
        warn!("PSRAM not detected; continuing with internal RAM only");
    } else {
        info!("PSRAM mapped: {} KB", psram_size / 1024);
        esp_alloc::psram_allocator!(&psram);
    }

    let timg0 = TimerGroup::new(board.timg0);
    esp_rtos::start(timg0.timer0);
    info!("Embassy initialized");

    let wdt = runtime::watchdog(board.timg1);
    spawn(&spawner, "watchdog", runtime::watchdog_task(wdt));
    info!("Watchdog armed: {}s timeout", runtime::WATCHDOG_TIMEOUT_S);

    let buttons = Buttons::new(board.buttons);
    for button in buttons.stuck_low() {
        warn!(
            "button {} reads LOW at boot (held or miswired)",
            button.name()
        );
    }
    spawn(&spawner, "buttons", buttons::button_task(buttons));
    info!("Buttons ready");

    let mut tft = match display::init(board.display) {
        Ok(mut tft) => match display::draw_test_pattern(&mut tft) {
            Ok(()) => {
                info!(
                    "Display ready: ST7735s {}x{}",
                    display::WIDTH,
                    display::HEIGHT
                );
                Some(tft)
            }
            Err(e) => {
                error!("Display draw failed: {e:?}");
                None
            }
        },
        Err(e) => {
            error!("Display init failed: {e:?}");
            None
        }
    };

    let events = buttons::EVENTS.receiver();
    loop {
        let event = events.receive().await;
        info!("button {} {}", event.button.name(), event.action.name());

        if let Some(tft) = tft.as_mut() {
            let mut text: String<20> = String::new();
            let _ = write!(text, "{} {}", event.button.name(), event.action.name());
            if let Err(e) = display::draw_status(tft, &text) {
                warn!("status draw failed: {e:?}");
            }
        }
    }
}
