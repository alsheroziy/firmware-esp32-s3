use embedded_storage::nor_flash::NorFlash;

use crate::crc::crc32;

pub const MAGIC: u32 = u32::from_le_bytes(*b"RFW1");
pub const FORMAT_VERSION: u16 = 1;
pub const RECORD_LEN: usize = 32;
const PAYLOAD_LEN: usize = 8;
const CRC_AT: usize = RECORD_LEN - 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub boot_count: u32,
    pub brightness: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            boot_count: 0,
            brightness: 100,
        }
    }
}

impl Settings {
    fn to_payload(self) -> [u8; PAYLOAD_LEN] {
        let mut p = [0u8; PAYLOAD_LEN];
        p[0..4].copy_from_slice(&self.boot_count.to_le_bytes());
        p[4] = self.brightness;
        p
    }

    fn from_payload(p: &[u8]) -> Self {
        Self {
            boot_count: u32::from_le_bytes([p[0], p[1], p[2], p[3]]),
            brightness: p[4].min(100),
        }
    }
}

pub fn encode(seq: u32, settings: &Settings) -> [u8; RECORD_LEN] {
    let mut r = [0xFFu8; RECORD_LEN];
    r[0..4].copy_from_slice(&MAGIC.to_le_bytes());
    r[4..8].copy_from_slice(&seq.to_le_bytes());
    r[8..10].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    r[10..12].copy_from_slice(&(PAYLOAD_LEN as u16).to_le_bytes());
    r[12..12 + PAYLOAD_LEN].copy_from_slice(&settings.to_payload());
    let crc = crc32(&r[..CRC_AT]);
    r[CRC_AT..].copy_from_slice(&crc.to_le_bytes());
    r
}

pub fn decode(r: &[u8; RECORD_LEN]) -> Option<(u32, Settings)> {
    let word = |at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
    if word(0) != MAGIC || word(CRC_AT) != crc32(&r[..CRC_AT]) {
        return None;
    }
    let version = u16::from_le_bytes([r[8], r[9]]);
    let len = u16::from_le_bytes([r[10], r[11]]) as usize;
    if version != FORMAT_VERSION || len != PAYLOAD_LEN {
        return None;
    }
    Some((word(4), Settings::from_payload(&r[12..12 + PAYLOAD_LEN])))
}

pub fn newer(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) > 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    Flash,
    Verify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadSource {
    Slot(usize),
    Defaults,
}

pub struct SettingsStore<F: NorFlash> {
    flash: F,
    base: u32,
    seq: u32,
    active: Option<usize>,
}

impl<F: NorFlash> SettingsStore<F> {
    pub const SLOTS: usize = 2;

    pub fn new(flash: F, base: u32) -> Self {
        Self {
            flash,
            base,
            seq: 0,
            active: None,
        }
    }

    fn slot_addr(&self, slot: usize) -> u32 {
        self.base + (slot * F::ERASE_SIZE) as u32
    }

    fn read_slot(&mut self, slot: usize) -> Option<(u32, Settings)> {
        let mut buf = [0u8; RECORD_LEN];
        self.flash.read(self.slot_addr(slot), &mut buf).ok()?;
        decode(&buf)
    }

    pub fn load(&mut self) -> (Settings, LoadSource) {
        let a = self.read_slot(0);
        let b = self.read_slot(1);
        let pick = match (a, b) {
            (Some(a), Some(b)) => Some(if newer(b.0, a.0) { (1, b) } else { (0, a) }),
            (Some(a), None) => Some((0, a)),
            (None, Some(b)) => Some((1, b)),
            (None, None) => None,
        };
        match pick {
            Some((slot, (seq, settings))) => {
                self.seq = seq;
                self.active = Some(slot);
                (settings, LoadSource::Slot(slot))
            }
            None => {
                self.seq = 0;
                self.active = None;
                (Settings::default(), LoadSource::Defaults)
            }
        }
    }

    pub fn save(&mut self, settings: &Settings) -> Result<usize, StoreError> {
        let target = match self.active {
            Some(slot) => (slot + 1) % Self::SLOTS,
            None => 0,
        };
        let seq = self.seq.wrapping_add(1);
        let record = encode(seq, settings);
        let addr = self.slot_addr(target);

        self.flash
            .erase(addr, addr + F::ERASE_SIZE as u32)
            .map_err(|_| StoreError::Flash)?;
        self.flash
            .write(addr, &record)
            .map_err(|_| StoreError::Flash)?;

        match self.read_slot(target) {
            Some((s, back)) if s == seq && back == *settings => {
                self.seq = seq;
                self.active = Some(target);
                Ok(target)
            }
            _ => Err(StoreError::Verify),
        }
    }

