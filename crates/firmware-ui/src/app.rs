use core::fmt::Write;

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use firmware_core::input::{Button, ButtonAction, ButtonEvent};
use heapless::{String, Vec};

use crate::icons::{self, Icon};
use crate::list::{ListChange, ListState};
use crate::theme::{COMPACT, ListLayout, ROW_W, TALL};
use crate::widgets::{self, DialogView, Hint, Key, RowView};

pub const BOOT_MS: u64 = 1200;
const STACK_DEPTH: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppId {
    Wifi,
    Ble,
    Nfc,
    Files,
    Diagnostics,
    Settings,
    Ir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Ready,
    Planned(u8),
    NotConnected,
    Disabled,
}

impl Availability {
    pub const fn tag(self) -> &'static str {
        match self {
            Availability::Ready => ">",
            Availability::Planned(_) => "soon",
            Availability::NotConnected => "n/c",
            Availability::Disabled => "off",
        }
    }

    pub const fn is_ready(self) -> bool {
        matches!(self, Availability::Ready)
    }
}

struct HomeEntry {
    id: AppId,
    label: &'static str,
    about: &'static str,
    icon: &'static Icon,
    availability: Availability,
    subtitle: String<20>,
}

const fn entry(
    id: AppId,
    label: &'static str,
    about: &'static str,
    icon: &'static Icon,
    availability: Availability,
) -> HomeEntry {
    HomeEntry {
        id,
        label,
        about,
        icon,
        availability,
        subtitle: String::new(),
    }
}

impl HomeEntry {
    fn subtitle(&self) -> &str {
        if !self.subtitle.is_empty() {
            return &self.subtitle;
        }
        match self.availability {
            Availability::Ready => self.about,
            Availability::Planned(_) => "Coming soon",
            Availability::NotConnected => "Not connected",
            Availability::Disabled => "Disabled",
        }
    }
}

const HOME_LEN: usize = 7;
const STATUS_TEXT_X: usize = 5 + icons::SIZE as usize + 6;
pub const TOAST_MS: u64 = 1500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Boot,
    Home,
    Diagnostics,
    Settings,
    DisplayTest,
    Files,
    Wifi,
}

impl Screen {
    pub const fn title(self) -> &'static str {
        match self {
            Screen::Boot => "",
            Screen::Home => widgets::OS_NAME,
            Screen::Diagnostics => "Diagnostics",
            Screen::Settings => "Settings",
            Screen::DisplayTest => "Display test",
            Screen::Files => "Files",
            Screen::Wifi => "Wi-Fi",
        }
    }
}

const SETTINGS_ITEMS: [&str; 5] = [
    "About",
    "Display test",
    "Reset settings",
    "Format storage",
    "Reboot",
];

pub const MAX_FILES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String<12>,
    pub size: u32,
}

struct FileRow {
    entry: FileEntry,
    tag: String<8>,
}

fn size_text(size: u32) -> String<8> {
    let mut out = String::new();
    let _ = if size < 1024 {
        write!(out, "{size}B")
    } else if size < 1024 * 1024 {
        write!(out, "{}K", size.div_ceil(1024))
    } else {
        write!(out, "{}M", size / (1024 * 1024))
    };
    out
}

pub const MAX_NETWORKS: usize = 16;
const WIFI_FIXED_ROWS: usize = 2;
const CHAR_W: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiStatus {
    Idle,
    Scanning,
    Connecting(String<32>),
    Connected { ssid: String<32>, ip: String<16> },
    Failed(String<32>),
}

