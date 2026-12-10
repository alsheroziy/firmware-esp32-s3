use esp_hal::delay::Delay;

use crate::drivers::i2c::{Bus, PN532_ADDR};

const HOST_TO_PN532: u8 = 0xD4;
const PN532_TO_HOST: u8 = 0xD5;
const CMD_GET_FIRMWARE_VERSION: u8 = 0x02;
const READY: u8 = 0x01;
const ACK: [u8; 6] = [0x00, 0x00, 0xFF, 0x00, 0xFF, 0x00];
const POLL_MS: u32 = 5;
const TIMEOUT_MS: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pn532Error {
    Bus,
    Timeout,
    NoAck,
    BadFrame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareVersion {
    pub ic: u8,
    pub version: u8,
    pub revision: u8,
    pub support: u8,
}

fn frame(cmd: &[u8], out: &mut [u8; 16]) -> usize {
    let len = cmd.len() as u8 + 1;
    let mut sum = HOST_TO_PN532;
    out[..6].copy_from_slice(&[0x00, 0x00, 0xFF, len, len.wrapping_neg(), HOST_TO_PN532]);
    let mut at = 6;
    for &b in cmd {
        out[at] = b;
        sum = sum.wrapping_add(b);
        at += 1;
    }
    out[at] = sum.wrapping_neg();
    out[at + 1] = 0x00;
    at + 2
}

fn wait_ready(bus: &mut Bus, delay: &Delay) -> Result<(), Pn532Error> {
    let mut status = [0u8; 1];
    let mut waited = 0;
    loop {
        if bus.read(PN532_ADDR, &mut status).is_ok() && status[0] == READY {
            return Ok(());
        }
        if waited >= TIMEOUT_MS {
            return Err(Pn532Error::Timeout);
        }
        delay.delay_millis(POLL_MS);
        waited += POLL_MS;
    }
}

pub fn firmware_version(bus: &mut Bus) -> Result<FirmwareVersion, Pn532Error> {
    let delay = Delay::new();
    let mut buf = [0u8; 16];
    let n = frame(&[CMD_GET_FIRMWARE_VERSION], &mut buf);
    bus.write(PN532_ADDR, &buf[..n])
        .map_err(|_| Pn532Error::Bus)?;

    wait_ready(bus, &delay)?;
    let mut ack = [0u8; 7];
    bus.read(PN532_ADDR, &mut ack)
        .map_err(|_| Pn532Error::Bus)?;
    if ack[1..] != ACK {
        return Err(Pn532Error::NoAck);
    }

    wait_ready(bus, &delay)?;
    let mut resp = [0u8; 14];
    bus.read(PN532_ADDR, &mut resp)
        .map_err(|_| Pn532Error::Bus)?;
    let body = &resp[1..];
    let ok_header = body[..3] == [0x00, 0x00, 0xFF]
        && body[3] == 6
        && body[3].wrapping_add(body[4]) == 0
        && body[5] == PN532_TO_HOST
        && body[6] == CMD_GET_FIRMWARE_VERSION + 1;
    let sum = body[5..11].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    if !ok_header || sum.wrapping_add(body[11]) != 0 {
        return Err(Pn532Error::BadFrame);
    }
    Ok(FirmwareVersion {
        ic: body[7],
        version: body[8],
        revision: body[9],
        support: body[10],
    })
}
