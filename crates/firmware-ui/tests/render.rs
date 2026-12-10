use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use embedded_graphics::pixelcolor::{Rgb565, Rgb888};
use embedded_graphics::prelude::*;
use firmware_core::input::{Button, ButtonAction, ButtonEvent};
use firmware_ui::app::BOOT_MS;
use firmware_ui::theme::{HEIGHT, WIDTH};
use firmware_ui::{
    AppId, Availability, Command, Dirty, FileEntry, Network, Screen, SystemInfo, UiApp, WifiStatus,
};

const SENTINEL: Rgb565 = Rgb565::new(1, 62, 29);

#[derive(Clone, PartialEq)]
struct Frame {
    px: Vec<Rgb565>,
    out_of_bounds: usize,
}

impl Frame {
    fn filled(color: Rgb565) -> Self {
        Self {
            px: vec![color; (WIDTH * HEIGHT) as usize],
            out_of_bounds: 0,
        }
    }

    fn get(&self, x: u32, y: u32) -> Rgb565 {
        self.px[(y * WIDTH + x) as usize]
    }

    fn save(&self, name: &str) {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ui");
        std::fs::create_dir_all(&dir).unwrap();
        let scale = 3;
        let file = File::create(dir.join(format!("{name}.png"))).unwrap();
        let mut enc = png::Encoder::new(BufWriter::new(file), WIDTH * scale, HEIGHT * scale);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut data = Vec::with_capacity((WIDTH * HEIGHT * scale * scale * 3) as usize);
        for y in 0..HEIGHT * scale {
            for x in 0..WIDTH * scale {
                let c = Rgb888::from(self.get(x / scale, y / scale));
                data.extend_from_slice(&[c.r(), c.g(), c.b()]);
            }
        }
        enc.write_header().unwrap().write_image_data(&data).unwrap();
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x < 0 || p.y < 0 || p.x >= WIDTH as i32 || p.y >= HEIGHT as i32 {
                self.out_of_bounds += 1;
                continue;
            }
            self.px[(p.y as u32 * WIDTH + p.x as u32) as usize] = c;
        }
        Ok(())
    }
}

fn press(button: Button) -> ButtonEvent {
    ButtonEvent {
        button,
        action: ButtonAction::Pressed,
    }
}

fn full(app: &UiApp) -> Frame {
    let mut f = Frame::filled(SENTINEL);
    app.render(&mut f, Dirty::FULL).unwrap();
    f
}

fn info(heap_used: u32) -> SystemInfo {
    let mut reset = heapless::String::new();
    reset.push_str("ChipPowerOn").unwrap();
    SystemInfo {
        heap_used,
        heap_total: 64 * 1024,
        psram_kb: 8192,
        cpu_mhz: 240,
        boot_count: 7,
        reset,
    }
}

fn booted() -> UiApp {
    let mut app = UiApp::new("0.1.0");
    app.tick(BOOT_MS);
    app.set_uptime(83);
    app.set_system_info(info(21 * 1024));
    app
}

fn select(app: &mut UiApp, id: AppId) {
    while app.selected_app() != id {
        app.handle(press(Button::Down));
    }
}

fn files() -> Vec<FileEntry> {
    [
        ("LOG.TXT", 2048),
        ("BOOT.LOG", 300),
        ("DATA.BIN", 5 * 1024 * 1024),
    ]
    .iter()
    .map(|(n, size)| {
        let mut name = heapless::String::new();
        let _ = name.push_str(n);
        FileEntry { name, size: *size }
    })
    .collect()
}

fn text<const N: usize>(t: &str) -> heapless::String<N> {
    let mut s = heapless::String::new();
    s.push_str(t).unwrap();
    s
}

fn networks() -> Vec<Network> {
    [
        ("Cafe_Guest", -71, false),
        ("HomeNet", -42, true),
        ("A_Really_Long_Office_Network", -58, true),
        ("IoT", -88, true),
        ("Neighbor5G", -80, true),
        ("FreeWiFi", -95, false),
        ("Lab", -63, true),
    ]
    .iter()
    .map(|(ssid, rssi, secure)| Network {
        ssid: text(ssid),
        rssi: *rssi,
        secure: *secure,
    })
    .collect()
}

