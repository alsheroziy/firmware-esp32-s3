use esp_hal::Blocking;
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::time::Rate;
use heapless::Vec;
use log::{info, warn};

use crate::board::I2cPins;

pub type Bus = I2c<'static, Blocking>;

pub const PN532_ADDR: u8 = 0x24;

pub fn init(pins: I2cPins) -> Option<Bus> {
    let config = Config::default().with_frequency(Rate::from_khz(100));
    match I2c::new(pins.i2c, config) {
        Ok(bus) => Some(bus.with_sda(pins.sda).with_scl(pins.scl)),
        Err(e) => {
            warn!("i2c: init failed: {e:?}");
            None
        }
    }
}

pub fn probe(bus: &mut Bus, addr: u8) -> bool {
    bus.write(addr, &[]).is_ok()
}

pub fn scan(bus: &mut Bus) -> Vec<u8, 16> {
    let mut found = Vec::new();
    for addr in 0x08..0x78u8 {
        if bus.write(addr, &[]).is_ok() && found.push(addr).is_err() {
            break;
        }
    }
    if found.is_empty() {
        warn!("i2c: no devices on SDA=GPIO8 SCL=GPIO9");
    } else {
        for addr in &found {
            info!("i2c: device at {addr:#04x}");
        }
    }
    found
}
