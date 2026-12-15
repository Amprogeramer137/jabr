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
use iced::widget::container::Style as BoxStyle;
use iced::widget::{Space, button, column, container, scrollable, text_input};
use iced::{Alignment, Background, Border, Element, Length, Padding};

pub(super) fn sidebar(app: &CalculatorApp) -> Element<'_, Message> {
    let lang = app.lang;
    let accent = app.mode.accent();

    // Brand block: a monogram tile plus the application name.
    let mark = container(tight_math("\u{2211}", 19.0, accent))
        .padding([7, 9])
        .style(move |_| BoxStyle {
            background: Some(Background::Color(app.mode.accent_deep())),
            border: Border {
                color: app.mode.accent_border(),
                width: 1.0,
                radius: Radius::from(12.0),
            },
            ..BoxStyle::default()
        });

    let brand = dir_row(
        lang,
        vec![
            mark.into(),
            column![
                fill(
                    prose(lang, i18n::pick_str(lang, "جبر", "Jabr"))
                        .size(17)
                        .color(TEXT),
                ),
                fill(
                    prose(
                        lang,
                        i18n::pick_str(
                            lang,
                            "حل‌کنندهٔ معادله و وارون تابع",
                            "Equation & inverse-function solver",
                        ),
                    )
                    .size(11)
                    .color(FAINT),
                ),
            ]
            .spacing(2)
            .width(Length::Fill)
            .into(),
        ],
    )
    .spacing(10)
    .align_y(Alignment::Center);

    let mut items = column![
        brand,
        divider(),
        dir_row(
            lang,
            vec![
                fill(label(lang, i18n::pick_str(lang, "تاریخچه", "HISTORY")).color(FAINT)),
                button(tight_ui(
                    lang,
                    i18n::pick_str(lang, "پاک کن", "clear"),
                    11.0,
                    FAINT
                ))
                .padding([4, 8])
                .style(ghost_button)
                .on_press(Message::ClearHistory)
                .into(),
            ],
        )
    ]
    .spacing(16)
    .width(Length::Fill);

    if app.history.is_empty() {
        items = items.push(fill(
            prose(
                lang,
                i18n::pick_str(
                    lang,
                    "محاسبه‌های تو اینجا می‌مانند.",
                    "Your calculations appear here.",
                ),
            )
            .size(12)
            .color(FAINT),
        ));
    }

    for item in &app.history {
        let item_accent = item.mode.accent();
        let badge = container(tight_math(item.mode.glyph(), 11.0, item_accent))
            .padding([2, 6])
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
                    fill(math(mathfmt::pretty(&item.input)).size(13).color(TEXT)),
                ],
            )
            .spacing(7)
            .align_y(Alignment::Center),
            fill(
                math(mathfmt::pretty(&item.summary))
                    .size(14)
                    .color(if item.solved { ANSWER } else { AMBER }),
            ),
        ]
        .spacing(5)
        .width(Length::Fill);

        items = items.push(
            button(entry)
                .padding([8, 10])
                .width(Length::Fill)
                .style(history_button)
                .on_press(Message::LoadHistory(item.input.clone(), item.mode)),
        );
    }

    let items = items.padding(Padding {
        top: 0.0,
        right: 10.0,
        bottom: 4.0,
        left: 0.0,
    });
    container(scrollable(items).height(Length::Fill).style(scroll_style))
        .width(262)
        .height(Length::Fill)
        .padding([24, 18])
        .style(sidebar_box)
        .into()
}

pub(super) fn top_bar(app: &CalculatorApp) -> Element<'_, Message> {
    let lang = app.lang;

    let steps_toggle = button(tight_ui(
        lang,
        i18n::pick_str(lang, "مرحله‌ها", "Steps"),
        12.0,
        if app.show_steps { ACCENT } else { FAINT },
    ))
    .padding([7, 12])
    .style(if app.show_steps {
        chip_active
    } else {
        chip_button
    })
    .on_press(Message::ToggleSteps(!app.show_steps));

    let language_toggle = button(tight_ui(
        lang,
        i18n::pick_str(lang, "English", "فارسی"),
        12.0,
        DIM,
    ))
    .padding([7, 12])
    .style(ghost_button)
    .on_press(Message::ToggleLang);

    dir_row(
        lang,
        vec![
            mode_switch(app),
            Space::new(Length::Fill, Length::Shrink).into(),
            steps_toggle.into(),
            language_toggle.into(),
        ],
    )
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn mode_switch(app: &CalculatorApp) -> Element<'_, Message> {
    let lang = app.lang;
    let tabs: Vec<Element<'_, Message>> = vec![
        mode_tab(lang, Mode::Solve, app.mode == Mode::Solve),
        mode_tab(lang, Mode::Inverse, app.mode == Mode::Inverse),
    ];
    let row = compact_row(lang, tabs).spacing(4);
    container(row).padding(4).style(switch_track).into()
}

