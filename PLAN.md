# Rust Firmware — Development Master Plan

## 1. Loyiha maqsadi
ESP32-S3 N16R8 uchun Rust tilida mustaqil, modulli, Flipper Zero uslubidagi embedded multitool firmware yaratish. Bruce kodiga bog‘lanmaslik. Qurilma faqat o‘z qurilmalarimiz va ruxsatli laboratoriya sinovlari uchun ishlatiladi.

## 2. Hardware
| Qism | Holati | Vazifasi |
|---|---|---|
| ESP32-S3 N16R8 | Mavjud, modelni tekshirish | 240 MHz gacha, 16 MB flash, 8 MB PSRAM |
| TFT 1.8 128×160 | Mavjud | ST7735 bo‘lishi mumkin, tekshirish |
| PN532 | Mavjud | NFC |
| MicroSD modul | Mavjud | Fayllar |
| Tugmalar | Mavjud | Navigatsiya |
| IR obstacle sensor | Mavjud | To‘siq aniqlash |
| CC1101 | Keyingi bosqich | Ruxsatli radio telemetriya |
| IR LED va receiver | Keyingi bosqich | Shaxsiy qurilmalar pulti |
| Li-Po 3.7 V | Rejalashtirilgan | Portativ quvvat |

## 3. Texnologiyalar
- Rust, `#![no_std]`, ESP-HAL, Embassy async executor va timer integratsiyasi.
- `esp-radio` — Wi-Fi/BLE; tanlangan versiyaga mos scheduler/runtime (zarur bo‘lsa esp-rtos).
- `embedded-hal`, `embedded-hal-async`, `embedded-hal-bus` — drayver interfeyslari va SPI sharing.
- `embedded-graphics`, `mipidsi` — ekran; ST7735 mosligini tekshirish.
- `embedded-sdmmc`, `heapless`, `serde` (no_std konfiguratsiyasi), `esp-storage`.
- `espflash`, `espup`, `esp-generate`, Cargo, rustfmt, Clippy.
- FreeRTOS birinchi variantda majburiy emas. ESP-IDF muqobil stack sifatida qoladi.
- Versiyalarni taxminan yozmaslik: rasmiy template va moslik jadvali asosida pin qilish, Cargo.lock saqlash.

## 4. Arxitektura
```text
Apps -> Services -> Driver interfaces -> HAL -> Hardware
  |         |              |
  +-- UI    +-- Events     +-- Shared bus manager
            +-- Storage
            +-- Resource manager
```
UI hardware registrlariga bevosita murojaat qilmasin. Har bir peripheral bitta egaga ega bo‘lsin. Tasklar bounded channel orqali aloqa qilsin. Uzoq operatsiyalar cancel qilinishi mumkin bo‘lsin. Wi-Fi va BLE coexistence sinovdan o‘tkazilsin.

## 5. Repository structure
```text
rust-firmware/
├── .cargo/config.toml
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── src/
│   ├── main.rs
│   ├── board/
│   │   ├── mod.rs
│   │   ├── pins.rs
│   │   └── peripherals.rs
│   ├── runtime/
│   │   ├── mod.rs
│   │   ├── tasks.rs
│   │   └── resources.rs
│   ├── drivers/
│   │   ├── mod.rs
│   │   ├── display.rs
│   │   ├── buttons.rs
│   │   ├── pn532.rs
│   │   ├── sdcard.rs
│   │   └── infrared.rs
│   ├── services/
│   │   ├── mod.rs
│   │   ├── wifi.rs
│   │   ├── ble.rs
│   │   ├── nfc.rs
│   │   ├── storage.rs
│   │   └── power.rs
│   └── apps/
│       ├── mod.rs
│       ├── home.rs
│       ├── diagnostics.rs
│       └── settings.rs
├── crates/
│   ├── firmware-core/ # events, state, errors; host-testable
│   └── firmware-ui/   # navigation, widgets, theme
├── assets/
├── tests/
├── docs/
│   ├── hardware.md
│   ├── architecture.md
│   └── testing.md
└── README.md
```
Faqat joriy sprintga kerakli fayllarni yaratish; bo‘sh modullarni oldindan ko‘paytirmaslik.

