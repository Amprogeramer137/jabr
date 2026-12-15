//! Visual language of the Jabr interface.
//!
//! One place for the palette, the embedded fonts, the text and direction
//! helpers, and every widget style.  Widgets never hard-code a colour or a
//! font; they ask this module.

use super::{Message, Mode};
use crate::i18n::Lang;
use iced::advanced::text::Shaping;
use iced::border::Radius;
use iced::widget::container::Style as BoxStyle;
use iced::widget::text::IntoFragment;
use iced::widget::{Row, Space, Text, button, container, scrollable, text, text_input};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Shadow, Theme};

// ---------------------------------------------------------------- palette ---

pub(super) const BG: Color = Color::from_rgb(0.035, 0.047, 0.078);
pub(super) const SURFACE: Color = Color::from_rgb(0.055, 0.075, 0.118);
pub(super) const SURFACE_2: Color = Color::from_rgb(0.075, 0.098, 0.149);
pub(super) const SURFACE_3: Color = Color::from_rgb(0.098, 0.125, 0.188);
pub(super) const BORDER: Color = Color::from_rgb(0.145, 0.180, 0.259);
pub(super) const BORDER_SOFT: Color = Color::from_rgb(0.102, 0.129, 0.196);
pub(super) const TEXT: Color = Color::from_rgb(0.925, 0.941, 0.973);
pub(super) const DIM: Color = Color::from_rgb(0.608, 0.651, 0.741);
pub(super) const FAINT: Color = Color::from_rgb(0.412, 0.455, 0.545);

/// Blue accent of the equation solver.
pub(super) const ACCENT: Color = Color::from_rgb(0.435, 0.663, 1.000);
pub(super) const ACCENT_DEEP: Color = Color::from_rgb(0.098, 0.157, 0.275);
pub(super) const ACCENT_BORDER: Color = Color::from_rgb(0.169, 0.267, 0.443);

/// Mint accent of the inverse tool (also used for every final answer).
pub(super) const ANSWER: Color = Color::from_rgb(0.373, 0.890, 0.706);
pub(super) const ANSWER_DEEP: Color = Color::from_rgb(0.067, 0.176, 0.153);
pub(super) const ANSWER_BORDER: Color = Color::from_rgb(0.122, 0.310, 0.267);

/// Amber used for warnings, approximate values and non-solved states.
pub(super) const AMBER: Color = Color::from_rgb(1.000, 0.773, 0.420);
pub(super) const AMBER_DEEP: Color = Color::from_rgb(0.212, 0.165, 0.086);

// ------------------------------------------------------------------ fonts ---

/// STIX Two Math is an OpenType MATH face designed for scientific publishing.
pub(super) const MATH_FONT: Font = Font::with_name("STIX Two Math");
/// Monospaced face for the English interface.
pub(super) const MONO_FONT: Font = Font::with_name("JetBrains Mono");
/// Vazirmatn is a Persian/Latin face with a large, well hinted x-height.
pub(super) const PERSIAN_FONT: Font = Font::with_name("Vazirmatn");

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
pub(super) fn chrome_font(lang: Lang) -> Font {
    if lang.is_rtl() {
        PERSIAN_FONT
    } else {
        MONO_FONT
    }
}

/// Running prose.  English keeps the mathematical face it always had; Persian
/// needs Vazirmatn, and the math symbols inside a sentence fall back to STIX.
pub(super) fn prose_font(lang: Lang) -> Font {
    if lang.is_rtl() {
        PERSIAN_FONT
    } else {
        MATH_FONT
    }
}

pub(super) fn ui<'a>(lang: Lang, value: impl IntoFragment<'a>) -> Text<'a> {
    text(value)
        .font(chrome_font(lang))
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

pub(super) fn label<'a>(lang: Lang, value: impl IntoFragment<'a>) -> Text<'a> {
    ui(lang, value).size(11)
}

/// A chip/badge label whose width is fixed to its measured, intrinsic width.
pub(super) fn tight_ui<'a>(
    lang: Lang,
    value: &str,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    let family = if lang.is_rtl() {
        "Vazirmatn"
    } else {
        "JetBrains Mono"
    };
    let measured = crate::metrics::width(value, size, family);

    ui(lang, value.to_owned())
        .size(size)
        .color(color)
        .width(Length::Fixed(measured))
        .into()
}

/// A mathematical chip label with a measured, fixed width.
pub(super) fn tight_math<'a>(value: &str, size: f32, color: Color) -> Element<'a, Message> {
    let measured = crate::metrics::width(value, size, "STIX Two Math");

    math(value.to_owned())
        .size(size)
        .color(color)
        .width(Length::Fixed(measured))
        .into()
}

