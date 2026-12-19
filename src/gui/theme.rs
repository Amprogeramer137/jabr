//! Visual language of the Jabr interface.
//!
//! One place for the palette, the embedded fonts, the text and direction
//! helpers, and every widget style.  Widgets never hard-code a colour or a
//! font; they ask this module.

use super::{Message, Mode};
use crate::i18n::Lang;
use std::borrow::Cow;
use iced::advanced::text::Shaping;
use iced::border::Radius;
use iced::gradient;
use iced::widget::container::Style as BoxStyle;
use iced::widget::text::IntoFragment;
use iced::widget::{Row, Space, Text, button, container, scrollable, text, text_input};
use iced::alignment::Horizontal;
use iced::{
    font, Alignment, Background, Border, Color, Element, Font, Gradient, Length, Radians, Shadow,
    Theme,
};

// ---------------------------------------------------------------- palette ---

/// Deep ink canvas behind the work column.
pub(super) const BG: Color = Color::from_rgb(0.027, 0.039, 0.067);
/// Slightly lifted bottom stop for the backdrop gradient.
pub(super) const BG_LOW: Color = Color::from_rgb(0.039, 0.055, 0.090);
/// The dark well inside inputs and the graph.
pub(super) const WELL: Color = Color::from_rgb(0.020, 0.031, 0.055);

pub(super) const SURFACE: Color = Color::from_rgb(0.055, 0.078, 0.122);
pub(super) const SURFACE_2: Color = Color::from_rgb(0.078, 0.106, 0.161);
pub(super) const SURFACE_3: Color = Color::from_rgb(0.110, 0.145, 0.212);
pub(super) const TRAY: Color = Color::from_rgb(0.043, 0.063, 0.102);
pub(super) const BORDER: Color = Color::from_rgb(0.169, 0.212, 0.298);
pub(super) const BORDER_SOFT: Color = Color::from_rgb(0.114, 0.149, 0.220);
pub(super) const TEXT: Color = Color::from_rgb(0.933, 0.945, 0.973);
pub(super) const DIM: Color = Color::from_rgb(0.651, 0.702, 0.792);
pub(super) const FAINT: Color = Color::from_rgb(0.459, 0.510, 0.612);

/// Blue accent of the equation solver.
pub(super) const ACCENT: Color = Color::from_rgb(0.498, 0.714, 1.000);
pub(super) const ACCENT_DEEP: Color = Color::from_rgb(0.082, 0.145, 0.259);
pub(super) const ACCENT_BORDER: Color = Color::from_rgb(0.204, 0.325, 0.510);

/// Mint accent of the inverse tool (also used for every final answer).
pub(super) const ANSWER: Color = Color::from_rgb(0.435, 0.914, 0.753);
pub(super) const ANSWER_DEEP: Color = Color::from_rgb(0.059, 0.180, 0.149);
pub(super) const ANSWER_BORDER: Color = Color::from_rgb(0.129, 0.337, 0.290);

/// Amber used for warnings, approximate values and non-solved states.
pub(super) const AMBER: Color = Color::from_rgb(1.000, 0.800, 0.478);
pub(super) const AMBER_DEEP: Color = Color::from_rgb(0.224, 0.169, 0.082);
pub(super) const AMBER_BORDER: Color = Color::from_rgb(0.427, 0.333, 0.169);

/// Blend `b` into `a` by `t` (0 keeps `a`, 1 returns `b`).
pub(super) fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// A vertical linear gradient, top to bottom.
///
/// The WebGL backend of Iced 0.13 cannot draw gradient quads (its shader uses
/// 16-bit float pack/unpack that the GLSL translation does not support), so
/// the browser / Android build blends the two stops into one solid colour.
#[cfg(target_arch = "wasm32")]
pub(super) fn vertical(top: Color, bottom: Color) -> Background {
    Background::Color(mix(top, bottom, 0.5))
}

/// A vertical linear gradient, top to bottom.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn vertical(top: Color, bottom: Color) -> Background {
    Background::Gradient(Gradient::Linear(
        gradient::Linear::new(Radians::from(std::f32::consts::PI))
            .add_stop(0.0, top)
            .add_stop(1.0, bottom),
    ))
}

fn shadow(color: Color, y: f32, blur: f32) -> Shadow {
    Shadow {
        color,
        offset: iced::Vector::new(0.0, y),
        blur_radius: blur,
    }
}

// ------------------------------------------------------------------ fonts ---

