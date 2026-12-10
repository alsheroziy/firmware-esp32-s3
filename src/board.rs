use esp_hal::peripherals::{
    FLASH, GPIO4, GPIO5, GPIO8, GPIO9, GPIO10, GPIO11, GPIO12, GPIO13, GPIO15, GPIO16, GPIO17,
    GPIO18, GPIO44, I2C0, PSRAM, Peripherals, SPI2, TIMG0, TIMG1, UART1, WIFI,
};

pub struct DisplayPins {
    pub spi: SPI2<'static>,
    pub sck: GPIO18<'static>,
    pub mosi: GPIO17<'static>,
    pub cs: GPIO15<'static>,
    pub dc: GPIO16<'static>,
    pub rst: GPIO4<'static>,
    pub backlight: GPIO5<'static>,
}

pub struct ButtonPins {
    pub up: GPIO10<'static>,
    pub down: GPIO11<'static>,
    pub ok: GPIO12<'static>,
    pub back: GPIO13<'static>,
}

pub struct ConsolePins {
    pub uart: UART1<'static>,
    pub rx: GPIO44<'static>,
}

pub struct I2cPins {
    pub i2c: I2C0<'static>,
    pub sda: GPIO8<'static>,
    pub scl: GPIO9<'static>,
}

pub struct Board {
    pub display: DisplayPins,
    pub buttons: ButtonPins,
    pub console: ConsolePins,
    pub i2c: I2cPins,
    pub flash: FLASH<'static>,
    pub psram: PSRAM<'static>,
    pub timg0: TIMG0<'static>,
    pub timg1: TIMG1<'static>,
    pub wifi: WIFI<'static>,
}

impl Board {
    pub fn new(p: Peripherals) -> Self {
        Self {
            display: DisplayPins {
                spi: p.SPI2,
                sck: p.GPIO18,
                mosi: p.GPIO17,
                cs: p.GPIO15,
                dc: p.GPIO16,
                rst: p.GPIO4,
                backlight: p.GPIO5,
            },
            buttons: ButtonPins {
                up: p.GPIO10,
                down: p.GPIO11,
                ok: p.GPIO12,
                back: p.GPIO13,
            },
            console: ConsolePins {
                uart: p.UART1,
                rx: p.GPIO44,
            },
            i2c: I2cPins {
                i2c: p.I2C0,
                sda: p.GPIO8,
                scl: p.GPIO9,
            },
            flash: p.FLASH,
            psram: p.PSRAM,
            timg0: p.TIMG0,
            timg1: p.TIMG1,
            wifi: p.WIFI,
        }
    }
}
