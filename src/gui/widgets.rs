//! The panels of the Jabr window: history rail, input card, answer card,
//! worked steps and status chips.

use super::chart::plot_panel;
use super::theme::*;
use super::{CalculatorApp, Message, Mode};
use crate::i18n::{self, Lang};
use crate::mathfmt;
use crate::plot::Plot;
use crate::solver::{Assignment, SolveResponse, Status};
use iced::alignment::Horizontal;
use iced::border::Radius;
use iced::widget::canvas::Cache;
use iced::widget::container::Style as BoxStyle;
use iced::widget::{Column, Row, Space, button, column, container, scrollable, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

/// Widget id of the equation editor, used to focus it on launch.
pub(super) const EDITOR_ID: &str = "jabr-editor";

// ---------------------------------------------------------------- helpers ---

/// A section heading: accent dot, bold small-caps label and a flexible rest.
fn section_header<'a>(
    lang: Lang,
    color: Color,
    title: &str,
    rest: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = vec![
        dot(color, 6.0),
        tight_ui_bold(lang, title, 10.5, FAINT),
    ];
    items.extend(rest);
    dir_row(lang, items)
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// A compact numeric count badge.
fn count_badge<'a>(lang: Lang, value: &str) -> Element<'a, Message> {
    container(tight_ui_bold(lang, value, 10.0, DIM))
        .padding([1, 6])
        .style(|_| BoxStyle {
            background: Some(Background::Color(SURFACE_2)),
            border: Border {
                color: BORDER_SOFT,
                width: 1.0,
                radius: Radius::from(8.0),
            },
            ..BoxStyle::default()
        })
        .into()
}

/// A small pill tag used for qualifiers (approx, multiplicity, …).
fn tag<'a>(lang: Lang, value: &str, color: Color, background: Color, border: Color) -> Element<'a, Message> {
    container(tight_ui_bold(lang, value, 10.0, color))
        .padding([2, 8])
        .style(move |_| BoxStyle {
            background: Some(Background::Color(background)),
            border: Border {
                color: border,
                width: 1.0,
                radius: Radius::from(8.0),
            },
            ..BoxStyle::default()
        })
        .into()
}

// ---------------------------------------------------------------- sidebar ---

/// Brand lockup: a monogram tile and the application name.  The tagline is
/// kept on wide screens and dropped in the phone header.
fn brand<'a>(app: &CalculatorApp, compact: bool) -> Element<'a, Message> {
    let lang = app.lang;
    let accent = app.mode.accent();

    let mark = container(tight_math(
        "\u{2211}",
        if compact { 17.0 } else { 19.0 },
        accent,
    ))
    .padding(if compact { [5, 7] } else { [7, 9] })
    .style(glyph_tile(
        accent,
        app.mode.accent_border(),
        if compact { 30.0 } else { 36.0 },
    ));

    let title = tight_ui_bold(
        lang,
        i18n::pick_str(lang, "جبر", "Jabr"),
        if compact { 16.0 } else { 17.0 },
        TEXT,
    );
    let title: Element<'a, Message> = container(title)
        .width(Length::Fill)
        .align_x(if lang.is_rtl() {
            Horizontal::Right
        } else {
            Horizontal::Left
        })
        .into();
    let mut titles = column![title];
    if !compact {
        titles = titles.push(fill(
            lang,
            prose(
                lang,
                i18n::pick_str(
                    lang,
                    "حل‌کنندهٔ معادله و وارون تابع",
                    "Equation & inverse solver",
                ),
            )
            .size(11)
            .color(FAINT),
        ));
    }
    let titles = titles
        .spacing(if compact { 0 } else { 2 })
        .width(Length::Fill);

    dir_row(lang, vec![mark.into(), titles.into()])
        .spacing(if compact { 9 } else { 11 })
        .align_y(Alignment::Center)
        .into()
}

fn clear_history_button<'a>(app: &CalculatorApp) -> Element<'a, Message> {
    let lang = app.lang;
    button(tight_ui(
        lang,
        i18n::pick_str(lang, "پاک کن", "clear"),
        10.5,
        FAINT,
    ))
    .padding([6, 10])
    .style(ghost_button)
    .on_press(Message::ClearHistory)
    .into()
}

fn history_heading<'a>(app: &CalculatorApp) -> Element<'a, Message> {
    let lang = app.lang;
    let mut rest: Vec<Element<'a, Message>> = vec![];
    if !app.history.is_empty() {
        rest.push(count_badge(lang, &app.history.len().to_string()));
        rest.push(Space::new(Length::Fill, Length::Shrink).into());
        rest.push(clear_history_button(app));
    }
    section_header(
        lang,
        FAINT,
        i18n::pick_str(lang, "تاریخچه", "HISTORY"),
        rest,
    )
}

fn history_body<'a>(app: &'a CalculatorApp) -> Element<'a, Message> {
    let lang = app.lang;
    if app.history.is_empty() {
        return column![
            fill_math(lang, tight_math_text("\u{2211}", 38.0, SURFACE_3)),
            Space::new(Length::Shrink, Length::Fixed(4.0)),
            fill(
                lang,
                prose(
                    lang,
                    rtl_marked(lang, i18n::pick_str(lang, "هنوز چیزی محاسبه نشده", "Nothing calculated yet")),
                )
                .size(12.5)
                .color(DIM),
            ),
            fill(
                lang,
                prose(
                    lang,
                    rtl_marked(lang, i18n::pick_str(
                        lang,
                        "معادله‌ات را بنویس تا پاسخ و مرحله‌هایش اینجا بماند.",
                        "Type an equation and its answer and steps will stay here.",
                    )),
                )
                .size(11.5)
                .line_height(1.5)
                .color(FAINT),
            ),
        ]
        .spacing(4)
        .width(Length::Fill)
        .padding([14, 2])
        .into();
    }

    let mut list = column![].spacing(4).width(Length::Fill);
    for item in &app.history {
        let item_accent = item.mode.accent();
        let active = item.mode == app.mode && item.input == app.input.trim();

        let badge = container(tight_math(item.mode.glyph(), 10.5, item_accent))
            .padding([3, 6])
            .style(move |_| BoxStyle {
                background: Some(Background::Color(item.mode.accent_deep())),
                border: Border {
                    color: item.mode.accent_border(),
                    width: 1.0,
                    radius: Radius::from(7.0),
                },
                ..BoxStyle::default()
            });

        let entry = column![
            dir_row(
                lang,
                vec![
                    badge.into(),
                    fill_math(
                        lang,
                        math(mathfmt::pretty(&item.input))
                            .size(12.5)
                            .color(if active { TEXT } else { DIM }),
                    ),
                ],
            )
            .spacing(7)
            .align_y(Alignment::Center),
            fill_math(
                lang,
                math(mathfmt::pretty(&item.summary))
                    .size(13.5)
                    .color(if item.solved { ANSWER } else { AMBER }),
            ),
        ]
        .spacing(5)
        .width(Length::Fill);

        list = list.push(
            button(entry)
                .padding([11, 10])
                .width(Length::Fill)
                .style(history_button(item_accent, active))
                .on_press(Message::LoadHistory(item.input.clone(), item.mode)),
        );
    }
    list.into()
}