## 6. Pin mapping (taklif, hali tasdiqlanmagan)
| Modul | Signal | GPIO |
|---|---|---|
| TFT | SCK / MOSI / RST / DC / CS | 12 / 11 / 8 / 9 / 10 |
| MicroSD | SCK / MOSI / MISO / CS | 12 / 11 / 13 / 14 |
| PN532 I2C | SDA / SCL | 4 / 5 |
| Tugmalar | UP / RIGHT / LEFT / OK / DOWN / BACK | 15 / 16 / 17 / 18 / 6 / 7 |
| Obstacle sensor | OUT | 21 |

Barcha GND umumiy. GPIO signal darajasi 3.3 V. Modul VCC va TFT backlight talablarini datasheet orqali tekshirish. SPI qurilmalar alohida CS va mos SPI konfiguratsiyasidan foydalanadi. USB GPIO19/20 va boot/flash/PSRAM uchun band pinlarni saqlash. Pin mappingni haqiqiy plata bilan solishtirmasdan quvvat bermaslik. Batareyani 3V3 pinga bevosita ulamaslik; himoya, regulator va zaryadlash/power-path sxemasini alohida loyihalash.

## 7. Roadmap

### Sprint 0 — Toolchain (1–2 kun)
- [ ] Rust va Xtensa toolchain o‘rnatish.
- [ ] Rasmiy esp-generate template yaratish.
- [ ] USB orqali minimal firmware flash qilish.
- [ ] Serial log va reset diagnostikasi.
- Acceptance: cargo build muvaffaqiyatli, qurilma boot log chiqaradi.

### Sprint 1 — Board bring-up (2–4 kun)
- [ ] Pin mapping tasdiqlash, breadboard orqali sinash.
- [ ] TFT ranglar testi, orientation va offset sozlash.
- [ ] Tugmalar, debounce va long press.
- [ ] Watchdog va xatolik diagnostikasi.
- Acceptance: ekran barqaror ishlaydi, har bir tugma to‘g‘ri aniqlanadi.

### Sprint 2 — UI engine (3–5 kun)
- [ ] Boot screen, home menu, status bar, list, dialog.
- [ ] Event-driven navigation, back stack, focus.
- [ ] 128×160 ekran uchun bitmap font va ikonlar.
- [ ] Dirty rectangle rendering, flicker kamaytirish.
- Acceptance: menyu tugmalar bilan boshqariladi, bloklanmaydi.

### Sprint 3 — Storage (2–4 kun)
- [ ] SPI bus sharing, MicroSD mount va FAT fayllar.
- [ ] File browser, log eksport, settings persistence.
- [ ] SD yo‘qligi va yozish xatosini boshqarish.
- Acceptance: fayl yaratish/o‘qish va rebootdan keyin sozlamalarni tiklash.

### Sprint 4 — Wi-Fi va BLE (4–7 kun)
- [ ] Wi-Fi scan: SSID, RSSI, channel, security turi.
- [ ] O‘z access pointiga ulanish, connectivity diagnostikasi.
- [ ] BLE advertisement scan va shaxsiy test GATT service.
- [ ] Scan cancel, timeout, radio resource management.
- Acceptance: skanerlash paytida UI javob beradi; ruxsatsiz ulanish, trafik buzish yoki credential yig‘ish yo‘q.

### Sprint 5 — NFC (3–5 kun)
- [ ] PN532 transport va firmware version diagnostikasi.
- [ ] Shaxsiy test taglarini aniqlash, UID va chip turi.
- [ ] NDEF text/URL o‘qish va yozish (mos taglarda).
- [ ] Yozishdan oldin tasdiqlash, read-back verification.
- Acceptance: test tagiga yozilgan sun’iy ma’lumot qayta o‘qiladi. Bank kartasi ma’lumotlarini nusxalash va kirish credentiallarini klonlash scopega kirmaydi.

