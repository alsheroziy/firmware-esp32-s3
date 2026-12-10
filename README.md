# ESP32-S3 Rust Firmware

ESP32-S3 N16R8 (ESP32-S3-WROOM-1, 16 MB flash, 8 MB octal PSRAM) uchun Rust tilidagi modulli multitool firmware.
To‘liq reja: [PLAN.md](PLAN.md).

## Holat
Sprint 0 — Toolchain. Minimal Embassy firmware build bo‘ladi; qurilmada boot testi hali o‘tkazilmagan.
Batafsil: [docs/testing.md](docs/testing.md).

## Stack
- `esp-hal` 1.2 (`unstable`), `esp-rtos` 0.4 (Embassy integratsiyasi), `embassy-executor` 0.10, `embassy-time` 0.5
- `esp-println` + `log` — serial log, `esp-backtrace` — panic backtrace, `esp-alloc` — heap
- Toolchain: `esp` (Xtensa), target `xtensa-esp32s3-none-elf`
- Aniq versiyalar `Cargo.lock` da qotirilgan.

Template `esp-generate` 2.0.0 bilan yaratilgan:
```
esp-generate --headless -o esp32s3 -o esp32s3-wroom-1-octal-psram -o unstable-hal \
  -o embassy -o log -o esp-backtrace -o alloc rust-firmware
```

## Sozlash (macOS)
```bash
cargo install espup espflash esp-generate --locked
espup install
```
Har yangi terminalda:
```bash
source "$HOME/export-esp.sh"
```

## Build va flash
```bash
cargo build --release
espflash board-info          # plata va portni tasdiqlash
cargo run --release          # flash + serial monitor
```
Log darajasi `.cargo/esp-config.toml` dagi `ESP_LOG` orqali sozlanadi.

## Band pinlar
GPIO27–32 (SPI flash), GPIO33–37 (octal PSRAM) ishlatilmaydi. GPIO0, 3, 45, 46 — strapping pinlar.
GPIO19/20 — USB.
