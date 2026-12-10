use core::fmt::Write;

use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_7X13_BOLD};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_hal::Blocking;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config, Spi};
use esp_hal::time::Rate;
use heapless::String;
use mipidsi::interface::SpiInterface;
use mipidsi::models::ST7735s;
use mipidsi::options::{ColorInversion, ColorOrder, Orientation, Rotation};
use mipidsi::{Builder, Display};
use static_cell::StaticCell;

use crate::board::DisplayPins;

pub const WIDTH: u16 = 128;
pub const HEIGHT: u16 = 160;
pub const OFFSET_X: u16 = 0;
pub const OFFSET_Y: u16 = 0;
pub const COLOR_ORDER: ColorOrder = ColorOrder::Rgb;
pub const INVERT: ColorInversion = ColorInversion::Normal;
pub const ROTATION: Rotation = Rotation::Deg0;
pub const SPI_MHZ: u32 = 26;

type SpiDev = ExclusiveDevice<Spi<'static, Blocking>, Output<'static>, Delay>;
pub type Tft = Display<SpiInterface<'static, SpiDev, Output<'static>>, ST7735s, Output<'static>>;

#[derive(Debug)]
pub enum DisplayError {
    Spi,
    Init,
    Draw,
}

static BUFFER: StaticCell<[u8; 512]> = StaticCell::new();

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

const STATUS_TOP: i32 = 132;

pub fn draw_test_pattern(tft: &mut Tft) -> Result<(), DisplayError> {
    tft.clear(Rgb565::BLACK).map_err(|_| DisplayError::Draw)?;

    let size = tft.bounding_box().size;
    let w = size.width as i32;

    Rectangle::new(Point::zero(), size)
        .into_styled(PrimitiveStyle::with_stroke(Rgb565::WHITE, 1))
        .draw(tft)
        .map_err(|_| DisplayError::Draw)?;

    for (x, y, color) in [
        (0, 0, Rgb565::YELLOW),
        (w - 4, 0, Rgb565::CYAN),
        (0, size.height as i32 - 4, Rgb565::MAGENTA),
        (w - 4, size.height as i32 - 4, Rgb565::WHITE),
    ] {
        Rectangle::new(Point::new(x, y), Size::new(4, 4))
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(tft)
            .map_err(|_| DisplayError::Draw)?;
    }

    let title = MonoTextStyle::new(&FONT_7X13_BOLD, Rgb565::WHITE);
    Text::with_alignment("RUST FW", Point::new(w / 2, 18), title, Alignment::Center)
        .draw(tft)
        .map_err(|_| DisplayError::Draw)?;

    let bar_w = (w - 8) / 3;
    let label = MonoTextStyle::new(&FONT_7X13_BOLD, Rgb565::BLACK);
    for (i, (color, name)) in [
        (Rgb565::RED, "R"),
        (Rgb565::GREEN, "G"),
        (Rgb565::BLUE, "B"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 4 + i as i32 * bar_w;
        Rectangle::new(Point::new(x, 28), Size::new(bar_w as u32, 60))
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(tft)
            .map_err(|_| DisplayError::Draw)?;
        Text::with_alignment(
            name,
            Point::new(x + bar_w / 2, 62),
            label,
            Alignment::Center,
        )
        .draw(tft)
        .map_err(|_| DisplayError::Draw)?;
    }

    let small = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
    let mut line: String<24> = String::new();
    let _ = write!(line, "{}x{} off {},{}", WIDTH, HEIGHT, OFFSET_X, OFFSET_Y);
    Text::with_alignment(&line, Point::new(w / 2, 104), small, Alignment::Center)
        .draw(tft)
        .map_err(|_| DisplayError::Draw)?;
    Text::with_alignment(
        "press buttons",
        Point::new(w / 2, 118),
        small,
        Alignment::Center,
    )
    .draw(tft)
    .map_err(|_| DisplayError::Draw)?;

    draw_status(tft, "waiting...")
}

pub fn draw_status(tft: &mut Tft, text: &str) -> Result<(), DisplayError> {
    let w = tft.bounding_box().size.width as i32;
    let area = Rectangle::new(Point::new(2, STATUS_TOP), Size::new((w - 4) as u32, 20));
    area.into_styled(
        PrimitiveStyleBuilder::new()
            .fill_color(Rgb565::new(0, 8, 8))
            .build(),
    )
    .draw(tft)
    .map_err(|_| DisplayError::Draw)?;

    let style = MonoTextStyle::new(&FONT_7X13_BOLD, Rgb565::YELLOW);
    Text::with_alignment(
        text,
        Point::new(w / 2, STATUS_TOP + 14),
        style,
        Alignment::Center,
    )
    .draw(tft)
    .map_err(|_| DisplayError::Draw)?;
    Ok(())
}