/// Phone header: brand, a button that opens history and the language switch.
pub(super) fn compact_header<'a>(app: &CalculatorApp) -> Element<'a, Message> {
    let lang = app.lang;
    let history_label = if app.history.is_empty() {
        i18n::pick(lang, "تاریخچه", "History")
    } else {
        i18n::pick(
            lang,
            format!("تاریخچه {}", app.history.len()),
            format!("History {}", app.history.len()),
        )
    };
    let history_button = button(tight_ui_bold(lang, &history_label, 11.5, DIM))
        .padding([11, 13])
        .style(ghost_button)
        .on_press(Message::ToggleHistory);

    let language_toggle = button(tight_ui_bold(
        lang,
        i18n::pick_str(lang, "English", "فارسی"),
        11.5,
        DIM,
    ))
    .padding([11, 13])
    .style(ghost_button)
    .on_press(Message::ToggleLang);

    dir_row(
        lang,
        vec![
            brand(app, true),
            history_button.into(),
            language_toggle.into(),
        ],
    )
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// Phone top bar: a full-width mode switch and the steps toggle.
pub(super) fn compact_top_bar<'a>(app: &'a CalculatorApp) -> Element<'a, Message> {
    let lang = app.lang;
    let accent = app.mode.accent();
    let steps_on = app.show_steps;
    let steps_toggle = button(
        compact_row(
            lang,
            vec![
                dot(if steps_on { accent } else { FAINT }, 6.0),
                tight_ui_bold(
                    lang,
                    i18n::pick_str(lang, "مرحله‌ها", "Steps"),
                    11.5,
                    if steps_on { TEXT } else { DIM },
                ),
            ],
        )
        .spacing(7),
    )
    .padding([10, 12])
    .style(move |theme, status| {
        if steps_on {
            chip_active(accent)(theme, status)
        } else {
            chip_button(theme, status)
        }
    })
    .on_press(Message::ToggleSteps(!app.show_steps));

    dir_row(lang, vec![mode_switch(app, true), steps_toggle.into()])
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// Phone layout: the history rail as a full screen with a back button.
pub(super) fn compact_history<'a>(app: &'a CalculatorApp) -> Element<'a, Message> {
    let lang = app.lang;
    let arrow = if lang.is_rtl() { "\u{2192}" } else { "\u{2190}" };
    let back = button(
        compact_row(
            lang,
            vec![
                tight_math(arrow, 15.0, TEXT),
                tight_ui_bold(lang, i18n::pick_str(lang, "بازگشت", "Back"), 12.5, TEXT),
            ],
        )
        .spacing(6),
    )
    .padding([10, 12])
    .style(ghost_button)
    .on_press(Message::ToggleHistory);

    let mut header_rest: Vec<Element<'a, Message>> = Vec::new();
    if !app.history.is_empty() {
        header_rest.push(count_badge(lang, &app.history.len().to_string()));
        header_rest.push(Space::new(Length::Fill, Length::Shrink).into());
        header_rest.push(clear_history_button(app));
    }
    let title = section_header(
        lang,
        FAINT,
        i18n::pick_str(lang, "تاریخچه", "HISTORY"),
        header_rest,
    );
    let top = dir_row(lang, vec![back.into(), title])
        .spacing(10)
        .align_y(Alignment::Center);

    let body = scrollable(
        container(history_body(app)).padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 8.0,
            left: 0.0,
        }),
    )
    .height(Length::Fill)
    .style(scroll_style);

    container(
        column![top, divider(), body]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .padding(Padding {
        top: 14.0,
        right: 10.0,
        bottom: 14.0,
        left: 16.0,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

pub(super) fn sidebar(app: &CalculatorApp) -> Element<'_, Message> {
    let lang = app.lang;
    let tip = container(
        column![
            dir_row(
                lang,
                vec![
                    dot(ACCENT, 5.0),
                    tight_ui_bold(
                        lang,
                        i18n::pick_str(lang, "میان‌بر", "SHORTCUT"),
                        10.0,
                        FAINT
                    ),
                ],
            )
            .spacing(6),
            fill(lang,
            prose(
                    lang,
                    rtl_marked(lang, i18n::pick_str(
                        lang,
                        "Enter را بزن تا حل شود؛ Esc ورودی را پاک می‌کند.",
                        "Press Enter to solve; Esc clears the input.",
                    )),
                )
                .size(11.5)
                .line_height(1.45)
                .color(FAINT),
            ),
        ]
        .spacing(5)
        .width(Length::Fill),
    )
    .padding([10, 11])
    .width(Length::Fill)
    .style(tray_box);

    let header_padding = Padding {
        top: 0.0,
        right: 10.0,
        bottom: 0.0,
        left: 0.0,
    };
    let content = column![
        brand(app, false),
        divider(),
        container(history_heading(app)).padding(header_padding),
        scrollable(container(history_body(app)).padding(Padding {
            top: 0.0,
            right: 6.0,
            bottom: 4.0,
            left: 0.0,
        }))
        .height(Length::Fill)
        .style(scroll_style),
        divider(),
        tip,
    ]
    .spacing(14)
    .width(Length::Fill);

    container(content)
        .width(272)
        .height(Length::Fill)
        .padding([22, 18])
        .style(sidebar_box)
        .into()
}

// ---------------------------------------------------------------- top bar ---

pub(super) fn top_bar(app: &CalculatorApp) -> Element<'_, Message> {
    let lang = app.lang;
    let accent = app.mode.accent();

    let steps_on = app.show_steps;
    let steps_toggle = button(
        compact_row(
            lang,
            vec![
                dot(if steps_on { accent } else { FAINT }, 6.0),
                tight_ui_bold(
                    lang,
                    i18n::pick_str(lang, "مرحله‌ها", "Steps"),
                    11.5,
                    if steps_on { TEXT } else { DIM },
                ),
            ],
        )
        .spacing(7),
    )
    .padding([8, 12])
    .style(move |theme, status| {
        if steps_on {
            chip_active(accent)(theme, status)
        } else {
            chip_button(theme, status)
        }
    })
    .on_press(Message::ToggleSteps(!app.show_steps));

    let language_toggle = button(tight_ui_bold(
        lang,
        i18n::pick_str(lang, "English", "فارسی"),
        11.5,
        DIM,
    ))
    .padding([8, 12])
    .style(ghost_button)
    .on_press(Message::ToggleLang);

    dir_row(
        lang,
        vec![
            mode_switch(app, false),
            Space::new(Length::Fill, Length::Shrink).into(),
            steps_toggle.into(),
            language_toggle.into(),
        ],
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn mode_switch(app: &CalculatorApp, wide: bool) -> Element<'_, Message> {
    let lang = app.lang;
    let tabs: Vec<Element<'_, Message>> = vec![
        mode_tab(lang, Mode::Solve, app.mode == Mode::Solve, wide),
        mode_tab(lang, Mode::Inverse, app.mode == Mode::Inverse, wide),
    ];
    let mut row = compact_row(lang, tabs).spacing(4);
    if wide {
        row = row.width(Length::Fill);
    }
    let mut track = container(row).padding(4).style(switch_track);
    if wide {
        track = track.width(Length::Fill);
    }
    track.into()
}

fn mode_tab<'a>(lang: Lang, mode: Mode, active: bool, wide: bool) -> Element<'a, Message> {
    let accent = mode.accent();
    let label_text = match mode {
        Mode::Solve => i18n::pick_str(lang, "حل معادله", "Solve"),
        Mode::Inverse => i18n::pick_str(lang, "وارون تابع", "Invert"),
    };
    let row = compact_row(
        lang,
        vec![
            tight_math(mode.glyph(), 14.0, if active { accent } else { FAINT }),
            tight_ui_bold(lang, label_text, 12.0, if active { TEXT } else { DIM }),
        ],
    )
    .spacing(6);

    // On phones each tab stretches to half the track so the whole control is
    // an easy touch target.
    let content: Element<'a, Message> = if wide {
        container(row)
            .width(Length::Fill)
            .center_x(Length::Fill)
            .into()
    } else {
        row.into()
    };

    let mut tab = button(content)
        .padding([if wide { 10.0 } else { 8.0 }, 14.0])
        .style(move |theme, status| tab_button(theme, status, active, accent))
        .on_press(Message::SetMode(mode));
    if wide {
        tab = tab.width(Length::Fill);
    }
    tab.into()
}

