use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

pub const WIDTH: u32 = 128;
pub const HEIGHT: u32 = 160;

pub const STATUS_H: u32 = 14;
pub const CONTENT_Y: i32 = STATUS_H as i32;
pub const CONTENT_H: u32 = HEIGHT - STATUS_H;

pub const ROW_H: u32 = 18;
pub const LIST_TOP: i32 = CONTENT_Y + 1;
pub const VISIBLE_ROWS: usize = ((CONTENT_H - 1) / ROW_H) as usize;
pub const SCROLLBAR_W: u32 = 4;
pub const ROW_W: u32 = WIDTH - SCROLLBAR_W;

pub const BG: Rgb565 = Rgb565::BLACK;
pub const FG: Rgb565 = Rgb565::WHITE;
pub const MUTED: Rgb565 = Rgb565::new(14, 28, 14);
pub const DISABLED: Rgb565 = Rgb565::new(9, 18, 9);
pub const ACCENT: Rgb565 = Rgb565::new(31, 40, 0);
pub const SELECT_BG: Rgb565 = ACCENT;
pub const SELECT_FG: Rgb565 = Rgb565::BLACK;
pub const STATUS_BG: Rgb565 = Rgb565::new(3, 6, 4);
pub const STATUS_FG: Rgb565 = Rgb565::WHITE;
pub const DIALOG_BG: Rgb565 = Rgb565::new(2, 5, 3);
pub const TRACK: Rgb565 = Rgb565::new(4, 8, 4);

pub const fn screen_rect() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT))
}

pub const fn status_rect() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH, STATUS_H))
}

pub const fn content_rect() -> Rectangle {
    Rectangle::new(Point::new(0, CONTENT_Y), Size::new(WIDTH, CONTENT_H))
}

pub const fn row_rect(slot: usize) -> Rectangle {
    Rectangle::new(
        Point::new(0, LIST_TOP + (slot as i32) * ROW_H as i32),
        Size::new(ROW_W, ROW_H),
    )
}