/// STIX Two Math is an OpenType MATH face designed for scientific publishing.
pub(super) const MATH_FONT: Font = Font::with_name("STIX Two Math");
/// Monospaced face for the English interface.
pub(super) const MONO_FONT: Font = Font::with_name("JetBrains Mono");
/// Vazirmatn is a Persian/Latin face with a large, well hinted x-height.
pub(super) const PERSIAN_FONT: Font = Font::with_name("Vazirmatn");

const MONO_BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..MONO_FONT
};
const PERSIAN_BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..PERSIAN_FONT
};

pub(super) const MATH_FONT_DATA: &[u8] =
    include_bytes!("../../assets/fonts/STIXTwoMath-Regular.otf");
pub(super) const MONO_FONT_DATA: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
pub(super) const MONO_MEDIUM_DATA: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-Medium.ttf");
pub(super) const MONO_BOLD_DATA: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-Bold.ttf");
pub(super) const PERSIAN_FONT_DATA: &[u8] =
    include_bytes!("../../assets/fonts/Vazirmatn-Regular.ttf");
pub(super) const PERSIAN_MEDIUM_DATA: &[u8] =
    include_bytes!("../../assets/fonts/Vazirmatn-Medium.ttf");
pub(super) const PERSIAN_BOLD_DATA: &[u8] = include_bytes!("../../assets/fonts/Vazirmatn-Bold.ttf");

// -------------------------------------------------------------- direction ---

/// A row whose children are given in reading order and mirrored for Persian.
pub(super) fn dir_row<'a>(lang: Lang, items: Vec<Element<'a, Message>>) -> Row<'a, Message> {
    let items: Vec<Element<'a, Message>> = if lang.is_rtl() {
        items.into_iter().rev().collect()
    } else {
        items
    };
    Row::with_children(items).width(Length::Fill)
}

/// A compact row (no fill width) whose children are mirrored for Persian.
pub(super) fn compact_row<'a>(lang: Lang, items: Vec<Element<'a, Message>>) -> Row<'a, Message> {
    let items: Vec<Element<'a, Message>> = if lang.is_rtl() {
        items.into_iter().rev().collect()
    } else {
        items
    };
    Row::with_children(items).align_y(Alignment::Center)
}

/// A row of chips that hugs the reading-start edge of the available width.
pub(super) fn chip_row<'a>(lang: Lang, items: Vec<Element<'a, Message>>) -> Row<'a, Message> {
    let mut children: Vec<Element<'a, Message>> = Vec::with_capacity(items.len() + 1);
    let slack = Space::new(Length::Fill, Length::Shrink);

    if lang.is_rtl() {
        // Children are laid out left to right, so the slack has to come first
        // for the chips to end up against the right edge.
        children.push(slack.into());
        children.extend(items.into_iter().rev());
    } else {
        children.extend(items);
        children.push(slack.into());
    }

    Row::with_children(children).align_y(Alignment::Center)
}

// ------------------------------------------------------------------- text ---

/// Interface chrome: buttons, labels, chips.
/// Vazirmatn is used everywhere for a consistent Persian-friendly UI.
pub(super) fn chrome_font(_lang: Lang) -> Font {
    PERSIAN_FONT
}

/// Bold chrome for headings, section labels and the primary action.
pub(super) fn chrome_bold_font(_lang: Lang) -> Font {
    PERSIAN_BOLD
}

/// Running prose. Uses Vazirmatn for UI text; math symbols fall back as needed.
pub(super) fn prose_font(_lang: Lang) -> Font {
    PERSIAN_FONT
}

pub(super) fn ui<'a>(lang: Lang, value: impl IntoFragment<'a>) -> Text<'a> {
    text(value)
        .font(chrome_font(lang))
        .shaping(Shaping::Advanced)
}

pub(super) fn ui_bold<'a>(lang: Lang, value: impl IntoFragment<'a>) -> Text<'a> {
    text(value)
        .font(chrome_bold_font(lang))
        .shaping(Shaping::Advanced)
}

pub(super) fn prose<'a>(lang: Lang, value: impl IntoFragment<'a>) -> Text<'a> {
    text(value)
        .font(prose_font(lang))
        .shaping(Shaping::Advanced)
}

pub(super) fn math<'a>(value: impl IntoFragment<'a>) -> Text<'a> {
    text(value).font(MATH_FONT).shaping(Shaping::Advanced)
}