// -------------------------------------------------------------- input card ---

pub(super) fn input_card(app: &CalculatorApp, compact: bool) -> Element<'_, Message> {
    let lang = app.lang;
    let mode = app.mode;
    let accent = mode.accent();

    let label_text = match mode {
        Mode::Solve => i18n::pick_str(lang, "معادله یا عبارت", "EQUATION OR EXPRESSION"),
        Mode::Inverse => i18n::pick_str(lang, "تابع برای وارون‌کردن", "FUNCTION TO INVERT"),
    };
    let placeholder = match mode {
        Mode::Solve => i18n::pick_str(lang, "مثال: x^2 - 5x + 6 = 0", "e.g. x^2 - 5x + 6 = 0"),
        Mode::Inverse => i18n::pick_str(lang, "مثال: f(x) = 2x + 3", "e.g. f(x) = 2x + 3"),
    };
    let action = match mode {
        Mode::Solve => i18n::pick_str(lang, "حل کن", "Solve"),
        Mode::Inverse => i18n::pick_str(lang, "وارون کن", "Invert"),
    };
    let hint = if compact {
        match mode {
            Mode::Solve => i18n::pick_str(lang, "دکمهٔ حل کن را بزن", "tap Solve"),
            Mode::Inverse => i18n::pick_str(lang, "دکمهٔ وارون کن را بزن", "tap Invert"),
        }
    } else {
        match mode {
            Mode::Solve => i18n::pick_str(lang, "برای حل Enter را بزنید", "press Enter to solve"),
            Mode::Inverse => {
                i18n::pick_str(lang, "برای وارون‌کردن Enter را بزنید", "press Enter to invert")
            }
        }
    };

    let header_rest: Vec<Element<'_, Message>> = if compact {
        let keypad_on = app.show_keypad;
        let keypad_toggle = button(
            compact_row(
                lang,
                vec![
                    dot(if keypad_on { accent } else { FAINT }, 5.0),
                    tight_ui_bold(
                        lang,
                        i18n::pick_str(lang, "صفحه‌کلید", "Keypad"),
                        10.5,
                        if keypad_on { TEXT } else { DIM },
                    ),
                ],
            )
            .spacing(5),
        )
        .padding([8, 11])
        .style(move |theme, status| {
            if keypad_on {
                chip_active(accent)(theme, status)
            } else {
                chip_button(theme, status)
            }
        })
        .on_press(Message::ToggleKeypad);
        vec![
            Space::new(Length::Fill, Length::Shrink).into(),
            keypad_toggle.into(),
        ]
    } else {
        vec![
            Space::new(Length::Fill, Length::Shrink).into(),
            pill(lang, "Enter", DIM, TRAY, BORDER_SOFT),
        ]
    };
    let header = section_header(lang, accent, label_text, header_rest);

    // The input uses Vazirmatn for consistent Persian/Latin rendering.
    // Persian UI is RTL, so align the editor to the right in Persian mode.
    let mut editor = text_input(placeholder, &app.input)
        .id(EDITOR_ID)
        .on_input(Message::InputChanged)
        .on_submit(Message::Solve)
        .padding(if compact { [14, 12] } else { [14, 16] })
        .size(if compact { 20 } else { 22 })
        .font(PERSIAN_FONT)
        .style(input_box(accent))
        .width(Length::Fill);
    editor = if lang.is_rtl() {
        editor.align_x(Horizontal::Right)
    } else {
        editor.align_x(Horizontal::Left)
    };

    let prompt = container(tight_math(mode.glyph(), 17.0, accent))
        .padding(if compact { [10, 10] } else { [14, 12] })
        .style(glyph_tile(
            accent,
            mode.accent_border(),
            if compact { 38.0 } else { 40.0 },
        ));

    let editor_row = dir_row(lang, vec![prompt.into(), editor.into()])
        .spacing(if compact { 8 } else { 10 })
        .align_y(Alignment::Center);

    let keys_area: Option<Element<'_, Message>> = if compact {
        if app.show_keypad {
            Some(keypad(lang, mode, accent))
        } else {
            None
        }
    } else {
        let mut row_one: Vec<(&'static str, &'static str)> = Vec::new();
        if mode == Mode::Inverse {
            row_one.push(("f(x)", "f(x) = "));
        } else {
            row_one.push(("x", "x"));
            row_one.push(("y", "y"));
        }
        row_one.extend([
            ("x\u{00b2}", "^2"),
            ("x\u{00b3}", "^3"),
            ("\u{221a}", "sqrt("),
            ("(", "("),
            (")", ")"),
        ]);
        let row_two: [(&'static str, &'static str); 5] = [
            ("=", "="),
            ("+", "+"),
            ("\u{2212}", "-"),
            ("\u{00d7}", "*"),
            ("\u{00f7}", "/"),
        ];

        let keys = |tokens: &[(&'static str, &'static str)]| -> Vec<Element<'_, Message>> {
            tokens
                .iter()
                .map(|(display, inserted)| {
                    button(tight_math(display, 15.5, TEXT))
                        .padding([6, 11])
                        .style(key_button(accent))
                        .on_press(Message::Insert(inserted))
                        .into()
                })
                .collect()
        };

        Some(
            container(
                column![
                    dir_row(
                        lang,
                        vec![tight_ui_bold(
                            lang,
                            i18n::pick_str(lang, "درج سریع", "QUICK INSERT"),
                            10.0,
                            FAINT,
                        )],
                    ),
                    chip_row(lang, keys(&row_one)).spacing(6),
                    chip_row(lang, keys(&row_two)).spacing(6),
                ]
                .spacing(7)
                .width(Length::Fill),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(tray_box)
            .into(),
        )
    };

    let primary_row = compact_row(
        lang,
        vec![
            tight_ui_bold(lang, action, 14.0, BG),
            tight_math("\u{21b5}", 14.0, BG),
        ],
    )
    .spacing(7);
    let primary_content: Element<'_, Message> = if compact {
        container(primary_row)
            .width(Length::Fill)
            .center_x(Length::Fill)
            .into()
    } else {
        primary_row.into()
    };
    let mut primary = button(primary_content)
        .padding(if compact { [14.0, 22.0] } else { [12.0, 22.0] })
        .style(primary_button(accent))
        .on_press(Message::Solve);
    if compact {
        primary = primary.width(Length::Fill);
    }

    let clear_button = button(tight_ui_bold(
        lang,
        i18n::pick_str(lang, "پاک کردن", "Clear"),
        13.0,
        DIM,
    ))
    .padding(if compact { [11.0, 16.0] } else { [12.0, 18.0] })
    .style(ghost_button)
    .on_press(Message::Clear);

    let controls: Element<'_, Message> = if compact {
        column![
            primary,
            dir_row(
                lang,
                vec![
                    clear_button.into(),
                    Space::new(Length::Fill, Length::Shrink).into(),
                    fill(lang, ui(lang, rtl_marked(lang, hint)).size(11).color(FAINT)),
                ],
            )
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Length::Fill)
        .into()
    } else {
        dir_row(
            lang,
            vec![
                primary.into(),
                clear_button.into(),
                Space::new(Length::Fill, Length::Shrink).into(),
                fill(lang, ui(lang, rtl_marked(lang, hint)).size(11).color(FAINT)),
            ],
        )
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    };

    let mut card = column![header, editor_row];
    if let Some(keys_area) = keys_area {
        card = card.push(keys_area);
    }
    card = card.push(controls);

    container(
        card.spacing(if compact { 12 } else { 14 })
            .width(Length::Fill),
    )
    .padding(if compact { 14 } else { 20 })
    .width(Length::Fill)
    .style(input_card_box)
    .into()
}