fn mode_tab<'a>(lang: Lang, mode: Mode, active: bool) -> Element<'a, Message> {
    let accent = mode.accent();
    let label_text = match mode {
        Mode::Solve => i18n::pick_str(lang, "حل معادله", "Solve"),
        Mode::Inverse => i18n::pick_str(lang, "وارون تابع", "Invert"),
    };
    let content = compact_row(
        lang,
        vec![
            tight_math(mode.glyph(), 14.0, if active { accent } else { FAINT }),
            tight_ui(lang, label_text, 12.0, if active { TEXT } else { DIM }),
        ],
    )
    .spacing(6);

    button(content)
        .padding([7, 12])
        .style(move |theme, status| tab_button(theme, status, active, accent))
        .on_press(Message::SetMode(mode))
        .into()
}

pub(super) fn input_card(app: &CalculatorApp) -> Element<'_, Message> {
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
    let hint = match mode {
        Mode::Solve => i18n::pick_str(lang, "برای حل Enter را بزنید", "enter to solve"),
        Mode::Inverse => i18n::pick_str(lang, "برای وارون‌کردن Enter را بزنید", "enter to invert"),
    };

    // The input line is typeset in the same MATH face as the results, so the
    // equation keeps its mathematical shape while it is being typed.  It stays
    // left-aligned in both languages: equations are read left to right.
    let editor = text_input(placeholder, &app.input)
        .on_input(Message::InputChanged)
        .on_submit(Message::Solve)
        .padding([14, 16])
        .size(22)
        .font(MATH_FONT)
        .align_x(Horizontal::Left)
        .style(input_box(accent))
        .width(Length::Fill);

    let mut insert_items: Vec<Element<'_, Message>> = vec![tight_ui(
        lang,
        i18n::pick_str(lang, "درج", "INSERT"),
        11.0,
        FAINT,
    )];
    let mut tokens: Vec<(&'static str, &'static str)> = Vec::new();
    if mode == Mode::Inverse {
        tokens.push(("f(x)", "f(x) = "));
    }
    tokens.extend([
        ("x", "x"),
        ("x\u{00b2}", "^2"),
        ("x\u{00b3}", "^3"),
        ("\u{221a}", "sqrt("),
        ("(", "("),
        (")", ")"),
        ("=", "="),
        ("+", "+"),
        ("\u{2212}", "-"),
        ("\u{00d7}", "*"),
        ("\u{00f7}", "/"),
    ]);
    if mode == Mode::Solve {
        tokens.insert(1, ("y", "y"));
    }
    for (display, inserted) in tokens {
        insert_items.push(
            button(tight_math(display, 16.0, TEXT))
                .padding([4, 10])
                .style(chip_button)
                .on_press(Message::Insert(inserted))
                .into(),
        );
    }
    let quick_insert = chip_row(lang, insert_items).spacing(6);

    let controls = dir_row(
        lang,
        vec![
            button(tight_ui(lang, action, 14.0, BG))
                .padding([12, 24])
                .style(primary_button(accent))
                .on_press(Message::Solve)
                .into(),
            button(tight_ui(
                lang,
                i18n::pick_str(lang, "پاک کردن", "Clear"),
                14.0,
                DIM,
            ))
            .padding([12, 18])
            .style(ghost_button)
            .on_press(Message::Clear)
            .into(),
            Space::new(Length::Fill, Length::Shrink).into(),
            fill(ui(lang, hint).size(11).color(FAINT)),
        ],
    )
    .spacing(10)
    .align_y(Alignment::Center);

    let header = dir_row(
        lang,
        vec![dot(accent, 8.0), fill(label(lang, label_text).color(FAINT))],
    )
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![header, editor, quick_insert, controls]
            .spacing(12)
            .width(Length::Fill),
    )
    .padding(18)
    .width(Length::Fill)
    .style(input_card_box)
    .into()
}