    pub fn into_inner(self) -> F {
        self.flash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_storage::nor_flash::{ErrorType, NorFlashError, NorFlashErrorKind, ReadNorFlash};

    const SECTOR: usize = 4096;

    #[derive(Debug)]
    struct MockError;

    impl NorFlashError for MockError {
        fn kind(&self) -> NorFlashErrorKind {
            NorFlashErrorKind::Other
        }
    }

    struct MockFlash {
        mem: Vec<u8>,
        fail_write_after: Option<usize>,
        writes: usize,
        corrupt_writes: bool,
    }

    impl MockFlash {
        fn new() -> Self {
            Self {
                mem: vec![0xFF; SECTOR * 2],
                fail_write_after: None,
                writes: 0,
                corrupt_writes: false,
            }
        }
    }

    impl ErrorType for MockFlash {
        type Error = MockError;
    }

    impl ReadNorFlash for MockFlash {
        const READ_SIZE: usize = 4;
        fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), MockError> {
            let o = offset as usize;
            bytes.copy_from_slice(self.mem.get(o..o + bytes.len()).ok_or(MockError)?);
            Ok(())
        }
        fn capacity(&self) -> usize {
            self.mem.len()
        }
    }

    impl NorFlash for MockFlash {
        const WRITE_SIZE: usize = 4;
        const ERASE_SIZE: usize = SECTOR;
        fn erase(&mut self, from: u32, to: u32) -> Result<(), MockError> {
            assert_eq!(from as usize % SECTOR, 0);
            assert_eq!(to as usize % SECTOR, 0);
            self.mem[from as usize..to as usize].fill(0xFF);
            Ok(())
        }
        fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), MockError> {
            assert_eq!(offset as usize % 4, 0);
            assert_eq!(bytes.len() % 4, 0);
            if let Some(limit) = self.fail_write_after
                && self.writes >= limit
            {
                return Err(MockError);
            }
            self.writes += 1;
            let o = offset as usize;
            for (i, b) in bytes.iter().enumerate() {
                self.mem[o + i] &= *b;
            }
            if self.corrupt_writes {
                self.mem[o + 13] ^= 0x01;
            }
            Ok(())
        }
    }

    fn sample(boot_count: u32) -> Settings {
        Settings {
            boot_count,
            brightness: 42,
        }
    }

    #[test]
    fn record_roundtrip() {
        let r = encode(7, &sample(99));
        assert_eq!(decode(&r), Some((7, sample(99))));
    }

    #[test]
    fn any_single_bit_flip_is_rejected() {
        let r = encode(1, &sample(5));
        for byte in 0..CRC_AT {
            for bit in 0..8 {
                let mut bad = r;
                bad[byte] ^= 1 << bit;
                assert_eq!(decode(&bad), None, "flip at {byte}:{bit} accepted");
            }
        }
    }

    #[test]
    fn erased_flash_is_not_a_record() {
        assert_eq!(decode(&[0xFF; RECORD_LEN]), None);
    }

    #[test]
    fn sequence_comparison_wraps() {
        assert!(newer(2, 1));
        assert!(!newer(1, 2));
        assert!(newer(0, u32::MAX));
        assert!(!newer(5, 5));
    }

    #[test]
    fn fresh_flash_loads_defaults() {
        let mut store = SettingsStore::new(MockFlash::new(), 0);
        assert_eq!(store.load(), (Settings::default(), LoadSource::Defaults));
    }

    #[test]
    fn saves_alternate_slots_and_survive_reload() {
        let mut store = SettingsStore::new(MockFlash::new(), 0);
        store.load();
        assert_eq!(store.save(&sample(1)), Ok(0));
        assert_eq!(store.save(&sample(2)), Ok(1));
        assert_eq!(store.save(&sample(3)), Ok(0));

        let mut reopened = SettingsStore::new(store.into_inner(), 0);
        assert_eq!(reopened.load(), (sample(3), LoadSource::Slot(0)));
        assert_eq!(reopened.save(&sample(4)), Ok(1));
        assert_eq!(reopened.load(), (sample(4), LoadSource::Slot(1)));
    }

    #[test]
    fn failed_write_keeps_previous_value() {
        let mut store = SettingsStore::new(MockFlash::new(), 0);
        store.load();
        store.save(&sample(10)).unwrap();
        let mut flash = store.into_inner();
        flash.fail_write_after = Some(flash.writes);

        let mut store = SettingsStore::new(flash, 0);
        assert_eq!(store.load().0, sample(10));
        assert_eq!(store.save(&sample(11)), Err(StoreError::Flash));

        let mut reopened = SettingsStore::new(store.into_inner(), 0);
        assert_eq!(reopened.load().0, sample(10));
    }

    #[test]
    fn corrupted_write_is_detected_and_old_value_kept() {
        let mut store = SettingsStore::new(MockFlash::new(), 0);
        store.load();
        store.save(&sample(20)).unwrap();
        let mut flash = store.into_inner();
        flash.corrupt_writes = true;

        let mut store = SettingsStore::new(flash, 0);
        store.load();
        assert_eq!(store.save(&sample(21)), Err(StoreError::Verify));

        let mut reopened = SettingsStore::new(store.into_inner(), 0);
        assert_eq!(reopened.load().0, sample(20));
    }

    #[test]
    fn respects_base_offset() {
        let mut flash = MockFlash::new();
        flash.mem = vec![0xFF; SECTOR * 4];
        let mut store = SettingsStore::new(flash, (SECTOR * 2) as u32);
        store.load();
        store.save(&sample(1)).unwrap();
        let flash = store.into_inner();
        assert!(flash.mem[..SECTOR * 2].iter().all(|b| *b == 0xFF));
        assert_ne!(&flash.mem[SECTOR * 2..SECTOR * 2 + 4], &[0xFF; 4]);
    }
}
