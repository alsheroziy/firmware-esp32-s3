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
use rust_firmware::drivers::{console, display, i2c, pn532};
use rust_firmware::runtime;
use rust_firmware::services::files::{self, Files};
use rust_firmware::services::{storage, wifi};
use rust_firmware::ui::{self, Persist, StaticInfo};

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

    info!("Hi OS v{} boot", env!("CARGO_PKG_VERSION"));
    let mut reset: String<16> = String::new();
    match reset_reason() {
        Some(reason) => {
            info!("Reset reason: {reason:?}");
            let _ = write!(reset, "{reason:?}");
        }
        None => {
            warn!("Reset reason: unknown");
            let _ = reset.push_str("unknown");
        }
    }

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 65552);
    esp_alloc::heap_allocator!(size: 96 * 1024);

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

    let regions = storage::split(board.flash);
    let (store, mut settings) = storage::open(regions.settings);
    settings.boot_count = settings.boot_count.wrapping_add(1);
    info!("Boot count: {}", settings.boot_count);
    let mut store = Some(store);
    if let Some(s) = store.as_mut()
        && !storage::save(s, &settings)
    {
        store = None;
    }

    let files = Files::mount(regions.fs);
    let mut line: String<96> = String::new();
    let _ = writeln!(
        line,
        "boot {} reset {} psram {}KB",
        settings.boot_count,
        reset,
        psram_size / 1024
    );
    match files.append(files::BOOT_LOG, line.as_bytes(), files::BOOT_LOG_LIMIT) {
        Ok(len) => info!("files: {} is {} bytes", files::BOOT_LOG, len),
        Err(e) => warn!("files: boot log not written: {e:?}"),
    }

    let timg0 = TimerGroup::new(board.timg0);
    esp_rtos::start(timg0.timer0);
    info!("Embassy initialized");

    let wdt = runtime::watchdog(board.timg1);
    spawn(&spawner, "watchdog", runtime::watchdog_task(wdt));
    info!("Watchdog armed: {}s timeout", runtime::WATCHDOG_TIMEOUT_S);

    let wifi_ok = wifi::start(&spawner, board.wifi);

    let buttons = Buttons::new(board.buttons);
    for button in buttons.stuck_low() {
        warn!(
            "button {} reads LOW at boot (held or miswired)",
            button.name()
        );
    }
    spawn(&spawner, "buttons", buttons::button_task(buttons));
    info!("Buttons ready");

    if let Some(rx) = console::init(board.console) {
        spawn(&spawner, "console", console::console_task(rx));
        info!("Console keys: w/s/a/d move, e ok, q back, Q long back, l export log, f list files");
    }

    let nfc = match i2c::init(board.i2c) {
        Some(mut bus) => {
            if i2c::probe(&mut bus, i2c::PN532_ADDR) {
                match pn532::firmware_version(&mut bus) {
                    Ok(v) => {
                        info!(
                            "PN532 found: IC {:#04x}, firmware {}.{}, support {:#04x}",
                            v.ic, v.version, v.revision, v.support
                        );
                        Some((v.version, v.revision))
                    }
                    Err(e) => {
                        warn!("PN532 at {:#04x} did not answer: {e:?}", i2c::PN532_ADDR);
                        None
                    }
                }
            } else {
                warn!("PN532 not found on I2C");
                None
            }
        }
        None => None,
    };

    let tft = match display::init(board.display) {
        Ok(tft) => {
            info!(
                "Display ready: ST7735s {}x{}",
                display::WIDTH,
                display::HEIGHT
            );
            Some(tft)
        }
        Err(e) => {
            error!("Display init failed: {e:?}");
            None
        }
    };

    ui::run(
        tft,
        StaticInfo {
            psram_kb: (psram_size / 1024) as u32,
            cpu_mhz: 240,
            reset,
            nfc,
            wifi: wifi_ok,
        },
        Persist {
            store,
            settings,
            files,
        },
    )
    .await
}