impl WifiStatus {
    const fn tag(&self) -> &'static str {
        match self {
            WifiStatus::Idle | WifiStatus::Scanning => "",
            WifiStatus::Connecting(_) => "...",
            WifiStatus::Connected { .. } => "OK",
            WifiStatus::Failed(_) => "fail",
        }
    }

    fn text(&self) -> &str {
        match self {
            WifiStatus::Idle => "Not connected",
            WifiStatus::Scanning => "Scanning...",
            WifiStatus::Connecting(ssid)
            | WifiStatus::Connected { ssid, .. }
            | WifiStatus::Failed(ssid) => ssid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub ssid: String<32>,
    pub rssi: i8,
    pub secure: bool,
}

struct NetworkRow {
    network: Network,
    label: String<20>,
    tag: String<8>,
}

fn fit<const N: usize>(text: &str, max_chars: usize) -> String<N> {
    let mut out = String::new();
    let count = text.chars().count();
    let keep = if count > max_chars {
        max_chars.saturating_sub(1)
    } else {
        count
    };
    for ch in text.chars().take(keep) {
        if out.push(ch).is_err() {
            return out;
        }
    }
    if count > max_chars {
        let _ = out.push('~');
    }
    out
}

fn label_chars(text_x: usize, tag: &str) -> usize {
    let tag_w = tag.chars().count() * CHAR_W;
    let gap = if tag.is_empty() { 0 } else { CHAR_W };
    (ROW_W as usize - 3).saturating_sub(text_x + tag_w + gap) / CHAR_W
}

fn network_row(network: Network) -> NetworkRow {
    let mut tag = String::new();
    if network.secure {
        let _ = tag.push('*');
    }
    let _ = write!(tag, "{}", network.rssi);
    let label = fit(&network.ssid, label_chars(6, &tag));
    NetworkRow {
        network,
        label,
        tag,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Reboot,
    ResetSettings,
    FormatStorage,
    ListFiles,
    WifiScan,
    WifiConnect(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dirty {
    pub full: bool,
    pub status: bool,
    pub content: bool,
    pub rows: u32,
    pub dialog: bool,
    pub footer: bool,
}

impl Dirty {
    pub const NONE: Dirty = Dirty {
        full: false,
        status: false,
        content: false,
        rows: 0,
        dialog: false,
        footer: false,
    };

    pub const FULL: Dirty = Dirty {
        full: true,
        ..Dirty::NONE
    };

    pub const fn is_empty(&self) -> bool {
        !self.full
            && !self.status
            && !self.content
            && self.rows == 0
            && !self.dialog
            && !self.footer
    }

    pub fn merge(&mut self, other: Dirty) {
        self.full |= other.full;
        self.status |= other.status;
        self.content |= other.content;
        self.rows |= other.rows;
        self.dialog |= other.dialog;
        self.footer |= other.footer;
    }

    const fn footer() -> Dirty {
        Dirty {
            footer: true,
            ..Dirty::NONE
        }
    }

    const fn status() -> Dirty {
        Dirty {
            status: true,
            ..Dirty::NONE
        }
    }

    const fn content() -> Dirty {
        Dirty {
            content: true,
            ..Dirty::NONE
        }
    }

    const fn dialog() -> Dirty {
        Dirty {
            dialog: true,
            ..Dirty::NONE
        }
    }

    const fn rows(mask: u32) -> Dirty {
        Dirty {
            rows: mask,
            ..Dirty::NONE
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UiOutput {
    pub dirty: Dirty,
    pub command: Option<Command>,
}

impl From<Dirty> for UiOutput {
    fn from(dirty: Dirty) -> Self {
        UiOutput {
            dirty,
            command: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemInfo {
    pub heap_used: u32,
    pub heap_total: u32,
    pub psram_kb: u32,
    pub cpu_mhz: u32,
    pub boot_count: u32,
    pub reset: String<16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogKind {
    Info,
    Confirm(Command),
}

struct Dialog {
    kind: DialogKind,
    title: &'static str,
    message: String<64>,
    buttons: &'static [&'static str],
    focus: usize,
}

const OK_BUTTONS: &[&str] = &["OK"];
const REBOOT_BUTTONS: &[&str] = &["Cancel", "Reboot"];
const RESET_BUTTONS: &[&str] = &["Cancel", "Reset"];
const FORMAT_BUTTONS: &[&str] = &["Cancel", "Format"];

pub struct UiApp {
    version: &'static str,
    stack: Vec<Screen, STACK_DEPTH>,
    home: ListState,
    settings: ListState,
    files: ListState,
    file_rows: Vec<FileRow, MAX_FILES>,
    wifi: ListState,
    wifi_status: WifiStatus,
    wifi_label: String<20>,
    networks: Vec<NetworkRow, MAX_NETWORKS>,
    apps: [HomeEntry; HOME_LEN],
    dialog: Option<Dialog>,
    toast: Option<(String<20>, u64)>,
    now_ms: u64,
    boot_pct: u32,
    clock: String<10>,
    uptime_s: u32,
    uptime: String<10>,
    time_of_day: Option<u32>,
    info: SystemInfo,
}

impl UiApp {
    pub fn new(version: &'static str) -> Self {
        let mut stack = Vec::new();
        let _ = stack.push(Screen::Boot);
        Self {
            version,
            stack,
            home: ListState::default(),
            settings: ListState::default(),
            files: ListState::default(),
            file_rows: Vec::new(),
            wifi: ListState::default(),
            wifi_status: WifiStatus::Idle,
            wifi_label: fit(WifiStatus::Idle.text(), label_chars(STATUS_TEXT_X, "")),
            networks: Vec::new(),
            apps: [
                entry(
                    AppId::Wifi,
                    "Wi-Fi",
                    "Networks",
                    &icons::WIFI,
                    Availability::Planned(4),
                ),
                entry(
                    AppId::Ble,
                    "Bluetooth",
                    "Nearby devices",
                    &icons::BLE,
                    Availability::Planned(4),
                ),
                entry(
                    AppId::Nfc,
                    "NFC",
                    "Cards and tags",
                    &icons::NFC,
                    Availability::NotConnected,
                ),
                entry(
                    AppId::Ir,
                    "Infrared",
                    "Remotes",
                    &icons::IR,
                    Availability::Planned(6),
                ),
                entry(
                    AppId::Files,
                    "Files",
                    "Internal storage",
                    &icons::FOLDER,
                    Availability::NotConnected,
                ),
                entry(
                    AppId::Diagnostics,
                    "Diagnostics",
                    "System status",
                    &icons::CHART,
                    Availability::Ready,
                ),
                entry(
                    AppId::Settings,
                    "Settings",
                    "Device options",
                    &icons::GEAR,
                    Availability::Ready,
                ),
            ],
            toast: None,
            now_ms: 0,
            boot_pct: 0,
            dialog: None,
            clock: String::new(),
            uptime_s: 0,
            uptime: String::new(),
            time_of_day: None,
            info: SystemInfo::default(),
        }
    }

    pub fn screen(&self) -> Screen {
        self.stack.last().copied().unwrap_or(Screen::Home)
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn selected_app(&self) -> AppId {
        self.apps[self.home.selected].id
    }

    pub fn availability(&self, id: AppId) -> Availability {
        self.apps
            .iter()
            .find(|e| e.id == id)
            .map_or(Availability::Disabled, |e| e.availability)
    }

    pub fn set_availability(&mut self, id: AppId, availability: Availability) -> Dirty {
        let Some(index) = self.apps.iter().position(|e| e.id == id) else {
            return Dirty::NONE;
        };
        if self.apps[index].availability == availability {
            return Dirty::NONE;
        }
        self.apps[index].availability = availability;
        self.home_row_dirty(index)
    }

    pub fn tick(&mut self, now_ms: u64) -> Dirty {
        self.now_ms = now_ms;
        let mut dirty = Dirty::NONE;
        if let Some((_, until)) = &self.toast
            && now_ms >= *until
        {
            self.toast = None;
            dirty.merge(Dirty::footer());
        }
        if self.screen() == Screen::Boot {
            if now_ms >= BOOT_MS {
                dirty.merge(self.go_home());
            } else {
                let pct = (now_ms * 10 / BOOT_MS) as u32 * 10;
                if pct != self.boot_pct {
                    self.boot_pct = pct;
                    dirty.merge(Dirty::content());
                }
            }
        }
        dirty
    }

    pub fn show_toast(&mut self, text: &str) -> Dirty {
        let mut msg: String<20> = String::new();
        for ch in text.chars() {
            if msg.push(ch).is_err() {
                break;
            }
        }
        self.toast = Some((msg, self.now_ms + TOAST_MS));
        if self.screen() == Screen::Boot {
            Dirty::NONE
        } else {
            Dirty::footer()
        }
    }

    pub fn toast(&self) -> Option<&str> {
        self.toast.as_ref().map(|(t, _)| t.as_str())
    }

    pub fn set_subtitle(&mut self, id: AppId, text: &str) -> Dirty {
        let Some(index) = self.apps.iter().position(|e| e.id == id) else {
            return Dirty::NONE;
        };
        let mut sub: String<20> = String::new();
        for ch in text.chars() {
            if sub.push(ch).is_err() {
                break;
            }
        }
        if self.apps[index].subtitle == sub {
            return Dirty::NONE;
        }
        self.apps[index].subtitle = sub;
        self.home_row_dirty(index)
    }

    fn home_row_dirty(&self, index: usize) -> Dirty {
        if self.screen() != Screen::Home {
            Dirty::NONE
        } else if self.dialog.is_some() {
            Dirty::content()
        } else {
            Dirty::rows(1 << index)
        }
    }

    pub fn set_time_of_day(&mut self, seconds: Option<u32>) {
        self.time_of_day = seconds;
    }

    pub fn set_uptime(&mut self, seconds: u32) -> Dirty {
        self.uptime_s = seconds;
        let mut text: String<10> = String::new();
        let _ = write!(
            text,
            "{}:{:02}:{:02}",
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        );
        let clock = match self.time_of_day {
            Some(t) => {
                let mut hm: String<10> = String::new();
                let _ = write!(hm, "{:02}:{:02}", t / 3600 % 24, t / 60 % 60);
                hm
            }
            None => text.clone(),
        };
        if text == self.uptime && clock == self.clock {
            return Dirty::NONE;
        }
        let status_changed = clock != self.clock;
        self.uptime = text;
        self.clock = clock;
        if !status_changed && self.screen() != Screen::Diagnostics {
            return Dirty::NONE;
        }
        match self.screen() {
            Screen::Boot => Dirty::NONE,
            Screen::Diagnostics => {
                let mut d = Dirty::status();
                d.merge(Dirty::content());
                d
            }
            _ => Dirty::status(),
        }
    }

    pub fn set_system_info(&mut self, info: SystemInfo) -> Dirty {
        if info == self.info {
            return Dirty::NONE;
        }
        self.info = info;
        if self.screen() == Screen::Diagnostics {
            Dirty::content()
        } else {
            Dirty::NONE
        }
    }

    pub fn handle(&mut self, event: ButtonEvent) -> UiOutput {
        match (event.button, event.action) {
            (_, ButtonAction::Released) => return UiOutput::default(),
            (Button::Back, ButtonAction::LongPressed) => {
                return if self.screen() != Screen::Home || self.dialog.is_some() {
                    self.go_home().into()
                } else {
                    UiOutput::default()
                };
            }
            (_, ButtonAction::LongPressed) => return UiOutput::default(),
            (_, ButtonAction::Pressed) => {}
        }

        if self.screen() == Screen::Boot {
            return self.go_home().into();
        }
        if self.dialog.is_some() {
            return self.handle_dialog(event.button);
        }
        match self.screen() {
            Screen::Home => self.handle_home(event.button),
            Screen::Settings => self.handle_settings(event.button),
            Screen::Files => self.handle_files(event.button),
            Screen::Wifi => self.handle_wifi(event.button),
            Screen::Diagnostics | Screen::DisplayTest => self.handle_leaf(event.button).into(),
            Screen::Boot => UiOutput::default(),
        }
    }

    fn go_home(&mut self) -> Dirty {
        self.stack.clear();
        let _ = self.stack.push(Screen::Home);
        self.dialog = None;
        Dirty::FULL
    }

    fn push(&mut self, screen: Screen) -> Dirty {
        if self.stack.push(screen).is_err() {
            return Dirty::NONE;
        }
        match screen {
            Screen::Settings => self.settings = ListState::default(),
            Screen::Files => self.files = ListState::default(),
            Screen::Wifi => self.wifi = ListState::default(),
            _ => {}
        }
        Dirty::FULL
    }

    fn pop(&mut self) -> Dirty {
        if self.stack.len() <= 1 {
            return Dirty::NONE;
        }
        self.stack.pop();
        Dirty::FULL
    }

    fn list_nav(
        state: &mut ListState,
        len: usize,
        layout: ListLayout,
        button: Button,
    ) -> Option<Dirty> {
        let delta = match button {
            Button::Up => -1,
            Button::Down => 1,
            _ => return None,
        };
        Some(match state.move_by(delta, len, layout.visible) {
            ListChange::None => Dirty::NONE,
            ListChange::Rows { old, new } => Dirty::rows((1 << old) | (1 << new)),
            ListChange::Scrolled => Dirty::content(),
        })
    }

    fn handle_home(&mut self, button: Button) -> UiOutput {
        if let Some(d) = Self::list_nav(&mut self.home, HOME_LEN, TALL, button) {
            return d.into();
        }
        if !matches!(button, Button::Ok | Button::Right) {
            return UiOutput::default();
        }
        let entry = &self.apps[self.home.selected];
        let label = entry.label;
        let dirty = match (entry.availability, entry.id) {
            (Availability::Ready, AppId::Files) => {
                return UiOutput {
                    dirty: self.push(Screen::Files),
                    command: Some(Command::ListFiles),
                };
            }
            (Availability::Ready, AppId::Wifi) => {
                return UiOutput {
                    dirty: self.push(Screen::Wifi),
                    command: Some(Command::WifiScan),
                };
            }
            (Availability::Ready, AppId::Diagnostics) => self.push(Screen::Diagnostics),
            (Availability::Ready, AppId::Settings) => self.push(Screen::Settings),
            (Availability::Ready, _) => {
                self.info_dialog(label, format_args!("Not implemented\nyet"))
            }
            (Availability::Planned(_), _) => {
                self.info_dialog(label, format_args!("Coming in a\nfuture update"))
            }
            (Availability::NotConnected, _) => {
                self.info_dialog(label, format_args!("Module not\nconnected"))
            }
            (Availability::Disabled, _) => {
                self.info_dialog(label, format_args!("Disabled in\nthis version"))
            }
        };
        dirty.into()
    }

    fn handle_files(&mut self, button: Button) -> UiOutput {
        if let Some(d) = Self::list_nav(&mut self.files, self.file_rows.len(), COMPACT, button) {
            return d.into();
        }
        match button {
            Button::Back | Button::Left => self.pop().into(),
            Button::Ok | Button::Right => {
                let Some(row) = self.file_rows.get(self.files.selected) else {
                    return UiOutput::default();
                };
                let name = row.entry.name.clone();
                let size = row.entry.size;
                self.info_dialog("File", format_args!("{name}\n{size} bytes"))
                    .into()
            }
            _ => UiOutput::default(),
        }
    }

    pub fn set_files<I>(&mut self, entries: I) -> Dirty
    where
        I: IntoIterator<Item = FileEntry>,
    {
        self.file_rows.clear();
        for entry in entries {
            let tag = size_text(entry.size);
            if self.file_rows.push(FileRow { entry, tag }).is_err() {
                break;
            }
        }
        self.files = ListState::default();
        if self.screen() == Screen::Files {
            Dirty::content()
        } else {
            Dirty::NONE
        }
    }

    pub fn file_count(&self) -> usize {
        self.file_rows.len()
    }

    fn wifi_len(&self) -> usize {
        WIFI_FIXED_ROWS + self.networks.len()
    }

    fn handle_wifi(&mut self, button: Button) -> UiOutput {
        let len = self.wifi_len();
        if let Some(d) = Self::list_nav(&mut self.wifi, len, COMPACT, button) {
            return d.into();
        }
        match button {
            Button::Back | Button::Left => self.pop().into(),
            Button::Ok | Button::Right => match self.wifi.selected {
                0 => match &self.wifi_status {
                    WifiStatus::Connected { ssid, ip } => {
                        let name: String<18> = fit(ssid, 18);
                        let ip = ip.clone();
                        self.info_dialog("Connected", format_args!("{name}\n{ip}"))
                            .into()
                    }
                    _ => UiOutput::default(),
                },
                1 => UiOutput {
                    dirty: Dirty::NONE,
                    command: Some(Command::WifiScan),
                },
                i => UiOutput {
                    dirty: Dirty::NONE,
                    command: Some(Command::WifiConnect(i - WIFI_FIXED_ROWS)),
                },
            },
            _ => UiOutput::default(),
        }
    }

    pub fn wifi_status(&self) -> &WifiStatus {
        &self.wifi_status
    }

    pub fn set_wifi_status(&mut self, status: WifiStatus) -> Dirty {
        if status == self.wifi_status {
            return Dirty::NONE;
        }
        self.wifi_label = fit(status.text(), label_chars(STATUS_TEXT_X, status.tag()));
        self.wifi_status = status;
        if self.screen() != Screen::Wifi {
            Dirty::NONE
        } else if self.dialog.is_some() {
            Dirty::content()
        } else {
            Dirty::rows(1)
        }
    }

    pub fn set_networks<I>(&mut self, networks: I) -> Dirty
    where
        I: IntoIterator<Item = Network>,
    {
        self.networks.clear();
        for network in networks {
            let pos = self
                .networks
                .iter()
                .position(|r| r.network.rssi < network.rssi)
                .unwrap_or(self.networks.len());
            if pos >= MAX_NETWORKS {
                continue;
            }
            if self.networks.is_full() {
                self.networks.pop();
            }
            let _ = self.networks.insert(pos, network_row(network));
        }
        let len = self.wifi_len();
        let visible = COMPACT.visible;
        if self.wifi.selected >= len {
            self.wifi = ListState::default();
        }
        self.wifi.scroll = self
            .wifi
            .scroll
            .min(self.wifi.selected)
            .min(len.saturating_sub(visible));
        if self.wifi.selected >= self.wifi.scroll + visible {
            self.wifi.scroll = self.wifi.selected + 1 - visible;
        }
        if self.screen() == Screen::Wifi {
            Dirty::content()
        } else {
            Dirty::NONE
        }
    }

    pub fn network_count(&self) -> usize {
        self.networks.len()
    }

    pub fn network(&self, index: usize) -> Option<&Network> {
        self.networks.get(index).map(|r| &r.network)
    }

    fn handle_settings(&mut self, button: Button) -> UiOutput {
        if let Some(d) = Self::list_nav(&mut self.settings, SETTINGS_ITEMS.len(), COMPACT, button) {
            return d.into();
        }
        match button {
            Button::Back | Button::Left => self.pop().into(),
            Button::Ok | Button::Right => match self.settings.selected {
                0 => {
                    let version = self.version;
                    self.info_dialog(
                        "About",
                        format_args!("Hi OS v{version}\nESP32-S3 N16R8\nRust + Embassy"),
                    )
                    .into()
                }
                1 => self.push(Screen::DisplayTest).into(),
                2 => self
                    .confirm_dialog(
                        Command::ResetSettings,
                        "Reset?",
                        "Erase saved\nsettings?",
                        RESET_BUTTONS,
                    )
                    .into(),
                3 => self
                    .confirm_dialog(
                        Command::FormatStorage,
                        "Format?",
                        "Delete all\nfiles?",
                        FORMAT_BUTTONS,
                    )
                    .into(),
                _ => self
                    .confirm_dialog(
                        Command::Reboot,
                        "Reboot?",
                        "Restart the\ndevice now?",
                        REBOOT_BUTTONS,
                    )
                    .into(),
            },
            _ => UiOutput::default(),
        }
    }

    fn handle_leaf(&mut self, button: Button) -> Dirty {
        match button {
            Button::Back | Button::Left => self.pop(),
            _ => Dirty::NONE,
        }
    }

    fn confirm_dialog(
        &mut self,
        command: Command,
        title: &'static str,
        text: &str,
        buttons: &'static [&'static str],
    ) -> Dirty {
        let mut message = String::new();
        let _ = message.push_str(text);
        self.dialog = Some(Dialog {
            kind: DialogKind::Confirm(command),
            title,
            message,
            buttons,
            focus: 0,
        });
        Dirty::dialog()
    }

    fn info_dialog(&mut self, title: &'static str, args: core::fmt::Arguments<'_>) -> Dirty {
        let mut message = String::new();
        let _ = message.write_fmt(args);
        self.dialog = Some(Dialog {
            kind: DialogKind::Info,
            title,
            message,
            buttons: OK_BUTTONS,
            focus: 0,
        });
        Dirty::dialog()
    }

    fn handle_dialog(&mut self, button: Button) -> UiOutput {
        let Some(dialog) = self.dialog.as_mut() else {
            return UiOutput::default();
        };
        let count = dialog.buttons.len();
        match button {
            Button::Left | Button::Up if count > 1 => {
                dialog.focus = (dialog.focus + count - 1) % count;
                Dirty::dialog().into()
            }
            Button::Right | Button::Down if count > 1 => {
                dialog.focus = (dialog.focus + 1) % count;
                Dirty::dialog().into()
            }
            Button::Ok => {
                let command = match dialog.kind {
                    DialogKind::Confirm(command) if dialog.focus == 1 => Some(command),
                    _ => None,
                };
                self.dialog = None;
                UiOutput {
                    dirty: Dirty::content(),
                    command,
                }
            }
            Button::Back => {
                self.dialog = None;
                Dirty::content().into()
            }
            _ => UiOutput::default(),
        }
    }

    fn home_row(&self, index: usize) -> RowView<'_> {
        let e = &self.apps[index];
        RowView {
            icon: Some(e.icon),
            label: e.label,
            subtitle: e.subtitle(),
            tag: if e.availability.is_ready() { ">" } else { "" },
            enabled: e.availability.is_ready(),
        }
    }

    fn settings_row(&self, index: usize) -> RowView<'_> {
        RowView {
            icon: None,
            label: SETTINGS_ITEMS[index],
            subtitle: "",
            tag: ">",
            enabled: true,
        }
    }

    fn file_row(&self, index: usize) -> RowView<'_> {
        match self.file_rows.get(index) {
            Some(row) => RowView {
                icon: None,
                label: &row.entry.name,
                subtitle: "",
                tag: &row.tag,
                enabled: true,
            },
            None => RowView {
                icon: None,
                label: "",
                subtitle: "",
                tag: "",
                enabled: false,
            },
        }
    }

    fn wifi_row(&self, index: usize) -> RowView<'_> {
        match index {
            0 => RowView {
                icon: Some(&icons::WIFI),
                label: &self.wifi_label,
                subtitle: "",
                tag: self.wifi_status.tag(),
                enabled: true,
            },
            1 => RowView {
                icon: None,
                label: "Scan again",
                subtitle: "",
                tag: "",
                enabled: true,
            },
            i => match self.networks.get(i - WIFI_FIXED_ROWS) {
                Some(row) => RowView {
                    icon: None,
                    label: &row.label,
                    subtitle: "",
                    tag: &row.tag,
                    enabled: true,
                },
                None => RowView {
                    icon: None,
                    label: "",
                    subtitle: "",
                    tag: "",
                    enabled: false,
                },
            },
        }
    }

    fn list_view(&self) -> Option<(&ListState, usize, ListLayout)> {
        match self.screen() {
            Screen::Home => Some((&self.home, HOME_LEN, TALL)),
            Screen::Settings => Some((&self.settings, SETTINGS_ITEMS.len(), COMPACT)),
            Screen::Files if !self.file_rows.is_empty() => {
                Some((&self.files, self.file_rows.len(), COMPACT))
            }
            Screen::Wifi => Some((&self.wifi, self.wifi_len(), COMPACT)),
            _ => None,
        }
    }

    fn row_view(&self, index: usize) -> RowView<'_> {
        match self.screen() {
            Screen::Settings => self.settings_row(index),
            Screen::Files => self.file_row(index),
            Screen::Wifi => self.wifi_row(index),
            _ => self.home_row(index),
        }
    }

    pub fn render<D>(&self, d: &mut D, dirty: Dirty) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        let screen = self.screen();
        if screen == Screen::Boot {
            if dirty.full {
                widgets::boot_screen(d, self.version)?;
            }
            if dirty.full || dirty.content {
                widgets::boot_progress(d, self.boot_pct)?;
            }
            return Ok(());
        }
        if screen == Screen::DisplayTest {
            if dirty.full {
                widgets::display_test(d)?;
            }
            return Ok(());
        }

        if dirty.full || dirty.status {
            widgets::status_bar(d, screen.title(), &self.clock)?;
        }
        if dirty.full || dirty.content || dirty.dialog || dirty.footer {
            widgets::footer(d, self.hints(), self.toast())?;
        }
        if dirty.full || dirty.content {
            self.render_content(d)?;
        } else if dirty.rows != 0 {
            self.render_rows(d, dirty.rows)?;
        }
        if let Some(dialog) = &self.dialog
            && (dirty.full || dirty.content || dirty.dialog)
        {
            widgets::dialog(
                d,
                &DialogView {
                    title: dialog.title,
                    message: &dialog.message,
                    buttons: dialog.buttons,
                    focus: dialog.focus,
                },
            )?;
        }
        Ok(())
    }

    fn hints(&self) -> &'static [Hint] {
        const MOVE: Hint = Hint {
            key: Key::UpDown,
            label: "Move",
        };
        const OPEN: Hint = Hint {
            key: Key::Ok,
            label: "Open",
        };
        const BACK: Hint = Hint {
            key: Key::Back,
            label: "Back",
        };
        const CHOOSE: Hint = Hint {
            key: Key::UpDown,
            label: "Choose",
        };
        const CONFIRM: Hint = Hint {
            key: Key::Ok,
            label: "OK",
        };
        const CLOSE: Hint = Hint {
            key: Key::Ok,
            label: "Close",
        };
        if let Some(dialog) = &self.dialog {
            return if dialog.buttons.len() > 1 {
                &[CHOOSE, CONFIRM]
            } else {
                &[CLOSE]
            };
        }
        match self.screen() {
            Screen::Home => &[MOVE, OPEN],
            Screen::Settings => &[MOVE, OPEN, BACK],
            Screen::Files if self.file_rows.is_empty() => &[BACK],
            Screen::Files => &[MOVE, OPEN, BACK],
            Screen::Wifi => &[MOVE, OPEN, BACK],
            _ => &[BACK],
        }
    }

    fn render_content<D>(&self, d: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        if let Some((state, len, layout)) = self.list_view() {
            let mut drawn = 0;
            for slot in 0..layout.visible {
                let index = state.scroll + slot;
                if index >= len {
                    break;
                }
                let row = self.row_view(index);
                widgets::list_row(d, layout, slot, &row, index == state.selected)?;
                drawn += 1;
            }
            widgets::list_filler(d, layout, drawn)?;
            return widgets::scrollbar(d, layout, len, state.scroll);
        }

        match self.screen() {
            Screen::Diagnostics => self.render_diagnostics(d),
            Screen::Files => {
                widgets::info_line(d, 0, "No files", "")?;
                widgets::info_filler(d, 1)
            }
            _ => widgets::clear_content(d),
        }
    }

    fn render_rows<D>(&self, d: &mut D, mask: u32) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        let Some((state, len, layout)) = self.list_view() else {
            return Ok(());
        };
        for index in 0..len.min(32) {
            if mask & (1 << index) == 0 {
                continue;
            }
            if let Some(slot) = state.slot_of(index, layout.visible) {
                let row = self.row_view(index);
                widgets::list_row(d, layout, slot, &row, index == state.selected)?;
            }
        }
        Ok(())
    }

    fn render_diagnostics<D>(&self, d: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        let mut heap: String<20> = String::new();
        let _ = write!(
            heap,
            "{}/{} KB",
            self.info.heap_used / 1024,
            self.info.heap_total / 1024
        );
        let mut psram: String<12> = String::new();
        let _ = write!(psram, "{} KB", self.info.psram_kb);
        let mut cpu: String<12> = String::new();
        let _ = write!(cpu, "{} MHz", self.info.cpu_mhz);
        let mut fw: String<12> = String::new();
        let _ = write!(fw, "v{}", self.version);

        let mut boots: String<12> = String::new();
        let _ = write!(boots, "{}", self.info.boot_count);

        let lines: [(&str, &str); 7] = [
            ("Uptime", &self.uptime),
            ("Heap", &heap),
            ("PSRAM", &psram),
            ("CPU", &cpu),
            ("Boots", &boots),
            ("Reset", &self.info.reset),
            ("Firmware", &fw),
        ];
        for (i, (label, value)) in lines.iter().enumerate() {
            widgets::info_line(d, i, label, value)?;
        }
        widgets::info_filler(d, lines.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(button: Button) -> ButtonEvent {
        ButtonEvent {
            button,
            action: ButtonAction::Pressed,
        }
    }

    fn booted() -> UiApp {
        let mut app = UiApp::new("0.1.0");
        assert_eq!(app.tick(BOOT_MS), Dirty::FULL);
        app
    }

    fn select(app: &mut UiApp, id: AppId) {
        while app.selected_app() != id {
            app.handle(press(Button::Down));
        }
    }

    #[test]
    fn wall_clock_replaces_uptime_in_status_bar() {
        let mut app = booted();
        assert_eq!(app.set_uptime(5), Dirty::status());
        app.set_time_of_day(Some(14 * 3600 + 7 * 60 + 30));
        assert_eq!(app.set_uptime(6), Dirty::status());
        assert_eq!(app.clock.as_str(), "14:07");
        assert_eq!(app.uptime.as_str(), "0:00:06");
        assert!(app.set_uptime(7).is_empty());
    }

    #[test]
    fn boot_waits_then_goes_home() {
        let mut app = UiApp::new("0.1.0");
        assert_eq!(app.screen(), Screen::Boot);
        assert_eq!(app.tick(BOOT_MS / 2), Dirty::content());
        assert!(app.tick(BOOT_MS / 2 + 1).is_empty());
        assert_eq!(app.tick(BOOT_MS), Dirty::FULL);
        assert_eq!(app.screen(), Screen::Home);
    }

    #[test]
    fn any_press_skips_boot() {
        let mut app = UiApp::new("0.1.0");
        assert_eq!(app.handle(press(Button::Ok)).dirty, Dirty::FULL);
        assert_eq!(app.screen(), Screen::Home);
    }

    #[test]
    fn release_events_are_ignored() {
        let mut app = booted();
        let out = app.handle(ButtonEvent {
            button: Button::Down,
            action: ButtonAction::Released,
        });
        assert_eq!(out, UiOutput::default());
        assert_eq!(app.selected_app(), AppId::Wifi);
    }

    #[test]
    fn focus_move_marks_only_two_rows() {
        let mut app = booted();
        let out = app.handle(press(Button::Down));
        assert_eq!(out.dirty, Dirty::rows(0b11));
        assert_eq!(app.selected_app(), AppId::Ble);
    }

    #[test]
    fn scrolling_marks_content() {
        let mut app = booted();
        for _ in 0..TALL.visible - 1 {
            app.handle(press(Button::Down));
        }
        assert_eq!(app.handle(press(Button::Down)).dirty, Dirty::content());
    }

    #[test]
    fn opens_diagnostics_and_back_returns_home_with_focus_kept() {
        let mut app = booted();
        select(&mut app, AppId::Diagnostics);
        assert_eq!(app.handle(press(Button::Ok)).dirty, Dirty::FULL);
        assert_eq!(app.screen(), Screen::Diagnostics);
        assert_eq!(app.depth(), 2);
        assert_eq!(app.handle(press(Button::Back)).dirty, Dirty::FULL);
        assert_eq!(app.screen(), Screen::Home);
        assert_eq!(app.selected_app(), AppId::Diagnostics);
    }

    #[test]
    fn back_on_home_does_nothing() {
        let mut app = booted();
        assert!(app.handle(press(Button::Back)).dirty.is_empty());
        assert_eq!(app.depth(), 1);
    }

    #[test]
    fn unavailable_apps_show_dialog_and_back_closes_it() {
        let mut app = booted();
        for id in [AppId::Wifi, AppId::Nfc, AppId::Ir] {
            select(&mut app, id);
            assert_eq!(app.handle(press(Button::Ok)).dirty, Dirty::dialog());
            assert!(app.has_dialog());
            assert_eq!(app.screen(), Screen::Home);
            assert_eq!(app.handle(press(Button::Back)).dirty, Dirty::content());
            assert!(!app.has_dialog());
        }
    }

    fn file(name: &str, size: u32) -> FileEntry {
        let mut n = String::new();
        let _ = n.push_str(name);
        FileEntry { name: n, size }
    }

    #[test]
    fn opening_files_requests_listing() {
        let mut app = booted();
        app.set_availability(AppId::Files, Availability::Ready);
        select(&mut app, AppId::Files);
        let out = app.handle(press(Button::Ok));
        assert_eq!(app.screen(), Screen::Files);
        assert_eq!(out.command, Some(Command::ListFiles));
        assert_eq!(out.dirty, Dirty::FULL);
    }

    #[test]
    fn file_list_navigation_and_details() {
        let mut app = booted();
        app.set_availability(AppId::Files, Availability::Ready);
        select(&mut app, AppId::Files);
        app.handle(press(Button::Ok));
        let dirty = app.set_files([file("LOG.TXT", 1500), file("A.BIN", 10)]);
        assert_eq!(dirty, Dirty::content());
        assert_eq!(app.file_count(), 2);
        assert_eq!(app.handle(press(Button::Down)).dirty, Dirty::rows(0b11));
        app.handle(press(Button::Ok));
        assert!(app.has_dialog());
        app.handle(press(Button::Ok));
        assert!(!app.has_dialog());
        app.handle(press(Button::Back));
        assert_eq!(app.screen(), Screen::Home);
    }

    #[test]
    fn empty_file_list_is_safe() {
        let mut app = booted();
        app.set_availability(AppId::Files, Availability::Ready);
        select(&mut app, AppId::Files);
        app.handle(press(Button::Ok));
        app.set_files([]);
        assert_eq!(app.handle(press(Button::Down)).dirty, Dirty::NONE);
        assert_eq!(app.handle(press(Button::Ok)), UiOutput::default());
        assert!(!app.has_dialog());
    }

    #[test]
    fn file_list_is_capped() {
        let mut app = booted();
        let many = (0..MAX_FILES + 10).map(|i| file("F.TXT", i as u32));
        app.set_files(many);
        assert_eq!(app.file_count(), MAX_FILES);
    }

    #[test]
    fn size_text_units() {
        assert_eq!(size_text(0).as_str(), "0B");
        assert_eq!(size_text(1023).as_str(), "1023B");
        assert_eq!(size_text(1024).as_str(), "1K");
        assert_eq!(size_text(1500).as_str(), "2K");
        assert_eq!(size_text(5 * 1024 * 1024).as_str(), "5M");
    }

    #[test]
    fn format_requires_confirmation() {
        let mut app = booted();
        select(&mut app, AppId::Settings);
        app.handle(press(Button::Ok));
        for _ in 0..3 {
            app.handle(press(Button::Down));
        }
        app.handle(press(Button::Ok));
        assert!(app.has_dialog());
        assert_eq!(app.handle(press(Button::Ok)).command, None);
        app.handle(press(Button::Ok));
        app.handle(press(Button::Right));
        assert_eq!(
            app.handle(press(Button::Ok)).command,
            Some(Command::FormatStorage)
        );
    }

    #[test]
    fn reboot_requires_explicit_confirmation() {
        let mut app = booted();
        select(&mut app, AppId::Settings);
        app.handle(press(Button::Ok));
        app.handle(press(Button::Down));
        app.handle(press(Button::Down));
        app.handle(press(Button::Down));
        app.handle(press(Button::Down));
        app.handle(press(Button::Ok));
        assert!(app.has_dialog());

        let out = app.handle(press(Button::Ok));
        assert_eq!(out.command, None, "default focus must be Cancel");
        assert!(!app.has_dialog());

        app.handle(press(Button::Ok));
        assert_eq!(app.handle(press(Button::Right)).dirty, Dirty::dialog());
        let out = app.handle(press(Button::Ok));
        assert_eq!(out.command, Some(Command::Reboot));
    }

    #[test]
    fn reset_settings_requires_confirmation() {
        let mut app = booted();
        select(&mut app, AppId::Settings);
        app.handle(press(Button::Ok));
        app.handle(press(Button::Down));
        app.handle(press(Button::Down));
        app.handle(press(Button::Ok));
        assert!(app.has_dialog());
        assert_eq!(app.handle(press(Button::Back)).command, None);
        app.handle(press(Button::Ok));
        app.handle(press(Button::Right));
        assert_eq!(
            app.handle(press(Button::Ok)).command,
            Some(Command::ResetSettings)
        );
    }

    #[test]
    fn long_back_returns_home_from_anywhere() {
        let mut app = booted();
        select(&mut app, AppId::Settings);
        app.handle(press(Button::Ok));
        app.handle(press(Button::Ok));
        assert!(app.has_dialog());
        let out = app.handle(ButtonEvent {
            button: Button::Back,
            action: ButtonAction::LongPressed,
        });
        assert_eq!(out.dirty, Dirty::FULL);
        assert_eq!(app.screen(), Screen::Home);
        assert!(!app.has_dialog());
    }

    #[test]
    fn uptime_updates_status_only_when_text_changes() {
        let mut app = booted();
        assert_eq!(app.set_uptime(5), Dirty::status());
        assert!(app.set_uptime(5).is_empty());
        assert_eq!(app.clock.as_str(), "0:00:05");
        app.set_uptime(3725);
        assert_eq!(app.clock.as_str(), "1:02:05");
    }

    #[test]
    fn system_info_redraws_only_on_diagnostics() {
        let mut app = booted();
        let info = SystemInfo {
            heap_used: 1024,
            ..SystemInfo::default()
        };
        assert!(app.set_system_info(info.clone()).is_empty());
        select(&mut app, AppId::Diagnostics);
        app.handle(press(Button::Ok));
        let info2 = SystemInfo {
            heap_used: 2048,
            ..info
        };
        assert_eq!(app.set_system_info(info2), Dirty::content());
    }

    #[test]
    fn availability_change_redraws_one_row() {
        let mut app = booted();
        assert_eq!(
            app.set_availability(AppId::Nfc, Availability::Ready),
            Dirty::rows(1 << 2)
        );
        assert!(
            app.set_availability(AppId::Nfc, Availability::Ready)
                .is_empty()
        );
    }

    fn net(ssid: &str, rssi: i8, secure: bool) -> Network {
        let mut s = String::new();
        let _ = s.push_str(ssid);
        Network {
            ssid: s,
            rssi,
            secure,
        }
    }

    fn text<const N: usize>(t: &str) -> String<N> {
        let mut s = String::new();
        let _ = s.push_str(t);
        s
    }

    fn open_wifi(app: &mut UiApp) -> UiOutput {
        app.set_availability(AppId::Wifi, Availability::Ready);
        select(app, AppId::Wifi);
        app.handle(press(Button::Ok))
    }

    #[test]
    fn opening_wifi_requests_scan() {
        let mut app = booted();
        let out = open_wifi(&mut app);
        assert_eq!(app.screen(), Screen::Wifi);
        assert_eq!(out.command, Some(Command::WifiScan));
        assert_eq!(out.dirty, Dirty::FULL);
        assert_eq!(app.handle(press(Button::Back)).dirty, Dirty::FULL);
        assert_eq!(app.screen(), Screen::Home);
    }

    #[test]
    fn networks_sorted_and_capped() {
        let mut app = booted();
        app.set_networks([net("weak", -90, false), net("strong", -40, true)]);
        assert_eq!(app.network_count(), 2);
        assert_eq!(app.network(0).unwrap().ssid.as_str(), "strong");
        assert_eq!(app.network(1).unwrap().ssid.as_str(), "weak");

        let many = (0..MAX_NETWORKS as i8 + 8).map(|i| net("N", -100 + i, false));
        app.set_networks(many);
        assert_eq!(app.network_count(), MAX_NETWORKS);
        assert_eq!(app.network(0).unwrap().rssi, -100 + MAX_NETWORKS as i8 + 7);
        assert_eq!(app.network(MAX_NETWORKS - 1).unwrap().rssi, -92);
        let rssis: Vec<i8, MAX_NETWORKS> = (0..MAX_NETWORKS)
            .map(|i| app.network(i).unwrap().rssi)
            .collect();
        assert!(rssis.windows(2).all(|w| w[0] >= w[1]));
    }

    #[test]
    fn long_ssid_is_truncated_to_fit() {
        let mut app = booted();
        app.set_networks([net("AVeryLongNetworkNameOverflows", -50, true)]);
        let row = &app.networks[0];
        assert_eq!(row.tag.as_str(), "*-50");
        let width = 6 + row.label.chars().count() * CHAR_W + CHAR_W + row.tag.len() * CHAR_W;
        assert!(width <= ROW_W as usize - 3);
        assert!(row.label.ends_with('~'));
    }

    #[test]
    fn selecting_network_requests_connect() {
        let mut app = booted();
        open_wifi(&mut app);
        assert_eq!(
            app.set_networks([net("b", -70, false), net("a", -30, true)]),
            Dirty::content()
        );
        app.handle(press(Button::Down));
        assert_eq!(
            app.handle(press(Button::Ok)).command,
            Some(Command::WifiScan)
        );
        app.handle(press(Button::Down));
        assert_eq!(
            app.handle(press(Button::Ok)).command,
            Some(Command::WifiConnect(0))
        );
        app.handle(press(Button::Down));
        assert_eq!(
            app.handle(press(Button::Ok)).command,
            Some(Command::WifiConnect(1))
        );
        assert_eq!(app.network(1).unwrap().ssid.as_str(), "b");
    }

    #[test]
    fn wifi_status_redraws_only_on_wifi_screen() {
        let mut app = booted();
        assert!(app.set_wifi_status(WifiStatus::Scanning).is_empty());
        assert_eq!(app.wifi_status(), &WifiStatus::Scanning);
        assert!(app.set_networks([net("a", -30, true)]).is_empty());
        open_wifi(&mut app);
        assert!(app.set_wifi_status(WifiStatus::Scanning).is_empty());
        assert_eq!(app.set_wifi_status(WifiStatus::Idle), Dirty::rows(1));
        app.handle(press(Button::Down));
        app.handle(press(Button::Down));
        assert_eq!(
            app.set_wifi_status(WifiStatus::Connecting(text("a"))),
            Dirty::rows(1)
        );
    }

    #[test]
    fn connected_status_row_shows_details() {
        let mut app = booted();
        open_wifi(&mut app);
        assert_eq!(app.handle(press(Button::Ok)), UiOutput::default());
        app.set_wifi_status(WifiStatus::Connected {
            ssid: text("HomeNet"),
            ip: text("192.168.1.20"),
        });
        assert_eq!(app.handle(press(Button::Ok)).dirty, Dirty::dialog());
        assert_eq!(
            app.dialog.as_ref().unwrap().message.as_str(),
            "HomeNet\n192.168.1.20"
        );
        assert_eq!(
            app.set_wifi_status(WifiStatus::Failed(text("HomeNet"))),
            Dirty::content()
        );
    }
}
