use core::cell::RefCell;
use core::fmt;

use embedded_sdmmc::{Block, BlockCount, BlockDevice, BlockIdx};
use embedded_storage::nor_flash::NorFlash;

pub const BLOCK: usize = 512;
pub const SECTOR: usize = 4096;
const BLOCKS_PER_SECTOR: u32 = (SECTOR / BLOCK) as u32;

pub const PART_START: u32 = BLOCKS_PER_SECTOR;
const RESERVED: u32 = BLOCKS_PER_SECTOR;
const FATS: u32 = 2;
const ROOT_ENTRIES: u32 = 512;
const ROOT_BLOCKS: u32 = ROOT_ENTRIES * 32 / BLOCK as u32;
const BLOCKS_PER_CLUSTER: u32 = 4;
const MIN_CLUSTERS: u32 = 4085;
const MAX_CLUSTERS: u32 = 65524;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskError {
    Flash,
    OutOfRange,
    TooSmall,
    TooLarge,
}

impl fmt::Display for DiskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            DiskError::Flash => "flash error",
            DiskError::OutOfRange => "block out of range",
            DiskError::TooSmall => "disk too small for FAT16",
            DiskError::TooLarge => "disk too large for FAT16",
        };
        f.write_str(text)
    }
}

impl core::error::Error for DiskError {}

struct Cache {
    sector: Option<u32>,
    data: [u8; SECTOR],
    dirty: u8,
    needs_erase: bool,
}

struct Inner<F> {
    flash: F,
    base: u32,
    blocks: u32,
    cache: Cache,
}

pub struct FlashDisk<F> {
    inner: RefCell<Inner<F>>,
}

impl<F: NorFlash> FlashDisk<F> {
    pub fn new(flash: F, base: u32, size: u32) -> Self {
        Self {
            inner: RefCell::new(Inner {
                flash,
                base,
                blocks: size / BLOCK as u32,
                cache: Cache {
                    sector: None,
                    data: [0xFF; SECTOR],
                    dirty: 0,
                    needs_erase: false,
                },
            }),
        }
    }

    pub fn blocks(&self) -> u32 {
        self.inner.borrow().blocks
    }

    pub fn flush(&self) -> Result<(), DiskError> {
        self.inner.borrow_mut().flush()
    }

    pub fn is_blank(&self) -> Result<bool, DiskError> {
        let mut block = [Block::new()];
        self.read_blocks(&mut block, 0)?;
        Ok(block[0].contents.iter().all(|b| *b == 0xFF))
    }

    pub fn into_inner(self) -> Result<F, DiskError> {
        let mut inner = self.inner.into_inner();
        inner.flush()?;
        Ok(inner.flash)
    }

    fn read_blocks(&self, blocks: &mut [Block], start: u32) -> Result<(), DiskError> {
        let mut inner = self.inner.borrow_mut();
        for (i, block) in blocks.iter_mut().enumerate() {
            inner.read_block(start + i as u32, &mut block.contents)?;
        }
        Ok(())
    }

    fn write_blocks(&self, blocks: &[Block], start: u32) -> Result<(), DiskError> {
        let mut inner = self.inner.borrow_mut();
        for (i, block) in blocks.iter().enumerate() {
            inner.write_block(start + i as u32, &block.contents)?;
        }
        Ok(())
    }

    fn write_raw(&self, idx: u32, data: &[u8; BLOCK]) -> Result<(), DiskError> {
        self.inner.borrow_mut().write_block(idx, data)
    }
}

impl<F: NorFlash> Inner<F> {
    fn check(&self, idx: u32) -> Result<(), DiskError> {
        if idx < self.blocks {
            Ok(())
        } else {
            Err(DiskError::OutOfRange)
        }
    }

    fn read_block(&mut self, idx: u32, out: &mut [u8; BLOCK]) -> Result<(), DiskError> {
        self.check(idx)?;
        let sector = idx / BLOCKS_PER_SECTOR;
        if self.cache.sector == Some(sector) {
            let at = (idx % BLOCKS_PER_SECTOR) as usize * BLOCK;
            out.copy_from_slice(&self.cache.data[at..at + BLOCK]);
            return Ok(());
        }
        self.flash
            .read(self.base + idx * BLOCK as u32, out)
            .map_err(|_| DiskError::Flash)
    }