pub(super) fn examples_block(app: &CalculatorApp) -> Element<'_, Message> {
    let lang = app.lang;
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

    let label_text = i18n::pick_str(lang, "نمونه‌ها", "EXAMPLES");
    let family = if lang.is_rtl() {
        "Vazirmatn"
    } else {
        "JetBrains Mono"
    };
    // Following rows are indented by the label width so the chips line up.
    let indent = crate::metrics::width(label_text, 11.0, family) + 12.0;

    let mut rows_column = column![].spacing(6).width(Length::Fill);
    for (index, row) in rows.iter().enumerate() {
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        if index == 0 {
            items.push(tight_ui(lang, label_text, 11.0, FAINT));
        } else {
            items.push(Space::new(Length::Fixed(indent), Length::Shrink).into());
        }
        items.extend(example_chips(row));
        rows_column = rows_column.push(chip_row(lang, items).spacing(6));
    }
    rows_column.into()
}

fn example_chips<'a>(examples: &[&'static str]) -> Vec<Element<'a, Message>> {
    examples
        .iter()
        .map(|example| {
            button(tight_math(&mathfmt::pretty(example), 12.5, DIM))
                .padding([5, 10])
                .style(chip_button)
                .on_press(Message::LoadExample(example))
                .into()
        })
        .collect()
}

