use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use esp_hal::Async;
use esp_hal::uart::{Config, UartRx};
use firmware_core::input::{Button, ButtonAction, ButtonEvent};
use log::warn;

use crate::board::ConsolePins;
use crate::drivers::buttons::EVENTS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleCommand {
    ExportLog,
    ListFiles,
}

pub static COMMANDS: Channel<CriticalSectionRawMutex, ConsoleCommand, 4> = Channel::new();

pub const fn key_to_command(key: u8) -> Option<ConsoleCommand> {
    match key {
        b'l' => Some(ConsoleCommand::ExportLog),
        b'f' => Some(ConsoleCommand::ListFiles),
        _ => None,
    }
}

pub fn init(pins: ConsolePins) -> Option<UartRx<'static, Async>> {
    match UartRx::new(pins.uart, Config::default()) {
        Ok(rx) => Some(rx.with_rx(pins.rx).into_async()),
        Err(e) => {
            warn!("console init failed: {e:?}");
            None
        }
    }
}

pub const fn key_to_button(key: u8) -> Option<(Button, bool)> {
    Some(match key {
        b'w' => (Button::Up, false),
        b's' => (Button::Down, false),
        b'a' => (Button::Left, false),
        b'd' => (Button::Right, false),
        b'e' | b'\r' => (Button::Ok, false),
        b'q' => (Button::Back, false),
        b'Q' => (Button::Back, true),
        _ => return None,
    })
}

fn emit(button: Button, action: ButtonAction) {
    if EVENTS.try_send(ButtonEvent { button, action }).is_err() {
        warn!("console: event queue full");
    }
}

#[embassy_executor::task]
pub async fn console_task(mut rx: UartRx<'static, Async>) -> ! {
    let mut buf = [0u8; 16];
    loop {
        match rx.read_async(&mut buf).await {
            Ok(n) => {
                for &key in &buf[..n] {
                    if let Some(command) = key_to_command(key)
                        && COMMANDS.try_send(command).is_err()
                    {
                        warn!("console: command queue full");
                    }
                    if let Some((button, long)) = key_to_button(key) {
                        emit(button, ButtonAction::Pressed);
                        if long {
                            emit(button, ButtonAction::LongPressed);
                        }
                        emit(button, ButtonAction::Released);
                    }
                }
            }
            Err(e) => warn!("console rx error: {e:?}"),
        }
    }
}