/// Touch keypad for phones: digits, operators and the most common algebra
/// tokens, so an equation can be typed without the system keyboard.
fn keypad<'a>(lang: Lang, mode: Mode, accent: Color) -> Element<'a, Message> {
    const BACKSPACE: &str = "\u{0}";
    const ROWS: [[(&str, &str); 5]; 5] = [
        [
            ("7", "7"),
            ("8", "8"),
            ("9", "9"),
            ("\u{00f7}", "/"),
            ("\u{232b}", BACKSPACE),
        ],
        [
            ("4", "4"),
            ("5", "5"),
            ("6", "6"),
            ("\u{00d7}", "*"),
            ("(", "("),
        ],
        [
            ("1", "1"),
            ("2", "2"),
            ("3", "3"),
            ("\u{2212}", "-"),
            (")", ")"),
        ],
        [
            ("0", "0"),
            (".", "."),
            ("+", "+"),
            ("=", "="),
            ("\u{221a}", "sqrt("),
        ],
        [
            ("x", "x"),
            ("y", "y"),
            ("x\u{00b2}", "^2"),
            ("x\u{00b3}", "^3"),
            ("^", "^"),
        ],
    ];

    let mut grid = column![].spacing(7).width(Length::Fill);
    for row in ROWS {
        let mut keys: Vec<Element<'a, Message>> = Vec::with_capacity(5);
        for (display, token) in row {
            let label = container(tight_math(display, 15.5, TEXT))
                .width(Length::Fill)
                .center_x(Length::Fill);
            let mut key = button(label)
                .padding([13, 4])
                .width(Length::Fill)
                .style(key_button(accent));
            key = if token == BACKSPACE {
                key.on_press(Message::Backspace)
            } else {
                key.on_press(Message::Insert(token))
            };
            keys.push(key.into());
        }
        grid = grid.push(Row::with_children(keys).spacing(6).width(Length::Fill));
    }

    if mode == Mode::Inverse {
        let label = container(tight_math("f(x) =", 15.5, TEXT))
            .width(Length::Fill)
            .center_x(Length::Fill);
        grid = grid.push(
            button(label)
                .padding([13, 4])
                .width(Length::Fill)
                .style(key_button(accent))
                .on_press(Message::Insert("f(x) = ")),
        );
    }

    container(
        column![
            dir_row(
                lang,
                vec![tight_ui_bold(
                    lang,
                    i18n::pick_str(lang, "صفحه‌کلید", "KEYPAD"),
                    10.0,
                    FAINT,
                )],
            ),
            grid,
        ]
        .spacing(7)
        .width(Length::Fill),
    )
    .padding([10, 8])
    .width(Length::Fill)
    .style(tray_box)
    .into()
}

