use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

pub const WIDTH: u32 = 128;
pub const HEIGHT: u32 = 160;

pub const STATUS_H: u32 = 16;
pub const FOOTER_H: u32 = 14;
pub const CONTENT_Y: i32 = STATUS_H as i32;
pub const CONTENT_H: u32 = HEIGHT - STATUS_H - FOOTER_H;
pub const CONTENT_BOTTOM: i32 = CONTENT_Y + CONTENT_H as i32;
pub const FOOTER_Y: i32 = CONTENT_BOTTOM;

pub const LIST_TOP: i32 = CONTENT_Y + 1;
pub const CARD_X: i32 = 3;
pub const CARD_W: u32 = WIDTH - 7;
pub const CARD_H: u32 = 20;
pub const SCROLLBAR_W: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListLayout {
    pub row_h: u32,
    pub visible: usize,
}

impl ListLayout {
    pub const fn with_row(row_h: u32) -> Self {
        Self {
            row_h,
            visible: ((CONTENT_H - 1) / row_h) as usize,
        }
    }

    pub const fn row_rect(self, slot: usize) -> Rectangle {
        Rectangle::new(
            Point::new(0, LIST_TOP + (slot as i32) * self.row_h as i32),
            Size::new(ROW_W, self.row_h),
        )
    }
}

pub const CARDS: ListLayout = ListLayout::with_row(CARD_H + 3);
pub const ROW_W: u32 = WIDTH - SCROLLBAR_W;

pub const BG: Rgb565 = Rgb565::new(1, 2, 1);
pub const FG: Rgb565 = Rgb565::new(29, 58, 29);
pub const MUTED: Rgb565 = Rgb565::new(17, 34, 17);
pub const DISABLED: Rgb565 = Rgb565::new(10, 20, 10);
pub const ACCENT: Rgb565 = Rgb565::new(27, 63, 11);
pub const CARD: Rgb565 = Rgb565::new(3, 7, 3);
pub const SELECT_BG: Rgb565 = ACCENT;
pub const SELECT_FG: Rgb565 = Rgb565::new(1, 2, 1);
pub const STATUS_BG: Rgb565 = BG;
pub const STATUS_FG: Rgb565 = MUTED;
pub const DIALOG_BG: Rgb565 = CARD;
pub const TRACK: Rgb565 = Rgb565::new(5, 10, 5);
pub const FOOTER_BG: Rgb565 = BG;
pub const TOAST_BG: Rgb565 = ACCENT;
pub const TOAST_FG: Rgb565 = SELECT_FG;

pub const fn screen_rect() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT))
}

pub const fn status_rect() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH, STATUS_H))
}

pub const fn content_rect() -> Rectangle {
    Rectangle::new(Point::new(0, CONTENT_Y), Size::new(WIDTH, CONTENT_H))
}

pub const fn footer_rect() -> Rectangle {
    Rectangle::new(Point::new(0, FOOTER_Y), Size::new(WIDTH, FOOTER_H))
}