    fn load(&mut self, sector: u32) -> Result<(), DiskError> {
        if self.cache.sector == Some(sector) {
            return Ok(());
        }
        self.flush()?;
        self.cache.sector = None;
        self.flash
            .read(self.base + sector * SECTOR as u32, &mut self.cache.data)
            .map_err(|_| DiskError::Flash)?;
        self.cache.sector = Some(sector);
        self.cache.dirty = 0;
        self.cache.needs_erase = false;
        Ok(())
    }

    fn write_block(&mut self, idx: u32, data: &[u8; BLOCK]) -> Result<(), DiskError> {
        self.check(idx)?;
        self.load(idx / BLOCKS_PER_SECTOR)?;
        let slot = idx % BLOCKS_PER_SECTOR;
        let at = slot as usize * BLOCK;
        let current = &mut self.cache.data[at..at + BLOCK];
        if current == data {
            return Ok(());
        }
        if current.iter().zip(data).any(|(old, new)| old & new != *new) {
            self.cache.needs_erase = true;
        }
        current.copy_from_slice(data);
        self.cache.dirty |= 1 << slot;
        Ok(())
    }

    fn flush(&mut self) -> Result<(), DiskError> {
        let Some(sector) = self.cache.sector else {
            return Ok(());
        };
        if self.cache.dirty == 0 {
            return Ok(());
        }
        let addr = self.base + sector * SECTOR as u32;
        if self.cache.needs_erase {
            self.flash
                .erase(addr, addr + SECTOR as u32)
                .map_err(|_| DiskError::Flash)?;
            self.flash
                .write(addr, &self.cache.data)
                .map_err(|_| DiskError::Flash)?;
        } else {
            for slot in 0..BLOCKS_PER_SECTOR {
                if self.cache.dirty & (1 << slot) != 0 {
                    let at = slot as usize * BLOCK;
                    self.flash
                        .write(addr + at as u32, &self.cache.data[at..at + BLOCK])
                        .map_err(|_| DiskError::Flash)?;
                }
            }
        }
        self.cache.dirty = 0;
        self.cache.needs_erase = false;
        Ok(())
    }
}

impl<F: NorFlash> BlockDevice for &FlashDisk<F> {
    type Error = DiskError;

    fn read(&self, blocks: &mut [Block], start_block_idx: BlockIdx) -> Result<(), DiskError> {
        self.read_blocks(blocks, start_block_idx.0)
    }

    fn write(&self, blocks: &[Block], start_block_idx: BlockIdx) -> Result<(), DiskError> {
        self.write_blocks(blocks, start_block_idx.0)
    }

