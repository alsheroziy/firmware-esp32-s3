use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_6X13_BOLD, FONT_10X20};
use embedded_graphics::mono_font::{MonoFont, MonoTextStyle, MonoTextStyleBuilder};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{
    Circle, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle, RoundedRectangle, Triangle,
};
use embedded_graphics::text::{Alignment, Baseline, Text, TextStyle, TextStyleBuilder};

use crate::icons::{self, Icon};
use crate::theme::*;

fn style(
    font: &'static MonoFont<'static>,
    fg: Rgb565,
    bg: Rgb565,
) -> MonoTextStyle<'static, Rgb565> {
    MonoTextStyleBuilder::new()
        .font(font)
        .text_color(fg)
        .background_color(bg)
        .build()
}

fn aligned(alignment: Alignment) -> TextStyle {
    TextStyleBuilder::new()
        .alignment(alignment)
        .baseline(Baseline::Top)
        .build()
}

pub fn status_bar<D>(d: &mut D, title: &str, right: &str) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let bar = status_rect();
    d.fill_solid(
        &Rectangle::new(bar.top_left, Size::new(WIDTH, STATUS_H - 1)),
        STATUS_BG,
    )?;
    d.fill_solid(
        &Rectangle::new(Point::new(0, STATUS_H as i32 - 1), Size::new(WIDTH, 1)),
        ACCENT,
    )?;
    let s = style(&FONT_6X10, STATUS_FG, STATUS_BG);
    Text::with_text_style(title, Point::new(3, 2), s, aligned(Alignment::Left)).draw(d)?;
    Text::with_text_style(
        right,
        Point::new(WIDTH as i32 - 3, 2),
        style(&FONT_6X10, MUTED, STATUS_BG),
        aligned(Alignment::Right),
    )
    .draw(d)?;
    Ok(())
}

pub struct RowView<'a> {
    pub icon: Option<&'a Icon>,
    pub label: &'a str,
    pub subtitle: &'a str,
    pub tag: &'a str,
    pub enabled: bool,
}

pub fn list_row<D>(
    d: &mut D,
    layout: ListLayout,
    slot: usize,
    row: &RowView<'_>,
    selected: bool,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let rect = layout.row_rect(slot);
    let bg = if selected { SELECT_BG } else { BG };
    let fg = match (row.enabled, selected) {
        (_, true) => SELECT_FG,
        (true, false) => FG,
        (false, false) => DISABLED,
    };
    d.fill_solid(&rect, BG)?;
    if selected {
        let pill = Rectangle::new(
            rect.top_left + Point::new(2, 1),
            Size::new(rect.size.width - 4, rect.size.height - 2),
        );
        RoundedRectangle::with_equal_corners(pill, Size::new(4, 4))
            .into_styled(PrimitiveStyle::with_fill(SELECT_BG))
            .draw(d)?;
    }

    let y = rect.top_left.y;
    let two_line = !row.subtitle.is_empty() && layout.row_h >= 24;
    let label_y = if two_line { y + 3 } else { y + 4 };
    let icon_y = y + (layout.row_h as i32 - icons::SIZE as i32) / 2;
    let text_x = match row.icon {
        Some(icon) => {
            icon.draw(d, Point::new(5, icon_y), fg)?;
            5 + icons::SIZE as i32 + 6
        }
        None => 6,
    };
    Text::with_text_style(
        row.label,
        Point::new(text_x, label_y),
        style(&FONT_6X10, fg, bg),
        aligned(Alignment::Left),
    )
    .draw(d)?;

    if two_line {
        let sub_fg = match (row.enabled, selected) {
            (_, true) => SELECT_SUB,
            (true, false) => MUTED,
            (false, false) => DISABLED,
        };
        Text::with_text_style(
            row.subtitle,
            Point::new(text_x, y + 14),
            style(&FONT_6X10, sub_fg, bg),
            aligned(Alignment::Left),
        )
        .draw(d)?;
    }

    if !row.tag.is_empty() {
        let tag_fg = if selected { SELECT_FG } else { MUTED };
        Text::with_text_style(
            row.tag,
            Point::new(ROW_W as i32 - 3, label_y),
            style(&FONT_6X10, tag_fg, bg),
            aligned(Alignment::Right),
        )
        .draw(d)?;
    }
    Ok(())
}