/// Prose, headings and equations stretch across their container.  Persian
/// glyph runs are right-aligned by the shaper inside that full width.
pub(super) fn fill<'a>(text: Text<'a>) -> Element<'a, Message> {
    text.width(Length::Fill).into()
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
) -> Element<'a, Message> {
    container(tight_ui(lang, value, 11.0, color))
        .padding([3, 10])
        .style(move |_| BoxStyle {
            background: Some(Background::Color(background)),
            border: Border {
                color: background,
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

// ----------------------------------------------------------------- styles ---

pub(super) fn root_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(BG)),
        text_color: Some(TEXT),
        ..BoxStyle::default()
    }
}

pub(super) fn scroll_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let hovered = matches!(
        status,
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
    );
    let scroller = if hovered {
        Color::from_rgb(0.34, 0.40, 0.52)
    } else {
        Color::from_rgb(0.19, 0.23, 0.32)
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
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn input_card_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: Radius::from(16.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..BoxStyle::default()
    }
}

pub(super) fn switch_track(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn answer_box(border: Color) -> impl Fn(&Theme) -> BoxStyle + 'static {
    move |_theme| BoxStyle {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(16.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: iced::Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        ..BoxStyle::default()
    }
}

pub(super) fn stat_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(SURFACE_2)),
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
            radius: Radius::from(14.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn step_box(_theme: &Theme) -> BoxStyle {
    BoxStyle {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: BORDER_SOFT,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn step_badge(mode: Mode) -> impl Fn(&Theme) -> BoxStyle + 'static {
    move |_theme| BoxStyle {
        background: Some(Background::Color(mode.accent_deep())),
        border: Border {
            color: mode.accent_deep(),
            width: 1.0,
            radius: Radius::from(7.0),
        },
        ..BoxStyle::default()
    }
}

pub(super) fn primary_button(
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style + 'static {
    move |_theme, status| {
        let background = match status {
            button::Status::Hovered | button::Status::Pressed => Color { a: 0.88, ..accent },
            _ => accent,
        };
        button::Style {
            background: Some(Background::Color(background)),
            text_color: BG,
            border: Border {
                color: background,
                width: 0.0,
                radius: Radius::from(12.0),
            },
            shadow: Shadow {
                color: Color { a: 0.28, ..accent },
                offset: iced::Vector::new(0.0, 4.0),
                blur_radius: 12.0,
            },
        }
    }
}

pub(super) fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => Some(Background::Color(SURFACE_2)),
        _ => None,
    };
    button::Style {
        background,
        text_color: TEXT,
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        shadow: Shadow::default(),
    }
}

pub(super) fn chip_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (background, border) = match status {
        button::Status::Hovered | button::Status::Pressed => (SURFACE_3, ACCENT),
        _ => (SURFACE_2, BORDER_SOFT),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: TEXT,
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(9.0),
        },
        shadow: Shadow::default(),
    }
}

pub(super) fn chip_active(_theme: &Theme, status: button::Status) -> button::Style {
    let border = match status {
        button::Status::Hovered | button::Status::Pressed => ACCENT,
        _ => ACCENT,
    };
    button::Style {
        background: Some(Background::Color(ACCENT_DEEP)),
        text_color: TEXT,
        border: Border {
            color: border,
            width: 1.0,
            radius: Radius::from(9.0),
        },
        shadow: Shadow::default(),
    }
}

pub(super) fn tab_button(
    _theme: &Theme,
    status: button::Status,
    active: bool,
    accent: Color,
) -> button::Style {
    let (background, border_color) = if active {
        (Some(Background::Color(Color { a: 0.22, ..accent })), accent)
    } else {
        match status {
            button::Status::Hovered | button::Status::Pressed => {
                (Some(Background::Color(SURFACE_2)), Color::TRANSPARENT)
            }
            _ => (None, Color::TRANSPARENT),
        }
    };
    button::Style {
        background,
        text_color: TEXT,
        border: Border {
            color: border_color,
            width: if active { 1.0 } else { 0.0 },
            radius: Radius::from(9.0),
        },
        shadow: Shadow::default(),
    }
}

pub(super) fn history_button(_theme: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => Some(Background::Color(SURFACE_2)),
        _ => None,
    };
    button::Style {
        background,
        text_color: TEXT,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(10.0),
        },
        shadow: Shadow::default(),
    }
}

pub(super) fn input_box(
    accent: Color,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style + 'static {
    move |_theme, status| {
        let border = match status {
            text_input::Status::Focused => accent,
            text_input::Status::Hovered => Color::from_rgb(0.21, 0.26, 0.37),
            _ => BORDER,
        };
        text_input::Style {
            background: Background::Color(BG),
            border: Border {
                color: border,
                width: 1.0,
                radius: Radius::from(12.0),
            },
            icon: DIM,
            placeholder: FAINT,
            value: TEXT,
            selection: Color { a: 0.35, ..accent },
        }
    }
}
