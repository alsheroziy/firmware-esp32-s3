use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::{Channel, Receiver};
use embassy_time::{Duration, Instant, Ticker};
use esp_hal::gpio::{Input, InputConfig, Pull};
use firmware_core::input::{Button, ButtonEvent, DebounceConfig, Debouncer};
use log::warn;

use crate::board::ButtonPins;

pub const POLL_MS: u64 = 5;
pub const QUEUE_DEPTH: usize = 16;

pub type EventChannel = Channel<CriticalSectionRawMutex, ButtonEvent, QUEUE_DEPTH>;
pub type EventReceiver = Receiver<'static, CriticalSectionRawMutex, ButtonEvent, QUEUE_DEPTH>;

pub static EVENTS: EventChannel = Channel::new();

pub struct Buttons {
    inputs: [(Button, Input<'static>); 6],
}

impl Buttons {
    pub fn new(pins: ButtonPins) -> Self {
        let cfg = InputConfig::default().with_pull(Pull::Up);
        Self {
            inputs: [
                (Button::Up, Input::new(pins.up, cfg)),
                (Button::Down, Input::new(pins.down, cfg)),
                (Button::Left, Input::new(pins.left, cfg)),
                (Button::Right, Input::new(pins.right, cfg)),
                (Button::Ok, Input::new(pins.ok, cfg)),
                (Button::Back, Input::new(pins.back, cfg)),
            ],
        }
    }

    pub fn stuck_low(&self) -> impl Iterator<Item = Button> + '_ {
        self.inputs
            .iter()
            .filter(|(_, input)| input.is_low())
            .map(|(b, _)| *b)
    }
}

#[embassy_executor::task]
pub async fn button_task(buttons: Buttons) -> ! {
    let mut debouncers = [Debouncer::new(DebounceConfig::default()); 6];
    let mut ticker = Ticker::every(Duration::from_millis(POLL_MS));
    let mut dropped: u32 = 0;

    loop {
        let now = Instant::now().as_millis() as u32;
        for ((button, input), debouncer) in buttons.inputs.iter().zip(debouncers.iter_mut()) {
            if let Some(action) = debouncer.update(input.is_low(), now) {
                let event = ButtonEvent {
                    button: *button,
                    action,
                };
                if EVENTS.try_send(event).is_err() {
                    dropped = dropped.wrapping_add(1);
                    warn!("button queue full, dropped {dropped} events");
                }
            }
        }
        ticker.next().await;
    }
}