pub fn list_filler<D>(d: &mut D, layout: ListLayout, rows_drawn: usize) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let top = LIST_TOP + (rows_drawn as i32) * layout.row_h as i32;
    let bottom = CONTENT_BOTTOM;
    d.fill_solid(
        &Rectangle::new(Point::new(0, CONTENT_Y), Size::new(ROW_W, 1)),
        BG,
    )?;
    if bottom > top {
        d.fill_solid(
            &Rectangle::new(Point::new(0, top), Size::new(ROW_W, (bottom - top) as u32)),
            BG,
        )?;
    }
    Ok(())
}

pub fn scrollbar<D>(
    d: &mut D,
    layout: ListLayout,
    len: usize,
    scroll: usize,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let x = ROW_W as i32;
    let area = Rectangle::new(Point::new(x, CONTENT_Y), Size::new(SCROLLBAR_W, CONTENT_H));
    d.fill_solid(&area, BG)?;
    let visible = layout.visible;
    if len <= visible {
        return Ok(());
    }
    let track_h = CONTENT_H - 4;
    let track = Rectangle::new(Point::new(x + 1, CONTENT_Y + 2), Size::new(2, track_h));
    d.fill_solid(&track, TRACK)?;
    let thumb_h = ((track_h as usize * visible) / len).max(6) as u32;
    let max_scroll = len - visible;
    let thumb_y = ((track_h - thumb_h) as usize * scroll / max_scroll) as i32;
    d.fill_solid(
        &Rectangle::new(
            Point::new(x + 1, CONTENT_Y + 2 + thumb_y),
            Size::new(2, thumb_h),
        ),
        ACCENT,
    )
}

pub fn clear_content<D>(d: &mut D) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    d.fill_solid(&content_rect(), BG)
}

pub const INFO_LINE_H: i32 = 16;

pub fn info_line<D>(d: &mut D, index: usize, label: &str, value: &str) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let y = CONTENT_Y + 4 + index as i32 * INFO_LINE_H;
    d.fill_solid(
        &Rectangle::new(Point::new(0, y), Size::new(WIDTH, INFO_LINE_H as u32)),
        BG,
    )?;
    Text::with_text_style(
        label,
        Point::new(4, y + 3),
        style(&FONT_6X10, MUTED, BG),
        aligned(Alignment::Left),
    )
    .draw(d)?;
    Text::with_text_style(
        value,
        Point::new(WIDTH as i32 - 4, y + 3),
        style(&FONT_6X10, FG, BG),
        aligned(Alignment::Right),
    )
    .draw(d)?;
    Ok(())
}

pub fn info_filler<D>(d: &mut D, lines: usize) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let top = CONTENT_Y + 4 + lines as i32 * INFO_LINE_H;
    d.fill_solid(
        &Rectangle::new(Point::new(0, CONTENT_Y), Size::new(WIDTH, 4)),
        BG,
    )?;
    if CONTENT_BOTTOM > top {
        d.fill_solid(
            &Rectangle::new(
                Point::new(0, top),
                Size::new(WIDTH, (CONTENT_BOTTOM - top) as u32),
            ),
            BG,
        )?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    UpDown,
    Ok,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub key: Key,
    pub label: &'static str,
}

fn key_glyph<D>(d: &mut D, key: Key, x: i32, color: Rgb565) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let fill = PrimitiveStyle::with_fill(color);
    let y = FOOTER_Y + 2;
    match key {
        Key::UpDown => {
            Triangle::new(
                Point::new(x + 3, y),
                Point::new(x, y + 3),
                Point::new(x + 6, y + 3),
            )
            .into_styled(fill)
            .draw(d)?;
            Triangle::new(
                Point::new(x, y + 5),
                Point::new(x + 6, y + 5),
                Point::new(x + 3, y + 8),
            )
            .into_styled(fill)
            .draw(d)
        }
        Key::Ok => Circle::new(Point::new(x, y), 8).into_styled(fill).draw(d),
        Key::Back => Triangle::new(
            Point::new(x, y + 4),
            Point::new(x + 6, y),
            Point::new(x + 6, y + 8),
        )
        .into_styled(fill)
        .draw(d),
    }
}

