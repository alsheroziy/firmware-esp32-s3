use embedded_storage::nor_flash::{
    ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash,
};

pub const SECTOR: usize = 4096;

#[derive(Debug)]
pub struct MockError;

impl NorFlashError for MockError {
    fn kind(&self) -> NorFlashErrorKind {
        NorFlashErrorKind::Other
    }
}

pub struct MockFlash {
    pub mem: Vec<u8>,
    pub fail_write_after: Option<usize>,
    pub writes: usize,
    pub erases: usize,
    pub corrupt_writes: bool,
}

impl MockFlash {
    pub fn with_size(size: usize) -> Self {
        Self {
            mem: vec![0xFF; size],
            fail_write_after: None,
            writes: 0,
            erases: 0,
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
        self.erases += (to - from) as usize / SECTOR;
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