### Sprint 6 — Qo‘shimcha modullar (5–10 kun)
- [ ] USB CDC diagnostika; foydalanuvchi tasdiqlaydigan shaxsiy HID makroslar.
- [ ] IR obstacle sensor; mos IR receiver/LED bo‘lsa shaxsiy pult funksiyasi.
- [ ] CC1101 mavjud bo‘lganda ruxsatli laboratoriya telemetriyasi, mahalliy radio qoidalariga rioya.
- Acceptance: har bir modul mustaqil yoqiladi/o‘chiriladi, xatolik boshqa modullarni buzmaydi.

### Sprint 7 — Power, QA va release (4–7 kun)
- [ ] Batareya regulator va zaryadlash sxemasini tekshirish.
- [ ] Backlight dimming, idle sleep, wake-up.
- [ ] RAM/flash profiling, stack va watchdog sinovlari.
- [ ] Host unit tests, hardware integration tests, uzoq ishlash testi.
- [ ] Release binary, checksum, changelog, recovery yo‘riqnomasi.
- Acceptance: 60 daqiqalik sinovda kutilmagan reset yo‘q; barcha MVP funksiyalari ishlaydi.

Taxminiy muddat: 24–44 ish kuni; drayver mosligi va hardware holatiga bog‘liq.

## 8. UI va MVP
Home: Wi-Fi, BLE, NFC, Files, Diagnostics, Settings. USB, IR va Radio keyingi versiyada. Mavjud bo‘lmagan modul Disabled/Not connected deb ko‘rsatiladi. 128×160 RGB565 to‘liq framebuffer 40 960 bayt; partial rendering yoki mos PSRAM buffer ishlatish mumkin. DMA buffer talablarini HAL bo‘yicha tekshirish.

## 9. MacBook development setup
```bash
# Rust o‘rnatilgan bo‘lmasa, rustup rasmiy yo‘riqnomasidan foydalaning
cargo install espup --locked
espup install
source "$HOME/export-esp.sh"
cargo install espflash --locked
cargo install esp-generate --locked
esp-generate --chip esp32s3 rust-firmware
cd rust-firmware
cargo build --release
```
Template yaratgan runner va target konfiguratsiyasini tekshirgach `cargo run --release` orqali flash qilish. Buyruqlar toolchain versiyasiga qarab farqlanishi mumkin.

## 10. Engineering qoidalari
- Production kodida nazoratsiz unwrap/expect ishlatmaslik; init xatolarini aniq loglash.
- Unsafe kod faqat zarur joyda, safety invariant bilan hujjatlashtiriladi.
- Blocking delay o‘rniga async timer; bounded queue va timeout.
- Maxfiy ma’lumotlarni logga yozmaslik; destructive write uchun tasdiqlash.
- Host-testable core uchun alohida native target test; firmware uchun target build.
- Har sprintda README, wiring, test natijalari va Git commit.
- Rasmiy manbalar: https://docs.esp-rs.org/book/ ; https://github.com/esp-rs/esp-hal ; https://github.com/embassy-rs/embassy ; https://github.com/esp-rs/esp-generate

## 11. Claude Code uchun boshlang‘ich topshiriq
Sen senior Rust embedded engineer sifatida ishlaysan. Ushbu rejani loyiha talablari deb qabul qil. Avval Sprint 0 ni bajar: mavjud repository va toolchainni tekshir, rasmiy ESP32-S3 template asosida minimal firmware yarat, mos dependency versiyalarini aniqlab Cargo.lock bilan saqla. Build va serial boot testini hujjatlashtir. Hardware ulanganini taxmin qilma. Flash qilishdan oldin port va plata modelini tasdiqla. Bir sprint tugamaguncha keyingisiga o‘tma. Har bir o‘zgarish uchun sabab, test natijasi va qolgan blockerlarni yoz. Hozircha Wi-Fi, NFC va boshqa modullar kodini yozma. Birinchi natija — ishlaydigan minimal Rust firmware.