fn open_wifi(app: &mut UiApp) {
    app.set_availability(AppId::Wifi, Availability::Ready);
    select(app, AppId::Wifi);
    let out = app.handle(press(Button::Ok));
    assert_eq!(out.command, Some(Command::WifiScan));
    assert_eq!(app.screen(), Screen::Wifi);
}

fn assert_covered(frame: &Frame, what: &str) {
    let missing = frame.px.iter().filter(|c| **c == SENTINEL).count();
    assert_eq!(missing, 0, "{what}: {missing} pixels never drawn");
    assert_eq!(frame.out_of_bounds, 0, "{what}: drew outside the screen");
}

#[test]
fn every_screen_fully_covers_the_display() {
    let mut app = UiApp::new("0.1.0");
    assert_covered(&full(&app), "boot");

    let mut app2 = booted();
    assert_covered(&full(&app2), "home");

    select(&mut app2, AppId::Diagnostics);
    app2.handle(press(Button::Ok));
    assert_covered(&full(&app2), "diagnostics");

    app2.handle(press(Button::Back));
    select(&mut app2, AppId::Settings);
    app2.handle(press(Button::Ok));
    assert_covered(&full(&app2), "settings");

    app.tick(BOOT_MS);
    select(&mut app, AppId::Settings);
    assert_covered(&full(&app), "home scrolled");

    app2.handle(press(Button::Back));
    app2.set_availability(AppId::Files, Availability::Ready);
    select(&mut app2, AppId::Files);
    app2.handle(press(Button::Ok));
    assert_covered(&full(&app2), "files empty");
    app2.set_files(files());
    assert_covered(&full(&app2), "files");

    app2.handle(press(Button::Back));
    open_wifi(&mut app2);
    assert_covered(&full(&app2), "wifi empty");
    app2.set_wifi_status(WifiStatus::Scanning);
    app2.set_networks(networks());
    assert_covered(&full(&app2), "wifi list");
    for _ in 0..8 {
        app2.handle(press(Button::Down));
    }
    assert_covered(&full(&app2), "wifi scrolled");
    app2.set_wifi_status(WifiStatus::Connected {
        ssid: text("A_Really_Long_Office_Network"),
        ip: text("192.168.100.200"),
    });
    for _ in 0..8 {
        app2.handle(press(Button::Up));
    }
    app2.handle(press(Button::Ok));
    assert!(app2.has_dialog());
    assert_covered(&full(&app2), "wifi connected dialog");
}

