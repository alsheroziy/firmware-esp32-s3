use esp_hal::peripherals::{
    FLASH, GPIO6, GPIO7, GPIO8, GPIO9, GPIO10, GPIO11, GPIO12, GPIO15, GPIO16, GPIO17, GPIO18,
    GPIO44, PSRAM, Peripherals, SPI2, TIMG0, TIMG1, UART1,
};

pub struct DisplayPins {
    pub spi: SPI2<'static>,
    pub sck: GPIO12<'static>,
    pub mosi: GPIO11<'static>,
    pub cs: GPIO10<'static>,
    pub dc: GPIO9<'static>,
    pub rst: GPIO8<'static>,
}

pub struct ButtonPins {
    pub up: GPIO15<'static>,
    pub right: GPIO16<'static>,
    pub left: GPIO17<'static>,
    pub ok: GPIO18<'static>,
    pub down: GPIO6<'static>,
    pub back: GPIO7<'static>,
}

pub struct ConsolePins {
    pub uart: UART1<'static>,
    pub rx: GPIO44<'static>,
}

pub struct Board {
    pub display: DisplayPins,
    pub buttons: ButtonPins,
    pub console: ConsolePins,
    pub flash: FLASH<'static>,
    pub psram: PSRAM<'static>,
    pub timg0: TIMG0<'static>,
    pub timg1: TIMG1<'static>,
}

impl Board {
    pub fn new(p: Peripherals) -> Self {
        Self {
            display: DisplayPins {
                spi: p.SPI2,
                sck: p.GPIO12,
                mosi: p.GPIO11,
                cs: p.GPIO10,
                dc: p.GPIO9,
                rst: p.GPIO8,
            },
            buttons: ButtonPins {
                up: p.GPIO15,
                right: p.GPIO16,
                left: p.GPIO17,
                ok: p.GPIO18,
                down: p.GPIO6,
                back: p.GPIO7,
            },
            console: ConsolePins {
                uart: p.UART1,
                rx: p.GPIO44,
            },
            flash: p.FLASH,
            psram: p.PSRAM,
            timg0: p.TIMG0,
            timg1: p.TIMG1,
        }
    }
}