pub fn footer<D>(d: &mut D, hints: &[Hint], toast: Option<&str>) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let rect = footer_rect();
    if let Some(text) = toast {
        d.fill_solid(&rect, TOAST_BG)?;
        return Text::with_text_style(
            text,
            Point::new(WIDTH as i32 / 2, FOOTER_Y + 1),
            style(&FONT_6X10, TOAST_FG, TOAST_BG),
            aligned(Alignment::Center),
        )
        .draw(d)
        .map(|_| ());
    }
    d.fill_solid(&rect, FOOTER_BG)?;
    d.fill_solid(
        &Rectangle::new(Point::new(0, FOOTER_Y), Size::new(WIDTH, 1)),
        TRACK,
    )?;
    let mut x = 3;
    for hint in hints {
        key_glyph(d, hint.key, x, ACCENT)?;
        let end = Text::with_text_style(
            hint.label,
            Point::new(x + 9, FOOTER_Y + 1),
            style(&FONT_6X10, MUTED, FOOTER_BG),
            aligned(Alignment::Left),
        )
        .draw(d)?;
        x = end.x + 6;
    }
    Ok(())
}

pub const DIALOG_RECT: Rectangle = Rectangle::new(Point::new(6, 36), Size::new(116, 92));

pub struct DialogView<'a> {
    pub title: &'a str,
    pub message: &'a str,
    pub buttons: &'a [&'a str],
    pub focus: usize,
}

pub fn dialog<D>(d: &mut D, view: &DialogView<'_>) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let frame = RoundedRectangle::with_equal_corners(DIALOG_RECT, Size::new(4, 4));
    frame
        .into_styled(
            PrimitiveStyleBuilder::new()
                .fill_color(DIALOG_BG)
                .stroke_color(ACCENT)
                .stroke_width(1)
                .build(),
        )
        .draw(d)?;

    let left = DIALOG_RECT.top_left.x;
    let top = DIALOG_RECT.top_left.y;
    let w = DIALOG_RECT.size.width as i32;
    let cx = left + w / 2;

    Text::with_text_style(
        view.title,
        Point::new(cx, top + 5),
        style(&FONT_6X13_BOLD, ACCENT, DIALOG_BG),
        aligned(Alignment::Center),
    )
    .draw(d)?;

    for (i, line) in view.message.split('\n').take(4).enumerate() {
        Text::with_text_style(
            line,
            Point::new(cx, top + 24 + i as i32 * 12),
            style(&FONT_6X10, FG, DIALOG_BG),
            aligned(Alignment::Center),
        )
        .draw(d)?;
    }

    let count = view.buttons.len().max(1) as i32;
    let btn_w = (w - 8 - (count - 1) * 6) / count;
    let btn_y = top + DIALOG_RECT.size.height as i32 - 20;
    for (i, label) in view.buttons.iter().enumerate() {
        let x = left + 4 + i as i32 * (btn_w + 6);
        let focused = i == view.focus;
        let (bg, fg) = if focused {
            (ACCENT, SELECT_FG)
        } else {
            (TRACK, FG)
        };
        let rect = Rectangle::new(Point::new(x, btn_y), Size::new(btn_w as u32, 15));
        RoundedRectangle::with_equal_corners(rect, Size::new(3, 3))
            .into_styled(PrimitiveStyleBuilder::new().fill_color(bg).build())
            .draw(d)?;
        Text::with_text_style(
            label,
            Point::new(x + btn_w / 2, btn_y + 3),
            style(&FONT_6X10, fg, bg),
            aligned(Alignment::Center),
        )
        .draw(d)?;
    }
    Ok(())
}

pub const OS_NAME: &str = "Hi OS";
const BOOT_BAR: Rectangle = Rectangle::new(Point::new(24, 128), Size::new(80, 4));