#[test]
fn wifi_partial_redraw_matches_full_redraw() {
    let buttons = [
        Button::Up,
        Button::Down,
        Button::Down,
        Button::Ok,
        Button::Back,
    ];
    let statuses = [
        WifiStatus::Idle,
        WifiStatus::Scanning,
        WifiStatus::Connecting(text("HomeNet")),
        WifiStatus::Connected {
            ssid: text("HomeNet"),
            ip: text("10.0.0.7"),
        },
        WifiStatus::Failed(text("A_Really_Long_Office_Network")),
    ];
    let all = networks();
    let mut app = booted();
    let mut screen = full(&app);
    let mut rng = Lcg(0xF1F1);
    for step in 0..600u32 {
        let mut dirty = Dirty::NONE;
        if app.screen() == Screen::Home {
            app.set_availability(AppId::Wifi, Availability::Ready);
            select(&mut app, AppId::Wifi);
            dirty.merge(Dirty::FULL);
            dirty.merge(app.handle(press(Button::Ok)).dirty);
        }
        match rng.next() % 8 {
            0 => {
                let s = statuses[(rng.next() % statuses.len() as u64) as usize].clone();
                dirty.merge(app.set_wifi_status(s));
            }
            1 => {
                let n = (rng.next() % (all.len() as u64 + 1)) as usize;
                dirty.merge(app.set_networks(all.iter().take(n).cloned()));
            }
            2 => dirty.merge(app.set_uptime(step)),
            _ => {
                let b = buttons[(rng.next() % buttons.len() as u64) as usize];
                dirty.merge(app.handle(press(b)).dirty);
            }
        }
        app.render(&mut screen, dirty).unwrap();
        assert!(
            screen == full(&app),
            "step {step}: wifi partial redraw diverged on {:?} (dialog: {})",
            app.screen(),
            app.has_dialog()
        );
    }
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

#[test]
fn partial_redraw_matches_full_redraw() {
    let buttons = [
        Button::Up,
        Button::Down,
        Button::Down,
        Button::Ok,
        Button::Back,
        Button::Left,
        Button::Right,
    ];
    let mut app = UiApp::new("0.1.0");
    let mut screen = Frame::filled(SENTINEL);
    app.render(&mut screen, Dirty::FULL).unwrap();

    let d = app.tick(BOOT_MS);
    app.render(&mut screen, d).unwrap();

    let mut rng = Lcg(0x5EED);
    for step in 0..600u32 {
        let mut dirty = Dirty::NONE;
        match rng.next() % 10 {
            0 => dirty.merge(app.set_uptime(step)),
            1 => dirty.merge(app.set_system_info(info(step * 37 % 60_000))),
            2 => {
                let ev = ButtonEvent {
                    button: Button::Back,
                    action: ButtonAction::LongPressed,
                };
                dirty.merge(app.handle(ev).dirty);
            }
            _ => {
                let b = buttons[(rng.next() % buttons.len() as u64) as usize];
                dirty.merge(app.handle(press(b)).dirty);
            }
        }
        app.render(&mut screen, dirty).unwrap();
        let expected = full(&app);
        assert!(
            screen == expected,
            "step {step}: partial redraw diverged on {:?} (dialog: {})",
            app.screen(),
            app.has_dialog()
        );
    }
}

#[test]
fn snapshots() {
    let app = UiApp::new("0.1.0");
    full(&app).save("01_boot");

    let mut app = booted();
    full(&app).save("02_home");

    app.handle(press(Button::Down));
    full(&app).save("03_home_focus_ble");

    select(&mut app, AppId::Settings);
    full(&app).save("04_home_scrolled");

    select(&mut app, AppId::Wifi);
    app.handle(press(Button::Ok));
    full(&app).save("05_dialog_wifi");
    app.handle(press(Button::Back));

    select(&mut app, AppId::Diagnostics);
    app.handle(press(Button::Ok));
    assert_eq!(app.screen(), Screen::Diagnostics);
    full(&app).save("06_diagnostics");
    app.handle(press(Button::Back));

    select(&mut app, AppId::Settings);
    app.handle(press(Button::Ok));
    app.handle(press(Button::Down));
    app.handle(press(Button::Ok));
    assert_eq!(app.screen(), Screen::DisplayTest);
    full(&app).save("09_display_test");
    assert_covered(&full(&app), "display test");
    app.handle(press(Button::Back));
    full(&app).save("07_settings");
    app.handle(press(Button::Down));
    app.handle(press(Button::Ok));
    full(&app).save("10_dialog_reset");
    app.handle(press(Button::Back));
    app.handle(press(Button::Down));
    app.handle(press(Button::Down));
    app.handle(press(Button::Ok));
    app.handle(press(Button::Right));
    full(&app).save("08_dialog_reboot");
    app.handle(press(Button::Back));
    app.handle(press(Button::Back));

    app.set_availability(AppId::Files, Availability::Ready);
    select(&mut app, AppId::Files);
    app.handle(press(Button::Ok));
    full(&app).save("11_files_empty");
    app.set_files(files());
    full(&app).save("12_files");
    app.handle(press(Button::Ok));
    full(&app).save("13_file_info");
    app.handle(press(Button::Ok));
    app.handle(press(Button::Back));

    open_wifi(&mut app);
    app.set_wifi_status(WifiStatus::Scanning);
    full(&app).save("14_wifi_scanning");
    app.set_wifi_status(WifiStatus::Idle);
    app.set_networks(networks());
    app.handle(press(Button::Down));
    app.handle(press(Button::Down));
    app.handle(press(Button::Down));
    full(&app).save("15_wifi_list");
    app.set_wifi_status(WifiStatus::Connected {
        ssid: text("HomeNet"),
        ip: text("192.168.1.20"),
    });
    app.handle(press(Button::Up));
    app.handle(press(Button::Up));
    app.handle(press(Button::Up));
    full(&app).save("16_wifi_connected");
    app.handle(press(Button::Ok));
    full(&app).save("17_wifi_info");
}
