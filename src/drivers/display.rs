use embedded_hal_bus::spi::ExclusiveDevice;
use esp_hal::Blocking;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config, Spi};
use esp_hal::time::Rate;
use mipidsi::interface::SpiInterface;
use mipidsi::models::ST7735s;
use mipidsi::options::{ColorInversion, ColorOrder, Orientation, Rotation};
use mipidsi::{Builder, Display};
use static_cell::StaticCell;

use crate::board::DisplayPins;

pub const WIDTH: u16 = 128;
pub const HEIGHT: u16 = 160;
pub const OFFSET_X: u16 = 2;
pub const OFFSET_Y: u16 = 1;
pub const COLOR_ORDER: ColorOrder = ColorOrder::Rgb;
pub const INVERT: ColorInversion = ColorInversion::Inverted;
pub const ROTATION: Rotation = Rotation::Deg0;
pub const SPI_MHZ: u32 = 26;

type SpiDev = ExclusiveDevice<Spi<'static, Blocking>, Output<'static>, Delay>;
pub type Tft = Display<SpiInterface<'static, SpiDev, Output<'static>>, ST7735s, Output<'static>>;

#[derive(Debug)]
pub enum DisplayError {
    Spi,
    Init,
}

static BUFFER: StaticCell<[u8; 512]> = StaticCell::new();
static BACKLIGHT: StaticCell<Output<'static>> = StaticCell::new();

pub fn init(pins: DisplayPins) -> Result<Tft, DisplayError> {
    let config = Config::default()
        .with_frequency(Rate::from_mhz(SPI_MHZ))
        .with_mode(Mode::_0);
    let spi = Spi::new(pins.spi, config)
        .map_err(|_| DisplayError::Spi)?
        .with_sck(pins.sck)
        .with_mosi(pins.mosi);

    let cs = Output::new(pins.cs, Level::High, OutputConfig::default());
    let dc = Output::new(pins.dc, Level::Low, OutputConfig::default());
    let rst = Output::new(pins.rst, Level::High, OutputConfig::default());
    BACKLIGHT.init(Output::new(
        pins.backlight,
        Level::High,
        OutputConfig::default(),
    ));

    let device = ExclusiveDevice::new(spi, cs, Delay::new()).map_err(|_| DisplayError::Spi)?;
    let buffer = BUFFER.init([0; 512]);
    let interface = SpiInterface::new(device, dc, buffer);

    Builder::new(ST7735s, interface)
        .reset_pin(rst)
        .display_size(WIDTH, HEIGHT)
        .display_offset(OFFSET_X, OFFSET_Y)
        .color_order(COLOR_ORDER)
        .invert_colors(INVERT)
        .orientation(Orientation::new().rotate(ROTATION))
        .init(&mut Delay::new())
        .map_err(|_| DisplayError::Init)
}