/// Marks LTR-only content inside the Persian interface as part of an RTL
/// paragraph.
///
/// `fill` aligns text with the shaper's base direction. Persian strings are
/// laid out from the right automatically, but a line that starts with Latin
/// letters or digits (for example `a = 1, b = -5, c = 6`) would be treated as
/// LTR and hug the left edge. A leading RIGHT-TO-LEFT MARK fixes the base
/// direction without changing the visible text.
pub(super) fn rtl_marked<'a>(lang: Lang, value: impl Into<Cow<'a, str>>) -> Cow<'a, str> {
    let value = value.into();
    let has_rtl = value.chars().any(|c| {
        matches!(c as u32,
            0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
    });

    if lang.is_rtl() && !has_rtl {
        Cow::Owned(format!("\u{200F}{value}"))
    } else {
        value
    }
}

/// Section heading: bold chrome at a compact size.
pub(super) fn heading<'a>(
    lang: Lang,
    value: impl IntoFragment<'a>,
    size: f32,
    color: Color,
) -> Text<'a> {
    ui_bold(lang, value).size(size).color(color)
}

pub(super) fn label<'a>(lang: Lang, value: impl IntoFragment<'a>) -> Text<'a> {
    ui_bold(lang, value).size(10.5)
}

fn family_name(_lang: Lang) -> &'static str {
    "Vazirmatn"
}

/// A chip/badge label whose width is fixed to its measured, intrinsic width.
pub(super) fn tight_ui<'a>(
    lang: Lang,
    value: &str,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    let measured = crate::metrics::width(value, size, family_name(lang));

    ui(lang, value.to_owned())
        .size(size)
        .color(color)
        .width(Length::Fixed(measured))
        .into()
}

/// Bold fixed-width label for headings and primary actions.
pub(super) fn tight_ui_bold<'a>(
    lang: Lang,
    value: &str,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    let measured = crate::metrics::width_bold(value, size, family_name(lang));

    ui_bold(lang, value.to_owned())
        .size(size)
        .color(color)
        .width(Length::Fixed(measured))
        .into()
}

/// A mathematical chip label with a measured, fixed width.
pub(super) fn tight_math<'a>(value: &str, size: f32, color: Color) -> Element<'a, Message> {
    tight_math_text(value, size, color).into()
}

/// Same as tight_math but returns Text for composition.
pub(super) fn tight_math_text<'a>(value: &str, size: f32, color: Color) -> Text<'a> {
    let measured = crate::metrics::width(value, size, "STIX Two Math");
    math(value.to_owned())
        .size(size)
        .color(color)
        .width(Length::Fixed(measured))
}

/// Prose, headings and equations stretch across their container.
/// Persian text is right-aligned to match RTL reading direction.
pub(super) fn fill<'a>(_lang: Lang, text: Text<'a>) -> Element<'a, Message> {
    // NOTE: `align_x(Right)` misplaces Persian (RTL) paragraphs in iced 0.13,
    // pushing them past the right edge of their container. The shaper already
    // lays RTL lines out from the right, so plain left alignment is correct
    // for both scripts.
    text.width(Length::Fill)
        .align_x(Horizontal::Left)
        .into()
}

/// Math/equation content: fill width, right-aligned for Persian, left for English.
pub(super) fn fill_math<'a>(lang: Lang, text: Text<'a>) -> Element<'a, Message> {
    let t = text.width(Length::Fill);
    let t = if lang.is_rtl() {
        t.align_x(Horizontal::Right)
    } else {
        t.align_x(Horizontal::Left)
    };
    t.into()
}

// --------------------------------------------------------------- primitives ---

/// A small filled circle used as a section marker or legend swatch.
pub(super) fn dot<'a>(color: Color, size: f32) -> Element<'a, Message> {
    container(Space::new(Length::Fixed(size), Length::Fixed(size)))
        .style(move |_| BoxStyle {
            background: Some(Background::Color(color)),
            border: Border {
                color,
                width: 0.0,
                radius: Radius::from(size / 2.0),
            },
            ..BoxStyle::default()
        })
        .into()
}

/// A short line swatch for the legend (mirror line `y = x`).
pub(super) fn line_swatch<'a>(color: Color, width: f32, height: f32) -> Element<'a, Message> {
    container(Space::new(Length::Fixed(width), Length::Fixed(height)))
        .style(move |_| BoxStyle {
            background: Some(Background::Color(color)),
            border: Border {
                color,
                width: 0.0,
                radius: Radius::from(height / 2.0),
            },
            ..BoxStyle::default()
        })
        .into()
}

/// A rounded pill label, used for statuses and branch badges.
pub(super) fn pill<'a>(
    lang: Lang,
    value: &str,
    color: Color,
    background: Color,
    border: Color,
) -> Element<'a, Message> {
    container(tight_ui_bold(lang, value, 10.5, color))
        .padding([4, 10])
        .style(move |_| BoxStyle {
            background: Some(Background::Color(background)),
            border: Border {
                color: border,
                width: 1.0,
                radius: Radius::from(20.0),
            },
            ..BoxStyle::default()
        })
        .into()
}

