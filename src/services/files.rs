use core::ops::ControlFlow;

use embedded_sdmmc::{Mode, TimeSource, Timestamp, VolumeIdx, VolumeManager};
use firmware_core::disk::{self, DiskError, FlashDisk};
use firmware_ui::{FileEntry, MAX_FILES};
use heapless::{String, Vec};
use log::{error, info, warn};
use static_cell::StaticCell;

use crate::services::storage::{FS_BASE, FS_SIZE, RomFlash};

pub const LABEL: &[u8; 11] = b"RUSTFW     ";
pub const BOOT_LOG: &str = "BOOT.LOG";
pub const BOOT_LOG_LIMIT: u32 = 32 * 1024;

type Disk = FlashDisk<RomFlash>;
type Fs = embedded_sdmmc::Error<DiskError>;

static DISK: StaticCell<Disk> = StaticCell::new();

struct FixedClock;

impl TimeSource for FixedClock {
    fn get_timestamp(&self) -> Timestamp {
        Timestamp {
            year_since_1970: 56,
            zero_indexed_month: 0,
            zero_indexed_day: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsState {
    Ready,
    Unformatted,
    Failed,
}

pub struct Files {
    disk: &'static Disk,
    state: FsState,
}

#[derive(Debug)]
pub enum FilesError {
    NotReady,
    Fs(Fs),
    Disk(DiskError),
}

impl From<Fs> for FilesError {
    fn from(e: Fs) -> Self {
        FilesError::Fs(e)
    }
}

impl From<DiskError> for FilesError {
    fn from(e: DiskError) -> Self {
        FilesError::Disk(e)
    }
}

impl Files {
    pub fn mount(flash: RomFlash) -> Self {
        let disk = DISK.init(FlashDisk::new(flash, FS_BASE, FS_SIZE));
        let mut files = Self {
            disk,
            state: FsState::Failed,
        };
        match disk.is_blank() {
            Ok(true) => {
                warn!("files: blank storage, formatting");
                if let Err(e) = files.format() {
                    error!("files: format failed: {e:?}");
                }
            }
            Ok(false) => files.state = files.probe(),
            Err(e) => error!("files: read failed: {e:?}"),
        }
        info!("files: {:?}", files.state);
        files
    }

    pub fn state(&self) -> FsState {
        self.state
    }

    fn manager(&self) -> VolumeManager<&'static Disk, FixedClock> {
        VolumeManager::new(self.disk, FixedClock)
    }

    fn probe(&self) -> FsState {
        let mgr = self.manager();
        match mgr.open_volume(VolumeIdx(0)) {
            Ok(volume) => {
                let _ = volume.close();
                FsState::Ready
            }
            Err(e) => {
                warn!("files: mount failed: {e:?}");
                FsState::Unformatted
            }
        }
    }

    fn ready(&self) -> Result<(), FilesError> {
        if self.state == FsState::Ready {
            Ok(())
        } else {
            Err(FilesError::NotReady)
        }
    }

    pub fn format(&mut self) -> Result<(), FilesError> {
        self.state = FsState::Failed;
        let g = disk::format(self.disk, LABEL, 0x5257_0001)?;
        info!(
            "files: formatted FAT16, {} clusters, {} KB",
            g.clusters,
            g.clusters * 2
        );
        self.state = self.probe();
        self.ready()
    }

    pub fn list(&self) -> Result<Vec<FileEntry, MAX_FILES>, FilesError> {
        self.ready()?;
        let mgr = self.manager();
        let volume = mgr.open_volume(VolumeIdx(0))?;
        let root = volume.open_root_dir()?;
        let mut out = Vec::new();
        root.iterate_dir(|e| {
            if e.attributes.is_volume() || e.attributes.is_directory() {
                return ControlFlow::Continue(());
            }
            let mut name: String<12> = String::new();
            let _ = core::fmt::write(&mut name, format_args!("{}", e.name));
            if out.push(FileEntry { name, size: e.size }).is_err() {
                return ControlFlow::Break(());
            }
            ControlFlow::Continue(())
        })?;
        root.close()?;
        volume.close()?;
        Ok(out)
    }

    pub fn append(&self, name: &str, data: &[u8], limit: u32) -> Result<u32, FilesError> {
        self.ready()?;
        let mgr = self.manager();
        let volume = mgr.open_volume(VolumeIdx(0))?;
        let root = volume.open_root_dir()?;
        let mut file = root.open_file_in_dir(name, Mode::ReadWriteCreateOrAppend)?;
        if file.length() + data.len() as u32 > limit {
            file.close()?;
            file = root.open_file_in_dir(name, Mode::ReadWriteCreateOrTruncate)?;
        }
        file.write(data)?;
        let length = file.length();
        file.close()?;
        root.close()?;
        volume.close()?;
        self.disk.flush()?;
        Ok(length)
    }

    pub fn export(&self, name: &str) -> Result<u32, FilesError> {
        self.ready()?;
        let mgr = self.manager();
        let volume = mgr.open_volume(VolumeIdx(0))?;
        let root = volume.open_root_dir()?;
        let file = root.open_file_in_dir(name, Mode::ReadOnly)?;
        let total = file.length();
        esp_println::println!("----- BEGIN {name} ({total} bytes) -----");
        let mut buf = [0u8; 128];
        while !file.is_eof() {
            let n = file.read(&mut buf)?;
            for line in buf[..n].split_inclusive(|b| *b == b'\n') {
                match core::str::from_utf8(line) {
                    Ok(text) => esp_println::print!("{text}"),
                    Err(_) => esp_println::print!("<{} bytes binary>", line.len()),
                }
            }
        }
        esp_println::println!("----- END {name} -----");
        file.close()?;
        root.close()?;
        volume.close()?;
        Ok(total)
    }
}
