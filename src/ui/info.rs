use firmware_core::settings::Settings;
use firmware_ui::SystemInfo;
use heapless::String;

pub struct StaticInfo {
    pub psram_kb: u32,
    pub cpu_mhz: u32,
    pub reset: String<16>,
    pub nfc: Option<(u8, u8)>,
    pub wifi: bool,
}

pub fn system_info(s: &StaticInfo, settings: &Settings) -> SystemInfo {
    let used = esp_alloc::HEAP.used() as u32;
    let free = esp_alloc::HEAP.free() as u32;
    SystemInfo {
        heap_used: used,
        heap_total: used + free,
        psram_kb: s.psram_kb,
        cpu_mhz: s.cpu_mhz,
        boot_count: settings.boot_count,
        reset: s.reset.clone(),
    }
}
