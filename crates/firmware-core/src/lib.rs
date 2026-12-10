#![cfg_attr(not(test), no_std)]

pub mod crc;
pub mod disk;
pub mod input;
pub mod settings;

#[cfg(test)]
mod testutil;