    fn num_blocks(&self) -> Result<BlockCount, DiskError> {
        Ok(BlockCount(self.blocks()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub part_blocks: u32,
    pub fat_blocks: u32,
    pub clusters: u32,
}

pub fn geometry(total_blocks: u32) -> Result<Geometry, DiskError> {
    let part_blocks = total_blocks
        .checked_sub(PART_START)
        .ok_or(DiskError::TooSmall)?;
    let fixed = RESERVED + ROOT_BLOCKS;
    let mut fat_blocks = 1;
    loop {
        let data = part_blocks
            .checked_sub(fixed + FATS * fat_blocks)
            .ok_or(DiskError::TooSmall)?;
        let clusters = data / BLOCKS_PER_CLUSTER;
        let need = ((clusters + 2) * 2).div_ceil(BLOCK as u32);
        if need <= fat_blocks {
            if clusters < MIN_CLUSTERS {
                return Err(DiskError::TooSmall);
            }
            if clusters > MAX_CLUSTERS {
                return Err(DiskError::TooLarge);
            }
            return Ok(Geometry {
                part_blocks,
                fat_blocks,
                clusters,
            });
        }
        fat_blocks = need;
    }
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

pub fn format<F: NorFlash>(
    disk: &FlashDisk<F>,
    label: &[u8; 11],
    volume_id: u32,
) -> Result<Geometry, DiskError> {
    let g = geometry(disk.blocks())?;
    let zero = [0u8; BLOCK];

    let mut mbr = [0u8; BLOCK];
    let entry = 0x1BE;
    mbr[entry + 4] = if g.part_blocks < 65536 { 0x04 } else { 0x06 };
    put32(&mut mbr, entry + 8, PART_START);
    put32(&mut mbr, entry + 12, g.part_blocks);
    mbr[510] = 0x55;
    mbr[511] = 0xAA;
    disk.write_raw(0, &mbr)?;
    for idx in 1..PART_START {
        disk.write_raw(idx, &zero)?;
    }

    let mut bpb = [0u8; BLOCK];
    bpb[0..3].copy_from_slice(&[0xEB, 0x3C, 0x90]);
    bpb[3..11].copy_from_slice(b"MSWIN4.1");
    put16(&mut bpb, 11, BLOCK as u16);
    bpb[13] = BLOCKS_PER_CLUSTER as u8;
    put16(&mut bpb, 14, RESERVED as u16);
    bpb[16] = FATS as u8;
    put16(&mut bpb, 17, ROOT_ENTRIES as u16);
    if g.part_blocks < 65536 {
        put16(&mut bpb, 19, g.part_blocks as u16);
    } else {
        put32(&mut bpb, 32, g.part_blocks);
    }
    bpb[21] = 0xF8;
    put16(&mut bpb, 22, g.fat_blocks as u16);
    put16(&mut bpb, 24, 32);
    put16(&mut bpb, 26, 64);
    put32(&mut bpb, 28, PART_START);
    bpb[36] = 0x80;
    bpb[38] = 0x29;
    put32(&mut bpb, 39, volume_id);
    bpb[43..54].copy_from_slice(label);
    bpb[54..62].copy_from_slice(b"FAT16   ");
    bpb[510] = 0x55;
    bpb[511] = 0xAA;

    let start = PART_START;
    disk.write_raw(start, &bpb)?;
    for idx in start + 1..start + RESERVED {
        disk.write_raw(idx, &zero)?;
    }

    let fat_start = start + RESERVED;
    for fat in 0..FATS {
        let first = fat_start + fat * g.fat_blocks;
        let mut head = [0u8; BLOCK];
        head[0..4].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]);
        disk.write_raw(first, &head)?;
        for idx in first + 1..first + g.fat_blocks {
            disk.write_raw(idx, &zero)?;
        }
    }

    let root_start = fat_start + FATS * g.fat_blocks;
    let mut root = [0u8; BLOCK];
    root[0..11].copy_from_slice(label);
    root[11] = 0x08;
    disk.write_raw(root_start, &root)?;
    for idx in root_start + 1..root_start + ROOT_BLOCKS {
        disk.write_raw(idx, &zero)?;
    }

    disk.flush()?;
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::MockFlash;
    use embedded_sdmmc::{Mode, TimeSource, Timestamp, VolumeIdx, VolumeManager};

    const DISK: usize = 12 * 1024 * 1024;

    struct Clock;

    impl TimeSource for Clock {
        fn get_timestamp(&self) -> Timestamp {
            Timestamp {
                year_since_1970: 56,
                zero_indexed_month: 11,
                zero_indexed_day: 9,
                hours: 12,
                minutes: 0,
                seconds: 0,
            }
        }
    }

    fn formatted() -> FlashDisk<MockFlash> {
        let disk = FlashDisk::new(MockFlash::with_size(DISK), 0, DISK as u32);
        format(&disk, b"RUSTFW     ", 0x1234_5678).unwrap();
        disk
    }

    fn append(disk: &FlashDisk<MockFlash>, name: &str, data: &[u8]) {
        let mgr = VolumeManager::new(disk, Clock);
        let volume = mgr.open_volume(VolumeIdx(0)).unwrap();
        let root = volume.open_root_dir().unwrap();
        let file = root
            .open_file_in_dir(name, Mode::ReadWriteCreateOrAppend)
            .unwrap();
        file.write(data).unwrap();
        file.close().unwrap();
        root.close().unwrap();
        volume.close().unwrap();
        disk.flush().unwrap();
    }

    fn read_all(disk: &FlashDisk<MockFlash>, name: &str) -> Vec<u8> {
        let mgr = VolumeManager::new(disk, Clock);
        let volume = mgr.open_volume(VolumeIdx(0)).unwrap();
        let root = volume.open_root_dir().unwrap();
        let file = root.open_file_in_dir(name, Mode::ReadOnly).unwrap();
        let mut out = Vec::new();
        let mut buf = [0u8; 100];
        while !file.is_eof() {
            let n = file.read(&mut buf).unwrap();
            out.extend_from_slice(&buf[..n]);
        }
        out
    }

    #[test]
    fn geometry_for_12_mb_is_fat16() {
        let g = geometry((DISK / BLOCK) as u32).unwrap();
        assert!(g.clusters >= MIN_CLUSTERS && g.clusters <= MAX_CLUSTERS);
        let used = RESERVED + FATS * g.fat_blocks + ROOT_BLOCKS + g.clusters * BLOCKS_PER_CLUSTER;
        assert!(used <= g.part_blocks);
        assert!((g.clusters + 2) * 2 <= g.fat_blocks * BLOCK as u32);
    }

    #[test]
    fn tiny_disk_is_rejected() {
        assert_eq!(geometry(1000), Err(DiskError::TooSmall));
        assert_eq!(geometry(4), Err(DiskError::TooSmall));
    }

    #[test]
    fn blank_flash_is_detected_and_does_not_mount() {
        let disk = FlashDisk::new(MockFlash::with_size(DISK), 0, DISK as u32);
        assert_eq!(disk.is_blank(), Ok(true));
        let mgr = VolumeManager::new(&disk, Clock);
        assert!(mgr.open_volume(VolumeIdx(0)).is_err());
    }

    #[test]
    fn formatted_disk_mounts_with_label() {
        let disk = formatted();
        assert_eq!(disk.is_blank(), Ok(false));
        let mgr = VolumeManager::new(&disk, Clock);
        let volume = mgr.open_volume(VolumeIdx(0)).unwrap();
        let root = volume.open_root_dir().unwrap();
        let mut files = 0;
        root.iterate_dir(|e| {
            if !e.attributes.is_volume() {
                files += 1;
            }
            core::ops::ControlFlow::Continue(())
        })
        .unwrap();
        assert_eq!(files, 0);
    }

    #[test]
    fn file_survives_remount() {
        let disk = formatted();
        append(&disk, "LOG.TXT", b"hello\n");
        append(&disk, "LOG.TXT", b"world\n");

        let flash = disk.into_inner().unwrap();
        let disk = FlashDisk::new(flash, 0, DISK as u32);
        assert_eq!(read_all(&disk, "LOG.TXT"), b"hello\nworld\n");
    }

    #[test]
    fn large_file_spanning_clusters() {
        let disk = formatted();
        let data: Vec<u8> = (0..20_000u32).map(|i| (i * 7 % 251) as u8).collect();
        append(&disk, "BIG.BIN", &data);
        let flash = disk.into_inner().unwrap();
        let disk = FlashDisk::new(flash, 0, DISK as u32);
        assert_eq!(read_all(&disk, "BIG.BIN"), data);
    }

    #[test]
    fn directory_lists_files_with_sizes() {
        let disk = formatted();
        append(&disk, "A.TXT", b"12345");
        append(&disk, "B.TXT", &[0u8; 3000]);
        let mgr = VolumeManager::new(&disk, Clock);
        let volume = mgr.open_volume(VolumeIdx(0)).unwrap();
        let root = volume.open_root_dir().unwrap();
        let mut seen = Vec::new();
        root.iterate_dir(|e| {
            if !e.attributes.is_volume() {
                seen.push((format!("{}", e.name), e.size));
            }
            core::ops::ControlFlow::Continue(())
        })
        .unwrap();
        seen.sort();
        assert_eq!(seen, vec![("A.TXT".into(), 5), ("B.TXT".into(), 3000)]);
    }

    #[test]
    fn appending_into_erased_space_avoids_erase() {
        let disk = formatted();
        append(&disk, "LOG.TXT", b"first line\n");
        let mut flash = disk.into_inner().unwrap();
        flash.erases = 0;
        let disk = FlashDisk::new(flash, 0, DISK as u32);
        for _ in 0..20 {
            append(&disk, "LOG.TXT", b"0123456789\n");
        }
        let flash = disk.into_inner().unwrap();
        assert!(flash.erases <= 60, "erases: {}", flash.erases);
    }

    #[test]
    fn reformat_wipes_files() {
        let disk = formatted();
        append(&disk, "OLD.TXT", b"x");
        format(&disk, b"RUSTFW     ", 1).unwrap();
        let mgr = VolumeManager::new(&disk, Clock);
        let volume = mgr.open_volume(VolumeIdx(0)).unwrap();
        let root = volume.open_root_dir().unwrap();
        assert!(!root.directory_entry_exists("OLD.TXT"));
    }

    #[test]
    fn out_of_range_block_is_an_error() {
        let disk = FlashDisk::new(MockFlash::with_size(SECTOR * 2), 0, (SECTOR * 2) as u32);
        let mut block = [Block::new()];
        assert_eq!(disk.read_blocks(&mut block, 16), Err(DiskError::OutOfRange));
    }
}