// ---------------------------------------------------------------- examples ---

pub(super) fn examples_block(app: &CalculatorApp, compact: bool) -> Element<'_, Message> {
    let lang = app.lang;
    let accent = app.mode.accent();
    let rows: &[&[&'static str]] = match app.mode {
        Mode::Solve => &[
            &[
                "2x + 3 = 11",
                "x^2 - 5x + 6 = 0",
                "x^3 - 6x^2 + 11x - 6 = 0",
            ],
            &["x^4 + 4 = 0", "x^5 - x + 1 = 0", "sqrt(x + 3) = x - 3"],
            &["(2x + 1)/(x - 3) = 4", "x + y = 5; x - y = 1"],
        ],
        Mode::Inverse => &[
            &[
                "f(x) = 2x + 3",
                "f(x) = x^2 - 5x + 6",
                "f(x) = (2x + 1)/(x - 3)",
            ],
            &["f(x) = sqrt(x + 3)", "f(x) = x^3 + 1", "f(x) = 1/x^2"],
            &["f(x) = 2/(x + 1)^3 - 4", "f(x) = (x^2 + 1)/x"],
        ],
    };

    let heading = if compact {
        let expanded = app.show_examples;
        let toggle_label = if expanded {
            i18n::pick_str(lang, "بستن", "Hide")
        } else {
            i18n::pick_str(lang, "نمایش", "Show")
        };
        let toggle = button(tight_ui_bold(
            lang,
            toggle_label,
            11.0,
            if expanded { TEXT } else { DIM },
        ))
        .padding([7, 11])
        .style(move |theme, status| {
            if expanded {
                chip_active(accent)(theme, status)
            } else {
                chip_button(theme, status)
            }
        })
        .on_press(Message::ToggleExamples);
        section_header(
            lang,
            FAINT,
            i18n::pick_str(lang, "نمونه‌ها", "EXAMPLES"),
            vec![
                Space::new(Length::Fill, Length::Shrink).into(),
                toggle.into(),
            ],
        )
    } else {
        section_header(
            lang,
            FAINT,
            i18n::pick_str(lang, "نمونه‌ها", "EXAMPLES"),
            vec![fill(lang,
                ui(
                    lang,
                    rtl_marked(lang, i18n::pick_str(
                        lang,
                        "یکی را بزن تا فوری امتحانش کنی",
                        "tap one to try it right away",
                    )),
                )
                .size(11)
                .color(FAINT),
            )],
        )
    };

    if compact && !app.show_examples {
        return heading.into();
    }

    let mut rows_column = column![].spacing(if compact { 6 } else { 7 }).width(Length::Fill);
    if compact {
        // One full-width chip per row keeps long equations readable and gives
        // every example a comfortable touch target.
        for row in rows {
            for example in *row {
                let label = fill_math(
                    lang,
                    math(mathfmt::pretty(example))
                        .size(13.0)
                        .color(mix(TEXT, DIM, 0.25)),
                );
                rows_column = rows_column.push(
                    button(label)
                        .padding([10, 12])
                        .width(Length::Fill)
                        .style(key_button(accent))
                        .on_press(Message::LoadExample(example)),
                );
            }
        }
    } else {
        for row in rows {
            let chips: Vec<Element<'_, Message>> = row
                .iter()
                .map(|example| {
                    button(tight_math(&mathfmt::pretty(example), 12.5, mix(TEXT, DIM, 0.4)))
                        .padding([6, 11])
                        .style(key_button(accent))
                        .on_press(Message::LoadExample(example))
                        .into()
                })
                .collect();
            rows_column = rows_column.push(chip_row(lang, chips).spacing(6));
        }
    }

    let tray = container(rows_column)
        .padding(if compact { [10, 8] } else { [11, 12] })
        .width(Length::Fill)
        .style(tray_box);

    column![heading, tray].spacing(8).width(Length::Fill).into()
}

