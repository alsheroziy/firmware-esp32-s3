# Test natijalari

## Sprint 0 — Toolchain

### Muhit (2026-12-10)
| Vosita | Versiya |
|---|---|
| macOS | arm64 |
| rustc (stable) | 1.100.1 |
| Rust (esp toolchain) | 1.100.0 |
| espflash | 4.7.0 |
| esp-generate | 2.0.0 |

### Build
| Test | Natija |
|---|---|
| `cargo build --release` | ✅ muvaffaqiyatli |
| `cargo clippy --release` | ✅ ogohlantirishsiz |
| Image hajmi (`espflash save-image`) | 99 232 bayt (4 MB app partitionning 2.4%) |

Ma’lum ogohlantirish: linker `LOAD segment with RWX permissions` deydi — template’dan keladi, ishga ta’sir qilmaydi.

### Qurilmada boot testi
| Test | Natija |
|---|---|
| `espflash board-info` (chip, flash, PSRAM) | ⏳ plata ulanmagan |
| `cargo run --release` — flash | ⏳ |
| Serial: `Embassy initialized!`, keyin har soniyada `Hello world!` | ⏳ |
| Reset sababi logda ko‘rinadi | ⏳ |

### Blockerlar
- Plata USB orqali ulanib, model tasdiqlanishi kerak.
- Flash hajmi hozir standart 4 MB partition bilan; 16 MB tasdiqlangach sozlanadi.