pub fn boot_screen<D>(d: &mut D, version: &str) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    d.fill_solid(&screen_rect(), BG)?;
    let cx = WIDTH as i32 / 2;
    let badge = Rectangle::new(Point::new(cx - 24, 26), Size::new(48, 48));
    RoundedRectangle::with_equal_corners(badge, Size::new(12, 12))
        .into_styled(PrimitiveStyle::with_fill(ACCENT))
        .draw(d)?;
    Text::with_text_style(
        "hi",
        Point::new(cx, 39),
        MonoTextStyle::new(&FONT_10X20, SELECT_FG),
        aligned(Alignment::Center),
    )
    .draw(d)?;
    Text::with_text_style(
        OS_NAME,
        Point::new(cx, 84),
        MonoTextStyle::new(&FONT_10X20, FG),
        aligned(Alignment::Center),
    )
    .draw(d)?;
    let mut ver: heapless::String<16> = heapless::String::new();
    let _ = ver.push('v');
    let _ = ver.push_str(version);
    Text::with_text_style(
        &ver,
        Point::new(cx, 106),
        MonoTextStyle::new(&FONT_6X10, MUTED),
        aligned(Alignment::Center),
    )
    .draw(d)?;
    boot_progress(d, 0)?;
    Text::with_text_style(
        "ESP32-S3",
        Point::new(cx, 144),
        MonoTextStyle::new(&FONT_6X10, DISABLED),
        aligned(Alignment::Center),
    )
    .draw(d)?;
    Ok(())
}

pub fn boot_progress<D>(d: &mut D, percent: u32) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    d.fill_solid(&BOOT_BAR, TRACK)?;
    let w = BOOT_BAR.size.width * percent.min(100) / 100;
    if w > 0 {
        d.fill_solid(
            &Rectangle::new(BOOT_BAR.top_left, Size::new(w, BOOT_BAR.size.height)),
            ACCENT,
        )?;
    }
    Ok(())
}

pub fn display_test<D>(d: &mut D) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let screen = screen_rect();
    d.fill_solid(&screen, BG)?;
    let w = WIDTH as i32;
    let h = HEIGHT as i32;

    screen
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(FG)
                .stroke_width(1)
                .build(),
        )
        .draw(d)?;
    for (x, y, color) in [
        (0, 0, Rgb565::YELLOW),
        (w - 5, 0, Rgb565::CYAN),
        (0, h - 5, Rgb565::MAGENTA),
        (w - 5, h - 5, Rgb565::WHITE),
    ] {
        d.fill_solid(&Rectangle::new(Point::new(x, y), Size::new(5, 5)), color)?;
    }

    Text::with_text_style(
        "COLOR TEST",
        Point::new(w / 2, 8),
        MonoTextStyle::new(&FONT_6X13_BOLD, FG),
        aligned(Alignment::Center),
    )
    .draw(d)?;

    let bar_w = (w - 8) / 3;
    for (i, (color, name)) in [
        (Rgb565::RED, "R"),
        (Rgb565::GREEN, "G"),
        (Rgb565::BLUE, "B"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 4 + i as i32 * bar_w;
        d.fill_solid(
            &Rectangle::new(Point::new(x, 28), Size::new(bar_w as u32, 56)),
            color,
        )?;
        Text::with_text_style(
            name,
            Point::new(x + bar_w / 2, 50),
            MonoTextStyle::new(&FONT_6X13_BOLD, Rgb565::BLACK),
            aligned(Alignment::Center),
        )
        .draw(d)?;
    }

    for i in 0..(w - 8) {
        let level = (i * 31 / (w - 9)) as u8;
        d.fill_solid(
            &Rectangle::new(Point::new(4 + i, 90), Size::new(1, 12)),
            Rgb565::new(level, level * 2, level),
        )?;
    }

    let small = MonoTextStyle::new(&FONT_6X10, MUTED);
    Text::with_text_style(
        "128x160 ST7735S",
        Point::new(w / 2, 110),
        small,
        aligned(Alignment::Center),
    )
    .draw(d)?;
    Text::with_text_style(
        "all 4 corners +",
        Point::new(w / 2, 124),
        small,
        aligned(Alignment::Center),
    )
    .draw(d)?;
    Text::with_text_style(
        "border visible?",
        Point::new(w / 2, 136),
        small,
        aligned(Alignment::Center),
    )
    .draw(d)?;
    Ok(())
}