// ------------------------------------------------------------- answer card ---

pub(super) fn render_response<'a>(
    app: &'a CalculatorApp,
    response: &'a SolveResponse,
    show_steps: bool,
    plot: Option<&'a Plot>,
    plot_cache: &'a Cache,
    compact: bool,
) -> Element<'a, Message> {
    let lang = app.lang;
    let mode = app.mode;
    let accent = mode.accent();

    let input_label = match mode {
        Mode::Solve => i18n::pick_str(lang, "معادله", "EQUATION"),
        Mode::Inverse => i18n::pick_str(lang, "تابع", "FUNCTION"),
    };
    let answer_label = match mode {
        Mode::Solve => i18n::pick_str(lang, "پاسخ", "ANSWER"),
        Mode::Inverse => i18n::pick_str(lang, "تابع وارون", "INVERSE FUNCTION"),
    };

    let mut panel = column![
        section_header(
            lang,
            FAINT,
            input_label,
            vec![
                Space::new(Length::Fill, Length::Shrink).into(),
                status_chip(lang, response),
            ],
        ),
        fill_math(lang,
            math(mathfmt::pretty(&response.input))
                .size(18)
                .line_height(1.35)
                .color(DIM)
        ),
        divider(),
    ]
    .spacing(9)
    .width(Length::Fill);

    let mut answer_header: Vec<Element<'a, Message>> = vec![
        dot(ANSWER, 6.0),
        tight_ui_bold(lang, answer_label, 10.5, ANSWER),
    ];
    if mode == Mode::Inverse && response.status == Status::Solved {
        answer_header.push(pill(
            lang,
            &response.headline,
            ANSWER,
            ANSWER_DEEP,
            ANSWER_BORDER,
        ));
    } else if !response.category.is_empty() {
        answer_header.push(tag(lang, &response.category, FAINT, TRAY, BORDER_SOFT));
    }
    panel = panel.push(
        dir_row(lang, answer_header)
            .spacing(8)
            .align_y(Alignment::Center),
    );

    let assignments: Vec<&Assignment> = response
        .solutions
        .iter()
        .flat_map(|set| set.assignments.iter())
        .collect();

    if assignments.is_empty() {
        panel = panel.push(fill(lang,
            prose(lang, rtl_marked(lang, response.headline.as_str()))
                .size(24)
                .color(if response.ok { TEXT } else { AMBER }),
        ));
    } else {
        for assignment in assignments {
            panel = panel.push(answer_row(app, assignment, compact));
        }
    }

    // Inverse answers explain their domain and range; show those two facts as
    // tiles instead of one long sentence.
    let mut message_shown = false;
    if let Some(message) = &response.message {
        if mode == Mode::Inverse
            && let Some(parts) = split_inverse_message(message)
        {
            if let Some(note) = parts.note {
                panel = panel.push(fill(lang, prose(lang, rtl_marked(lang, note)).size(13).color(DIM)));
            }
            let mut tiles: Vec<Element<'a, Message>> = Vec::new();
            if let Some(domain) = parts.domain {
                tiles.push(stat_tile(
                    lang,
                    i18n::pick_str(lang, "دامنه", "DOMAIN"),
                    domain,
                ));
            }
            if let Some(range) = parts.range {
                tiles.push(stat_tile(lang, i18n::pick_str(lang, "برد", "RANGE"), range));
            }
            if !tiles.is_empty() {
                let tiled: Element<'a, Message> = if compact {
                    Column::with_children(tiles)
                        .spacing(10)
                        .width(Length::Fill)
                        .into()
                } else {
                    dir_row(lang, tiles).spacing(10).into()
                };
                panel = panel.push(tiled);
            }
            message_shown = true;
        }
        if !message_shown {
            panel = panel.push(fill(lang, prose(lang, rtl_marked(lang, message.as_str())).size(13).color(DIM)));
        }
    }

    if let Some(hint) = &response.hint {
        panel = panel.push(
            dir_row(
                lang,
                vec![
                    dot(ACCENT, 5.0),
                    fill(lang, prose(lang, rtl_marked(lang, hint.as_str())).size(12.5).color(FAINT)),
                ],
            )
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    for warning in &response.warnings {
        panel = panel.push(
            container(
                dir_row(
                    lang,
                    vec![
                        container(tight_math("!", 11.0, AMBER))
                            .padding([1, 5])
                            .style(notice_box(AMBER, AMBER_DEEP))
                            .into(),
                        fill(lang, prose(lang, rtl_marked(lang, warning.as_str())).size(12.5).color(AMBER)),
                    ],
                )
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .padding([8, 10])
            .width(Length::Fill)
            .style(notice_box(AMBER, AMBER_DEEP)),
        );
    }

    let card = container(panel.spacing(10))
        .padding(if compact { 16 } else { 22 })
        .width(Length::Fill)
        .style(answer_box(mode.accent_border(), accent));

    let mut stack = column![card].spacing(if compact { 14 } else { 18 }).width(Length::Fill);
    if show_steps && (!response.steps.is_empty() || plot.is_some()) {
        stack = stack.push(steps_panel(lang, mode, response, plot, plot_cache, compact));
    }
    stack.into()
}

fn answer_row<'a>(
    app: &CalculatorApp,
    assignment: &'a Assignment,
    compact: bool,
) -> Element<'a, Message> {
    let lang = app.lang;
    let value = mathfmt::pretty(&assignment.plain);
    let display = if assignment.variable.is_empty() {
        value
    } else {
        format!("{} = {}", mathfmt::pretty(&assignment.variable), value)
    };

    let mut tags: Vec<Element<'a, Message>> = Vec::new();
    if let Some(multiplicity) = assignment.multiplicity {
        tags.push(tag(
            lang,
            &i18n::pick(
                lang,
                format!("تکرار {multiplicity} بار"),
                format!("multiplicity {multiplicity}"),
            ),
            FAINT,
            TRAY,
            BORDER_SOFT,
        ));
    }
    if assignment.approximate {
        tags.push(tag(
            lang,
            i18n::pick_str(lang, "مقدار تقریبی", "approximate"),
            AMBER,
            AMBER_DEEP,
            AMBER_BORDER,
        ));
    }
    if assignment.complex {
        tags.push(tag(
            lang,
            i18n::pick_str(lang, "ریشهٔ مختلط", "complex root"),
            FAINT,
            TRAY,
            BORDER_SOFT,
        ));
    }

    let mut details = column![].spacing(6).width(Length::Fill);
    if !assignment.approx.is_empty() {
        details = details.push(fill(lang,
            ui(
                lang,
                rtl_marked(lang, format!(
                    "\u{2248} {}",
                    assignment
                        .approx
                        .iter()
                        .map(|approx| mathfmt::pretty(approx))
                        .collect::<Vec<_>>()
                        .join(",  ")
                )),
            )
            .size(13.5)
            .color(DIM),
        ));
    }
    if !tags.is_empty() {
        details = details.push(chip_row(lang, tags).spacing(6));
    }

    let block = column![
        fill_math(lang,
            math(display.clone())
                .size(if compact { 27 } else { 32 })
                .line_height(1.2)
                .color(ANSWER)
        ),
        details,
    ]
    .spacing(4)
    .width(Length::Fill);

    let copied = app.copied.as_deref() == Some(display.as_str());
    let copy_label = if copied {
        i18n::pick_str(lang, "کپی شد", "copied")
    } else {
        i18n::pick_str(lang, "کپی", "copy")
    };
    let copy_content: Element<'a, Message> = if copied {
        compact_row(
            lang,
            vec![
                tight_math("\u{2713}", 11.0, ANSWER),
                tight_ui_bold(lang, copy_label, 11.0, ANSWER),
            ],
        )
        .spacing(5)
        .into()
    } else {
        tight_ui(lang, copy_label, 11.0, FAINT)
    };

    dir_row(
        lang,
        vec![
            block.into(),
            button(copy_content)
                .padding(if compact { [11.0, 15.0] } else { [6.0, 11.0] })
                .style(ghost_button)
                .on_press(Message::Copy(display))
                .into(),
        ],
    )
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