pub(super) fn render_response<'a>(
    lang: Lang,
    mode: Mode,
    response: &'a SolveResponse,
    show_steps: bool,
    plot: Option<&'a Plot>,
) -> Element<'a, Message> {
    let input_label = match mode {
        Mode::Solve => i18n::pick_str(lang, "معادله", "EQUATION"),
        Mode::Inverse => i18n::pick_str(lang, "تابع", "FUNCTION"),
    };
    let answer_label = match mode {
        Mode::Solve => i18n::pick_str(lang, "پاسخ", "ANSWER"),
        Mode::Inverse => i18n::pick_str(lang, "تابع وارون", "INVERSE FUNCTION"),
    };

    let mut panel = column![
        dir_row(
            lang,
            vec![
                dot(mode.accent(), 8.0),
                fill(label(lang, input_label).color(FAINT)),
                status_chip(lang, response),
            ],
        )
        .spacing(8)
        .align_y(Alignment::Center),
        fill(
            math(mathfmt::pretty(&response.input))
                .size(26)
                .line_height(1.25)
                .color(TEXT)
        ),
    ]
    .spacing(10)
    .width(Length::Fill);

    panel = panel.push(divider());

    let badge: Element<'a, Message> = if mode == Mode::Inverse && response.status == Status::Solved
    {
        pill(lang, &response.headline, ANSWER, ANSWER_DEEP)
    } else if !response.category.is_empty() {
        tight_ui(lang, &response.category, 11.0, FAINT)
    } else {
        Space::new(Length::Shrink, Length::Shrink).into()
    };

    panel = panel.push(
        dir_row(
            lang,
            vec![
                dot(ANSWER, 8.0),
                fill(label(lang, answer_label).color(FAINT)),
                badge,
            ],
        )
        .spacing(8)
        .align_y(Alignment::Center),
    );

    let assignments: Vec<&Assignment> = response
        .solutions
        .iter()
        .flat_map(|set| set.assignments.iter())
        .collect();

    if assignments.is_empty() {
        panel = panel.push(fill(
            prose(lang, response.headline.clone())
                .size(24)
                .color(if response.ok { TEXT } else { AMBER }),
        ));
    } else {
        for assignment in assignments {
            panel = panel.push(answer_row(lang, assignment));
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
                panel = panel.push(fill(prose(lang, note).size(13.5).color(DIM)));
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
                panel = panel.push(dir_row(lang, tiles).spacing(10));
            }
            message_shown = true;
        }
        if !message_shown {
            panel = panel.push(fill(prose(lang, message.clone()).size(14).color(DIM)));
        }
    }

    if let Some(hint) = &response.hint {
        panel = panel.push(fill(prose(lang, hint.clone()).size(13).color(FAINT)));
    }
    for warning in &response.warnings {
        panel = panel.push(
            dir_row(
                lang,
                vec![
                    fill(prose(lang, warning.clone()).size(13).color(AMBER)),
                    tight_ui(lang, "!", 12.0, AMBER),
                ],
            )
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    let card = container(panel.spacing(9))
        .padding(22)
        .width(Length::Fill)
        .style(answer_box(mode.accent_border()));

    let mut stack = column![card].spacing(18).width(Length::Fill);
    if show_steps && (!response.steps.is_empty() || plot.is_some()) {
        stack = stack.push(steps_panel(lang, mode, response, plot));
    }
    stack.into()
}

fn answer_row<'a>(lang: Lang, assignment: &'a Assignment) -> Element<'a, Message> {
    let value = mathfmt::pretty(&assignment.plain);
    let display = if assignment.variable.is_empty() {
        value.clone()
    } else {
        format!("{} = {}", mathfmt::pretty(&assignment.variable), value)
    };

    let mut details = column![].spacing(6).width(Length::Fill);
    if !assignment.approx.is_empty() {
        details = details.push(fill(
            ui(
                lang,
                format!(
                    "\u{2248} {}",
                    assignment
                        .approx
                        .iter()
                        .map(|approx| mathfmt::pretty(approx))
                        .collect::<Vec<_>>()
                        .join(",  ")
                ),
            )
            .size(14)
            .color(DIM),
        ));
    }
    if let Some(multiplicity) = assignment.multiplicity {
        details = details.push(fill(
            ui(
                lang,
                i18n::pick(
                    lang,
                    format!("تکرار {multiplicity} بار"),
                    format!("multiplicity {multiplicity}"),
                ),
            )
            .size(12)
            .color(FAINT),
        ));
    }
    if assignment.approximate {
        details = details.push(fill(
            ui(lang, i18n::pick_str(lang, "مقدار تقریبی", "approximate"))
                .size(12)
                .color(AMBER),
        ));
    }
    if assignment.complex {
        details = details.push(fill(
            ui(lang, i18n::pick_str(lang, "ریشهٔ مختلط", "complex root"))
                .size(12)
                .color(FAINT),
        ));
    }

    let block = column![
        fill(
            math(display.clone())
                .size(33)
                .line_height(1.2)
                .color(ANSWER)
        ),
        details,
    ]
    .spacing(2)
    .width(Length::Fill);

    dir_row(
        lang,
        vec![
            block.into(),
            button(tight_ui(
                lang,
                i18n::pick_str(lang, "کپی", "copy"),
                11.0,
                FAINT,
            ))
            .padding([5, 10])
            .style(ghost_button)
            .on_press(Message::Copy(display))
            .into(),
        ],
    )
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
            fill(label(lang, title).color(FAINT)),
            fill(
                math(mathfmt::pretty(&value))
                    .size(17)
                    .line_height(1.25)
                    .color(TEXT)
            ),
        ]
        .spacing(4)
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
) -> Element<'a, Message> {
    let mut list = column![
        dir_row(
            lang,
            vec![
                dot(ACCENT, 8.0),
                fill(
                    label(lang, i18n::pick_str(lang, "مرحله‌های حل", "SOLUTION STEPS")).color(FAINT)
                ),
            ],
        )
        .spacing(8)
        .align_y(Alignment::Center)
    ]
    .spacing(10)
    .width(Length::Fill);

    if let Some(plot) = plot {
        list = list.push(plot_panel(lang, plot.clone()));
    }

    for (index, step) in response.steps.iter().enumerate() {
        let mut entry = column![fill(
            prose(lang, mathfmt::pretty(&step.title))
                .size(12.5)
                .color(TEXT)
        )]
        .spacing(3)
        .width(Length::Fill);

        if let Some(detail) = &step.detail
            && !detail.trim().is_empty()
        {
            entry = entry.push(fill(
                prose(lang, mathfmt::pretty(detail))
                    .size(13)
                    .line_height(1.35)
                    .color(DIM),
            ));
        }

        let badge = container(tight_ui(
            lang,
            &format!("{}", index + 1),
            10.0,
            mode.accent(),
        ))
        .padding([2, 6])
        .style(move |theme| step_badge(mode)(theme));

        list = list.push(
            container(
                dir_row(lang, vec![badge.into(), entry.into()])
                    .spacing(10)
                    .align_y(Alignment::Start),
            )
            .padding([8, 10])
            .width(Length::Fill)
            .style(step_box),
        );
    }

    list.into()
}

// --------------------------------------------------------------- statuses ---

fn status_chip<'a>(lang: Lang, response: &SolveResponse) -> Element<'a, Message> {
    let (label_text, color, background) = match response.status {
        Status::Solved => {
            if response.approximate {
                (
                    i18n::pick_str(lang, "تقریبی", "approximate"),
                    AMBER,
                    AMBER_DEEP,
                )
            } else {
                (i18n::pick_str(lang, "حل شد", "solved"), ANSWER, ANSWER_DEEP)
            }
        }
        Status::NoSolution | Status::Infinite => (
            i18n::pick_str(lang, "بدون جواب", "no solution"),
            AMBER,
            AMBER_DEEP,
        ),
        Status::Unsupported => (
            i18n::pick_str(lang, "پشتیبانی نمی‌شود", "unsupported"),
            AMBER,
            AMBER_DEEP,
        ),
        Status::Error => (i18n::pick_str(lang, "خطا", "error"), AMBER, AMBER_DEEP),
    };

    pill(lang, label_text, color, background)
}