pub(super) fn divider() -> Element<'static, Message> {
    container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(|_| BoxStyle {
            background: Some(Background::Color(BORDER_SOFT)),
            ..BoxStyle::default()
        })
        .into()
}

/// A slim accent rule that welcomes the eye at the top of a card.
pub(super) fn ribbon(color: Color) -> Element<'static, Message> {
    container(Space::new(Length::Fixed(44.0), Length::Fixed(3.0)))
        .style(move |_| BoxStyle {
            background: Some(Background::Gradient(Gradient::Linear(
                gradient::Linear::new(Radians::from(std::f32::consts::FRAC_PI_2))
                    .add_stop(0.0, Color { a: 0.35, ..color })
                    .add_stop(0.5, color)
                    .add_stop(1.0, Color { a: 0.35, ..color }),
            ))),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(2.0),
            },
            ..BoxStyle::default()
        })
        .into()
}

// ----------------------------------------------------------------- styles ---

pub(super) fn root_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(vertical(Color::from_rgb(0.039, 0.055, 0.090), BG)),
        text_color: Some(TEXT),
        ..BoxStyle::default()
    }
}

pub(super) fn scroll_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let active = matches!(
        status,
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
    );
    let scroller = if active {
        Color::from_rgb(0.32, 0.38, 0.50)
    } else {
        Color::from_rgb(0.19, 0.24, 0.33)
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(8.0),
        },
        scroller: scrollable::Scroller {
            color: scroller,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(8.0),
            },
        },
    };
    scrollable::Style {
        container: BoxStyle::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}

pub(super) fn sidebar_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(vertical(Color::from_rgb(0.047, 0.067, 0.106), SURFACE)),
        border: Border {
            color: BORDER_SOFT,
            width: 0.0,
            radius: Radius::from(0.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn input_card_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(vertical(Color::from_rgb(0.071, 0.098, 0.151), SURFACE)),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: Radius::from(18.0),
        },
        shadow: shadow(Color::from_rgba(0.0, 0.0, 0.0, 0.28), 8.0, 24.0),
        ..BoxStyle::default()
    }
}

pub(super) fn switch_track(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(TRAY)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(14.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn answer_box(border: Color, accent: Color) -> impl Fn(&Theme) -> BoxStyle + 'static {
    move |_theme| BoxStyle {
        background: Some(vertical(
            mix(SURFACE, accent, 0.09),
            mix(SURFACE, accent, 0.02),
        )),
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(20.0),
        },
        shadow: shadow(mix(Color::from_rgba(0.0, 0.0, 0.0, 0.42), accent, 0.10), 12.0, 30.0),
        ..BoxStyle::default()
    }
}