/// The two facts split out of an inverse answer's message.
struct InverseMessageParts {
    /// Branch/vertex remarks that precede the domain and range.
    note: Option<String>,
    domain: Option<String>,
    range: Option<String>,
}

/// Split `"…note… Domain of the inverse: … · Range of the inverse: …"` into
/// its parts.  Returns `None` when the message is not an inverse summary.
fn split_inverse_message(message: &str) -> Option<InverseMessageParts> {
    const DOMAIN_MARKERS: [&str; 2] = ["Domain of the inverse: ", "دامنهٔ تابع وارون: "];
    const RANGE_MARKERS: [&str; 2] = ["Range of the inverse: ", "برد تابع وارون: "];

    let find = |markers: &[&str]| {
        markers
            .iter()
            .find_map(|marker| message.find(marker).map(|index| (index, marker.len())))
    };
    let (domain_start, domain_len) = find(&DOMAIN_MARKERS)?;
    let (range_start, range_len) = find(&RANGE_MARKERS)?;

    let first = domain_start.min(range_start);
    let note_text = message[..first].trim();
    let note = if note_text.is_empty() {
        None
    } else {
        Some(note_text.to_owned())
    };

    let (domain, range) = if domain_start < range_start {
        (
            message[domain_start + domain_len..range_start]
                .trim()
                .to_owned(),
            message[range_start + range_len..].trim().to_owned(),
        )
    } else {
        (
            message[domain_start + domain_len..].trim().to_owned(),
            message[range_start + range_len..domain_start]
                .trim()
                .to_owned(),
        )
    };

    Some(InverseMessageParts {
        note,
        domain: (!domain.is_empty()).then_some(domain),
        range: (!range.is_empty()).then_some(range),
    })
}

