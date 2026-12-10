use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_6X13_BOLD, FONT_10X20};
use embedded_graphics::mono_font::{MonoFont, MonoTextStyle, MonoTextStyleBuilder};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle, RoundedRectangle};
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
    pub tag: &'a str,
    pub enabled: bool,
}

pub fn list_row<D>(
    d: &mut D,
    slot: usize,
    row: &RowView<'_>,
    selected: bool,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let rect = row_rect(slot);
    let bg = if selected { SELECT_BG } else { BG };
    let fg = match (row.enabled, selected) {
        (_, true) => SELECT_FG,
        (true, false) => FG,
        (false, false) => DISABLED,
    };
    d.fill_solid(&rect, bg)?;

    let y = rect.top_left.y;
    let text_x = match row.icon {
        Some(icon) => {
            icon.draw(d, Point::new(4, y + 3), fg)?;
            4 + icons::SIZE as i32 + 5
        }
        None => 6,
    };
    Text::with_text_style(
        row.label,
        Point::new(text_x, y + 4),
        style(&FONT_6X10, fg, bg),
        aligned(Alignment::Left),
    )
    .draw(d)?;

    if !row.tag.is_empty() {
        let tag_fg = if selected { SELECT_FG } else { MUTED };
        Text::with_text_style(
            row.tag,
            Point::new(ROW_W as i32 - 3, y + 4),
            style(&FONT_6X10, tag_fg, bg),
            aligned(Alignment::Right),
        )
        .draw(d)?;
    }
    Ok(())
}

pub fn list_filler<D>(d: &mut D, rows_drawn: usize) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let top = LIST_TOP + (rows_drawn as i32) * ROW_H as i32;
    let bottom = HEIGHT as i32;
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

pub fn scrollbar<D>(d: &mut D, len: usize, scroll: usize) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    let x = ROW_W as i32;
    let area = Rectangle::new(Point::new(x, CONTENT_Y), Size::new(SCROLLBAR_W, CONTENT_H));
    d.fill_solid(&area, BG)?;
    if len <= VISIBLE_ROWS {
        return Ok(());
    }
    let track_h = CONTENT_H - 4;
    let track = Rectangle::new(Point::new(x + 1, CONTENT_Y + 2), Size::new(2, track_h));
    d.fill_solid(&track, TRACK)?;
    let thumb_h = ((track_h as usize * VISIBLE_ROWS) / len).max(6) as u32;
    let max_scroll = len - VISIBLE_ROWS;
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
    if (HEIGHT as i32) > top {
        d.fill_solid(
            &Rectangle::new(Point::new(0, top), Size::new(WIDTH, HEIGHT - top as u32)),
            BG,
        )?;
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

pub fn boot_screen<D>(d: &mut D, version: &str) -> Result<(), D::Error>
where
    D: DrawTarget<Color = Rgb565>,
{
    d.fill_solid(&screen_rect(), BG)?;
    let cx = WIDTH as i32 / 2;
    icons::GEAR.draw(d, Point::new(cx - 6, 38), ACCENT)?;
    Text::with_text_style(
        "RUST FW",
        Point::new(cx, 60),
        MonoTextStyle::new(&FONT_10X20, FG),
        aligned(Alignment::Center),
    )
    .draw(d)?;
    Text::with_text_style(
        version,
        Point::new(cx, 84),
        MonoTextStyle::new(&FONT_6X10, MUTED),
        aligned(Alignment::Center),
    )
    .draw(d)?;
    Text::with_text_style(
        "ESP32-S3",
        Point::new(cx, 140),
        MonoTextStyle::new(&FONT_6X10, DISABLED),
        aligned(Alignment::Center),
    )
    .draw(d)?;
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
