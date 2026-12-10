use core::ops::Range;

use embedded_storage::nor_flash::{
    ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash,
};
use esp_hal::peripherals::FLASH;
use firmware_core::settings::{LoadSource, Settings, SettingsStore};
use log::{error, info, warn};

pub const SECTOR: u32 = 4096;
pub const SETTINGS_BASE: u32 = 0x9000;
pub const SETTINGS_SECTORS: u32 = 2;
const CHUNK_WORDS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashError {
    OutOfRange,
    NotAligned,
    Rom(i32),
}

impl NorFlashError for FlashError {
    fn kind(&self) -> NorFlashErrorKind {
        match self {
            FlashError::OutOfRange => NorFlashErrorKind::OutOfBounds,
            FlashError::NotAligned => NorFlashErrorKind::NotAligned,
            FlashError::Rom(_) => NorFlashErrorKind::Other,
        }
    }
}

pub const FS_BASE: u32 = 0x40_0000;
pub const FS_SIZE: u32 = 0xC0_0000;

pub struct RomFlash {
    window: Range<u32>,
}

pub struct FlashRegions {
    pub settings: RomFlash,
    pub fs: RomFlash,
}

pub fn split(_flash: FLASH<'static>) -> FlashRegions {
    FlashRegions {
        settings: RomFlash {
            window: SETTINGS_BASE..SETTINGS_BASE + SETTINGS_SECTORS * SECTOR,
        },
        fs: RomFlash {
            window: FS_BASE..FS_BASE + FS_SIZE,
        },
    }
}

impl RomFlash {
    fn check(&self, offset: u32, len: usize, align: u32) -> Result<(), FlashError> {
        let end = offset
            .checked_add(len as u32)
            .ok_or(FlashError::OutOfRange)?;
        if offset < self.window.start || end > self.window.end {
            return Err(FlashError::OutOfRange);
        }
        if !offset.is_multiple_of(align) || !(len as u32).is_multiple_of(align) {
            return Err(FlashError::NotAligned);
        }
        Ok(())
    }
}

impl ErrorType for RomFlash {
    type Error = FlashError;
}

impl ReadNorFlash for RomFlash {
    const READ_SIZE: usize = 4;

    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), FlashError> {
        self.check(offset, bytes.len(), Self::READ_SIZE as u32)?;
        let mut words = [0u32; CHUNK_WORDS];
        for (i, chunk) in bytes.chunks_mut(CHUNK_WORDS * 4).enumerate() {
            let addr = offset + (i * CHUNK_WORDS * 4) as u32;
            unsafe { esp_storage::ll::spiflash_read(addr, words.as_mut_ptr(), chunk.len() as u32) }
                .map_err(FlashError::Rom)?;
            for (dst, word) in chunk.chunks_mut(4).zip(words.iter()) {
                dst.copy_from_slice(&word.to_le_bytes());
            }
        }
        Ok(())
    }

    fn capacity(&self) -> usize {
        self.window.end as usize
    }
}

impl NorFlash for RomFlash {
    const WRITE_SIZE: usize = 4;
    const ERASE_SIZE: usize = SECTOR as usize;

    fn erase(&mut self, from: u32, to: u32) -> Result<(), FlashError> {
        let len = to.checked_sub(from).ok_or(FlashError::OutOfRange)?;
        self.check(from, len as usize, SECTOR)?;
        for sector in from / SECTOR..to / SECTOR {
            unsafe { esp_storage::ll::spiflash_erase_sector(sector) }.map_err(FlashError::Rom)?;
        }
        Ok(())
    }

    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), FlashError> {
        self.check(offset, bytes.len(), Self::WRITE_SIZE as u32)?;
        let mut words = [0u32; CHUNK_WORDS];
        for (i, chunk) in bytes.chunks(CHUNK_WORDS * 4).enumerate() {
            for (word, src) in words.iter_mut().zip(chunk.chunks(4)) {
                *word = u32::from_le_bytes([src[0], src[1], src[2], src[3]]);
            }
            let addr = offset + (i * CHUNK_WORDS * 4) as u32;
            unsafe { esp_storage::ll::spiflash_write(addr, words.as_ptr(), chunk.len() as u32) }
                .map_err(FlashError::Rom)?;
        }
        Ok(())
    }
}

pub type Store = SettingsStore<RomFlash>;

pub fn open(flash: RomFlash) -> (Store, Settings) {
    let mut store = SettingsStore::new(flash, SETTINGS_BASE);
    let (settings, source) = store.load();
    match source {
        LoadSource::Slot(slot) => info!("settings: loaded slot {slot}"),
        LoadSource::Defaults => warn!("settings: no valid record, using defaults"),
    }
    (store, settings)
}

pub fn save(store: &mut Store, settings: &Settings) -> bool {
    match store.save(settings) {
        Ok(slot) => {
            info!("settings: saved to slot {slot}");
            true
        }
        Err(e) => {
            error!("settings: save failed: {e:?}");
            false
        }
    }
}