fn stat_tile<'a>(lang: Lang, title: &'static str, value: String) -> Element<'a, Message> {
    container(
        column![
            dir_row(
                lang,
                vec![
                    dot(ANSWER, 5.0),
                    tight_ui_bold(lang, title, 10.0, FAINT),
                ],
            )
            .spacing(6),
            fill_math(lang,
            math(mathfmt::pretty(&value))
                    .size(16)
                    .line_height(1.3)
                    .color(TEXT)
            ),
        ]
        .spacing(5)
        .width(Length::Fill),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(stat_box)
    .into()
}

fn steps_panel<'a>(
    lang: Lang,
    mode: Mode,
    response: &'a SolveResponse,
    plot: Option<&'a Plot>,
    plot_cache: &'a Cache,
    compact: bool,
) -> Element<'a, Message> {
    let accent = mode.accent();
    let count = response.steps.len();
    let mut trailing: Vec<Element<'a, Message>> = Vec::new();
    if count > 0 {
        trailing.push(count_badge(lang, &count.to_string()));
    }
    let mut list = column![section_header(
        lang,
        accent,
        i18n::pick_str(lang, "مرحله‌های حل", "SOLUTION STEPS"),
        trailing,
    )]
    .spacing(10)
    .width(Length::Fill);

    if let Some(plot) = plot {
        list = list.push(plot_panel(lang, plot, compact, plot_cache));
    }

    for (index, step) in response.steps.iter().enumerate() {
        let title = mathfmt::pretty(&step.title);
        let title_el = if lang.is_rtl() && !has_rtl(&title) {
            fill_math(
                lang,
                prose(lang, title).size(13.5).color(TEXT),
            )
        } else {
            fill(
                lang,
                prose(lang, rtl_marked(lang, title)).size(13.5).color(TEXT),
            )
        };
        let mut entry = column![title_el].spacing(3).width(Length::Fill);

        if let Some(detail) = &step.detail
            && !detail.trim().is_empty()
        {
            let detail = mathfmt::pretty(detail);
            let detail_el = if lang.is_rtl() && !has_rtl(&detail) {
                fill_math(
                    lang,
                    prose(lang, detail)
                        .size(12.5)
                        .line_height(1.45)
                        .color(DIM),
                )
            } else {
                fill(
                    lang,
                    prose(lang, rtl_marked(lang, detail))
                        .size(12.5)
                        .line_height(1.45)
                        .color(DIM),
                )
            };
            entry = entry.push(detail_el);
        }

        let badge = container(tight_ui_bold(lang, &(index + 1).to_string(), 11.0, accent))
            .padding([4, 8])
            .style(step_badge(mode));

        // Wrap the text column in a filling container so the row reserves
        // space for the number badge before laying out the text.
        let entry: Element<'a, Message> = container(entry)
            .width(Length::Fill)
            .into();

        list = list.push(
            container(
                dir_row(lang, vec![badge.into(), entry])
                    .spacing(10)
                    .align_y(Alignment::Start),
            )
            .padding(if compact { [10, 10] } else { [10, 12] })
            .width(Length::Fill)
            .style(step_box),
        );
    }

    list.into()
}

// --------------------------------------------------------------- statuses ---

fn status_chip<'a>(lang: Lang, response: &SolveResponse) -> Element<'a, Message> {
    let (label_text, color, background, border) = match response.status {
        Status::Solved => {
            if response.approximate {
                (
                    i18n::pick_str(lang, "تقریبی", "approximate"),
                    AMBER,
                    AMBER_DEEP,
                    AMBER_BORDER,
                )
            } else {
                (
                    i18n::pick_str(lang, "حل شد", "solved"),
                    ANSWER,
                    ANSWER_DEEP,
                    ANSWER_BORDER,
                )
            }
        }
        Status::NoSolution | Status::Infinite => (
            i18n::pick_str(lang, "بدون جواب", "no solution"),
            AMBER,
            AMBER_DEEP,
            AMBER_BORDER,
        ),
        Status::Unsupported => (
            i18n::pick_str(lang, "پشتیبانی نمی‌شود", "unsupported"),
            AMBER,
            AMBER_DEEP,
            AMBER_BORDER,
        ),
        Status::Error => (
            i18n::pick_str(lang, "خطا", "error"),
            AMBER,
            AMBER_DEEP,
            AMBER_BORDER,
        ),
    };

    pill(lang, label_text, color, background, border)
}