pub(super) fn tray_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(TRAY)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(14.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn stat_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(TRAY)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn plot_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(16.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn step_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(vertical(mix(SURFACE, TRAY, 0.35), TRAY)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(13.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn step_badge(mode: Mode) -> impl Fn(&Theme) -> BoxStyle + 'static {
    move |_theme| BoxStyle {
        background: Some(Background::Color(mode.accent_deep())),
        border: Border {
            color: mode.accent_border(),
            width: 1.0,
            radius: Radius::from(8.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn notice_box(color: Color, background: Color) -> impl Fn(&Theme) -> BoxStyle + 'static {
    move |_theme| BoxStyle {
        background: Some(Background::Color(background)),
        border: Border {
            color: mix(background, color, 0.32),
            width: 1.0,
            radius: Radius::from(11.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn primary_button(
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (top, bottom) = match status {
            button::Status::Hovered => (mix(accent, Color::WHITE, 0.18), accent),
            button::Status::Pressed => (mix(accent, Color::BLACK, 0.12), mix(accent, Color::BLACK, 0.18)),
            _ => (mix(accent, Color::WHITE, 0.06), mix(accent, Color::BLACK, 0.04)),
        };
        button::Style {
            background: Some(vertical(top, bottom)),
            text_color: BG,
            border: Border {
                color: mix(accent, Color::WHITE, 0.15),
                width: 1.0,
                radius: Radius::from(12.0),
            },
            shadow: shadow(Color { a: 0.30, ..accent }, 6.0, 16.0),
        }
    }
}

pub(super) fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (background, border) = match status {
        button::Status::Hovered => (Some(Background::Color(SURFACE_2)), BORDER),
        button::Status::Pressed => (Some(Background::Color(SURFACE_3)), BORDER),
        button::Status::Disabled => (None, BORDER_SOFT),
        _ => (Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.015))), BORDER_SOFT),
    };
    button::Style {
        background,
        text_color: TEXT,
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        shadow: Shadow::default(),
    }
}

/// A keycap: quick-insert tokens and example chips.
pub(super) fn key_button(
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (top, bottom, border) = match status {
            button::Status::Hovered => (SURFACE_3, SURFACE_2, mix(BORDER, accent, 0.55)),
            button::Status::Pressed => (TRAY, SURFACE_2, accent),
            button::Status::Disabled => (SURFACE_2, SURFACE_2, BORDER_SOFT),
            _ => (mix(SURFACE_3, SURFACE_2, 0.25), SURFACE_2, BORDER),
        };
        button::Style {
            background: Some(vertical(top, bottom)),
            text_color: TEXT,
            border: Border {
                color: border,
                width: 1.0,
                radius: Radius::from(9.0),
            },
            shadow: shadow(Color::from_rgba(0.0, 0.0, 0.0, 0.40), 2.0, 4.0),
        }
    }
}

pub(super) fn chip_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (background, border) = match status {
        button::Status::Hovered | button::Status::Pressed => (SURFACE_3, BORDER),
        _ => (SURFACE_2, BORDER_SOFT),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: TEXT,
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        shadow: Shadow::default(),
    }
}

pub(super) fn chip_active(
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let background = match status {
            button::Status::Hovered | button::Status::Pressed => mix(accent, BG, 0.82),
            _ => mix(accent, BG, 0.88),
        };
        button::Style {
            background: Some(Background::Color(background)),
            text_color: TEXT,
            border: Border {
                color: accent,
                width: 1.0,
                radius: Radius::from(10.0),
            },
            shadow: shadow(Color { a: 0.22, ..accent }, 0.0, 10.0),
        }
    }
}

pub(super) fn tab_button(
    _theme: &Theme,
    status: button::Status,
    active: bool,
    accent: Color,
) -> button::Style {
    let (background, border_color, border_width, text_color) = if active {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => mix(SURFACE_2, accent, 0.30),
            _ => mix(SURFACE_2, accent, 0.22),
        };
        (Some(Background::Color(bg)), accent, 1.0, TEXT)
    } else {
        match status {
            button::Status::Hovered | button::Status::Pressed => {
                (Some(Background::Color(SURFACE_2)), Color::TRANSPARENT, 0.0, TEXT)
            }
            _ => (None, Color::TRANSPARENT, 0.0, DIM),
        }
    };
    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: border_width,
            radius: Radius::from(10.0),
        },
        shadow: Shadow::default(),
    }
}

pub(super) fn history_button(
    accent: Color,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let (background, border) = if active {
            (Some(Background::Color(mix(SURFACE_2, accent, 0.12))), mix(BORDER_SOFT, accent, 0.55))
        } else {
            match status {
                button::Status::Hovered => (Some(Background::Color(SURFACE_2)), BORDER_SOFT),
                button::Status::Pressed => (Some(Background::Color(SURFACE_3)), BORDER),
                _ => (Some(Background::Color(Color::TRANSPARENT)), Color::TRANSPARENT),
            }
        };
        button::Style {
            background,
            text_color: TEXT,
            border: Border {
                color: border,
                width: 1.0,
                radius: Radius::from(12.0),
            },
            shadow: Shadow::default(),
        }
    }
}

pub(super) fn input_box(
    accent: Color,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style + 'static {
    move |_theme, status| {
        let (border, width) = match status {
            text_input::Status::Focused => (accent, 1.5),
            text_input::Status::Hovered => (mix(BORDER, accent, 0.35), 1.0),
            _ => (BORDER_SOFT, 1.0),
        };
        text_input::Style {
            background: Background::Color(WELL),
            border: Border {
                color: border,
                width,
                radius: Radius::from(13.0),
            },
            icon: DIM,
            placeholder: FAINT,
            value: TEXT,
            selection: Color { a: 0.35, ..accent },
        }
    }
}

/// Style for a small glyph tile that stands in for an icon.
pub(super) fn glyph_tile(accent: Color, border: Color, size: f32) -> impl Fn(&Theme) -> BoxStyle + 'static {
    move |_theme| BoxStyle {
        text_color: None,
        background: Some(vertical(mix(SURFACE_2, accent, 0.16), mix(TRAY, accent, 0.10))),
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(size * 0.32),
        },
        shadow: Shadow::default(),
    }
}
