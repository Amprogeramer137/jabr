//! Persian-first native desktop interface implemented with Iced.
//!
//! # Design
//!
//! The window is split into a quiet history rail and a single work column.
//! Everything in the work column follows the same rhythm: a mode switch, the
//! input card, mode-specific examples, the answer card and finally the worked
//! steps with an optional graph.
//!
//! Two tools share the window:
//!
//! * **Solve equation** — equations, systems and constant expressions, drawn
//!   in the blue accent.
//! * **Invert function** — `f(x) = …`, `y = …`, `inverse(…)` or a bare
//!   expression, drawn in the mint accent.  The answer card presents `f⁻¹(x)`,
//!   its branches and its domain and range as separate tiles, and the graph
//!   shows the function together with its reflection across `y = x`.
//!
//! Typography is deliberate:
//!
//! * every equation, answer and mathematical fragment is set in the bundled
//!   STIX Two Math face (a real OpenType MATH font),
//! * all remaining text — labels, sentences, hints, buttons — uses Vazirmatn in
//!   Persian and Vazirmatn in English,
//! * `Shaping::Advanced` is requested everywhere, because iced's default
//!   shaping is "basic" and would draw Persian letters disconnected and in
//!   visual left-to-right order.
//!
//! Two layout rules keep the right-to-left interface honest, and every widget
//! below follows them:
//!
//! 1. **Every text has a definite width.**  Persian glyph runs are positioned
//!    from the right edge of the width they were shaped with, so a text whose
//!    shaped width differs from its laid out width slides sideways.  `fill(...)`
//!    gives prose and equations the full width of their container; `tight_ui`
//!    and `tight_math` give chips and badges a `Fixed` width measured with the
//!    same shaper and fonts iced uses.  Neither relies on `align_x`.
//!
//! 2. **Horizontal order is mirrored, not reversed by hand.**  `dir_row` takes
//!    its children in reading order and flips them for Persian, and `chip_row`
//!    additionally keeps a group of chips hugging the reading-start edge.

mod chart;
mod theme;
mod widgets;

use crate::i18n::Lang;
use crate::plot::{self, Plot};
use crate::solver::{self, SolveResponse, Status};
use iced::widget::canvas::Cache;
use iced::widget::{column, container, responsive, scrollable};
#[cfg(not(target_arch = "wasm32"))]
use iced::clipboard;
use iced::{Color, Element, Length, Padding, Task, Theme, application, font};
use std::sync::Arc;
use theme::*;
use widgets::{
    compact_header, compact_history, compact_top_bar, examples_block, input_card, render_response,
    sidebar, top_bar,
};

/// Below this width the history rail is replaced by an on-demand history
/// screen and the work column becomes a single phone-friendly stack.
const COMPACT_WIDTH: f32 = 900.0;

// ------------------------------------------------------------------- mode ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Solve,
    Inverse,
}

impl Mode {
    fn default_input(self) -> &'static str {
        match self {
            Mode::Solve => "x^2 - 5x + 6 = 0",
            Mode::Inverse => "f(x) = 2x + 3",
        }
    }

    /// Accent colour that marks everything belonging to this tool.
    fn accent(self) -> Color {
        match self {
            Mode::Solve => ACCENT,
            Mode::Inverse => ANSWER,
        }
    }

    fn accent_deep(self) -> Color {
        match self {
            Mode::Solve => ACCENT_DEEP,
            Mode::Inverse => ANSWER_DEEP,
        }
    }

    fn accent_border(self) -> Color {
        match self {
            Mode::Solve => ACCENT_BORDER,
            Mode::Inverse => ANSWER_BORDER,
        }
    }

    /// The glyph shown in the mode switch and in history badges.
    fn glyph(self) -> &'static str {
        match self {
            Mode::Solve => "=",
            Mode::Inverse => "\u{1d453}\u{207b}\u{00b9}",
        }
    }
}

// ------------------------------------------------------------------ state ---

#[derive(Clone)]
struct HistoryItem {
    input: String,
    summary: String,
    mode: Mode,
    solved: bool,
    lang: Lang,
    /// Solved response and graph are kept so revisiting an entry is instant.
    response: Arc<SolveResponse>,
    plot: Option<Arc<Plot>>,
}

struct CalculatorApp {
    mode: Mode,
    /// Text currently in the editor.
    input: String,
    /// Last input submitted in each mode, restored when switching back.
    solve_input: String,
    inverse_input: String,
    response: Option<Arc<SolveResponse>>,
    plot: Option<Arc<Plot>>,
    /// Cached geometry of the graph; cleared whenever the plot changes.
    plot_cache: Cache,
    history: Vec<HistoryItem>,
    show_steps: bool,
    /// Compact layout only: examples start collapsed to keep the answer close.
    show_examples: bool,
    /// Compact layout only: the touch keypad starts collapsed so the whole
    /// input card fits on screen and the answer is visible immediately.
    show_keypad: bool,
    lang: Lang,
    /// Display value of the last answer copied, so its button can confirm.
    copied: Option<String>,
    /// Compact layout only: the history rail is shown as a full screen.
    show_history: bool,
    captured: bool,
    frames: u32,
}

#[derive(Debug, Clone)]
enum Message {
    InputChanged(String),
    Solve,
    Clear,
    ClearHistory,
    ToggleSteps(bool),
    ToggleExamples,
    ToggleKeypad,
    ToggleLang,
    ToggleHistory,
    SetMode(Mode),
    LoadHistory(String, Mode),
    LoadExample(&'static str),
    Insert(&'static str),
    Backspace,
    Copy(String),
    FontLoaded,
    Hover,
    Capture,
    Captured(Option<iced::window::Screenshot>),
}

pub fn run(lang: Lang) -> iced::Result {
    let title = if lang.is_rtl() {
        "جبر — حل‌کنندهٔ معادله و وارون تابع"
    } else {
        "Jabr — Equation & Inverse Solver"
    };
    application(title, update, view)
        .theme(|_| Theme::Dark)
        .subscription(subscription)
        .window_size((
            1160.0,
            std::env::var("CALC_HEIGHT")
                .ok()
                .and_then(|value| value.parse::<f32>().ok())
                .unwrap_or(860.0),
        ))
        .run_with(move || {
            // `CALC_INPUT` and `CALC_MODE` are development aids for capturing
            // specific screens; an installed build normally starts with the
            // quadratic example in solve mode.
            let env_input = std::env::var("CALC_INPUT").ok();
            let force_inverse = std::env::var("CALC_MODE")
                .map(|value| value.eq_ignore_ascii_case("inverse"))
                .unwrap_or(false);
            let (mode, initial) = match env_input {
                Some(value) if force_inverse || solver::inverse::is_inverse_request(&value) => {
                    (Mode::Inverse, value)
                }
                Some(value) => (Mode::Solve, value),
                None if force_inverse => (Mode::Inverse, Mode::Inverse.default_input().to_owned()),
                None => (Mode::Solve, Mode::Solve.default_input().to_owned()),
            };

            let mut app = CalculatorApp {
                mode,
                solve_input: if mode == Mode::Solve {
                    initial.clone()
                } else {
                    Mode::Solve.default_input().to_owned()
                },
                inverse_input: if mode == Mode::Inverse {
                    initial.clone()
                } else {
                    Mode::Inverse.default_input().to_owned()
                },
                input: initial,
                show_steps: true,
                lang,
                copied: None,
                show_history: false,
                captured: false,
                frames: 0,
                response: None,
                plot: None,
                plot_cache: Cache::new(),
                history: Vec::new(),
                show_examples: false,
                show_keypad: false,
            };
            run_current(&mut app);
            (
                app,
                Task::batch([
                    font::load(MATH_FONT_DATA).map(|_| Message::FontLoaded),
                    font::load(PERSIAN_FONT_DATA).map(|_| Message::FontLoaded),
                    font::load(PERSIAN_BOLD_DATA).map(|_| Message::FontLoaded),
                    // Start ready to type, so the first keystroke lands in the editor.
                    iced::widget::text_input::focus(widgets::EDITOR_ID),
                ]),
            )
        })
}

fn update(app: &mut CalculatorApp, message: Message) -> Task<Message> {
    match message {
        Message::InputChanged(value) => {
            app.input = value;
            app.copied = None;
        }
        Message::Solve => {
            app.copied = None;
            // On phones the keypad is a temporary overlay: once the answer is
            // requested, fold it away so the result is visible immediately.
            app.show_keypad = false;
            run_current(app);
        }
        Message::Clear => {
            app.copied = None;
            app.input.clear();
            match app.mode {
                Mode::Solve => app.solve_input.clear(),
                Mode::Inverse => app.inverse_input.clear(),
            }
            app.response = None;
            app.plot = None;
            app.plot_cache.clear();
        }
        Message::ClearHistory => app.history.clear(),
        Message::ToggleSteps(value) => {
            app.show_steps = value;
            if value && app.plot.is_none() && app.response.is_some() {
                let input = app.input.trim().to_owned();
                if let Some(response) = app.response.clone() {
                    let plot = build_plot(&input, app.mode, &response, app.lang).map(Arc::new);
                    app.plot = plot.clone();
                    if let Some(item) = app
                        .history
                        .iter_mut()
                        .find(|item| item.input == input && item.mode == app.mode)
                    {
                        item.plot = plot;
                    }
                    app.plot_cache.clear();
                }
            }
        }
        Message::ToggleExamples => app.show_examples = !app.show_examples,
        Message::ToggleKeypad => app.show_keypad = !app.show_keypad,
        Message::ToggleHistory => app.show_history = !app.show_history,
        Message::ToggleLang => {
            app.lang = app.lang.other();
            app.copied = None;
            // Re-run so the worked solution switches language too.
            if !app.input.trim().is_empty() {
                run_current(app);
            }
        }
        Message::SetMode(mode) => switch_mode(app, mode),
        Message::LoadHistory(input, mode) => {
            app.copied = None;
            app.show_history = false;
            app.mode = mode;
            app.input = input;
            app.response = None;
            app.plot = None;
            // Reuse the cached result when it is already in the active
            // language; otherwise solve it again below.
            let cached = app
                .history
                .iter()
                .find(|item| {
                    item.input == app.input
                        && item.mode == mode
                        && item.lang == app.lang
                })
                .cloned();
            if let Some(item) = cached {
                app.response = Some(item.response.clone());
                let plot = if app.show_steps {
                    match item.plot {
                        Some(plot) => Some(plot),
                        None => {
                            let plot = build_plot(
                                &app.input,
                                mode,
                                &item.response,
                                app.lang,
                            )
                            .map(Arc::new);
                            if let Some(entry) = app
                                .history
                                .iter_mut()
                                .find(|entry| entry.input == item.input && entry.mode == mode)
                            {
                                entry.plot = plot.clone();
                            }
                            plot
                        }
                    }
                } else {
                    None
                };
                app.plot = plot;
                app.plot_cache.clear();
            } else {
                run_current(app);
            }
        }
        Message::LoadExample(input) => {
            app.copied = None;
            app.show_keypad = false;
            app.input = input.to_owned();
            run_current(app);
        }
        Message::Insert(token) => {
            app.copied = None;
            app.input.push_str(token);
        }
        Message::Backspace => {
            app.copied = None;
            app.input.pop();
        }
        Message::Copy(value) => {
            app.copied = Some(value.clone());
            #[cfg(target_arch = "wasm32")]
            {
                web::copy_to_clipboard(&value);
                return Task::none();
            }
            #[cfg(not(target_arch = "wasm32"))]
            return clipboard::write(value);
        }
        Message::FontLoaded => {}
        // The canvas keeps its own hover state; this message only asks for a
        // redraw so the crosshair follows the cursor.
        Message::Hover => {}
        Message::Capture => {
            app.frames += 1;
            if app.captured || app.frames < 140 {
                return Task::none();
            }
            app.captured = true;
            return iced::window::get_latest()
                .and_then(|id| iced::window::screenshot(id).map(Some))
                .map(Message::Captured);
        }
        Message::Captured(screenshot) => {
            if let Some(shot) = screenshot {
                let width = shot.size.width;
                let height = shot.size.height;
                let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();
                for pixel in shot.bytes.as_chunks::<4>().0 {
                    out.extend_from_slice(&pixel[..3]);
                }
                // `std::env::temp_dir()` is %TEMP% on Windows, /var/folders/… on
                // macOS and /tmp on Linux; never hard-code a POSIX path.
                let path = std::env::temp_dir().join("calc_shot.ppm");
                let _ = std::fs::write(path, out);
            }
        }
    }
    Task::none()
}

fn subscription(app: &CalculatorApp) -> iced::Subscription<Message> {
    // Esc clears the editor from anywhere in the window.
    let escape = iced::keyboard::on_key_press(|key, _modifiers| match key {
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => Some(Message::Clear),
        _ => None,
    });
    if app.captured || !capture_enabled() {
        escape
    } else {
        iced::Subscription::batch([
            escape,
            iced::window::frames().map(|_| Message::Capture),
        ])
    }
}

/// The frame-based screenshot dump is a development aid only. It stays off
/// unless `CALC_SHOT` is set, so an installed build never writes to `/tmp`.
fn capture_enabled() -> bool {
    std::env::var_os("CALC_SHOT").is_some()
}

/// Switch tool, remembering the draft that was typed in the previous mode.
fn switch_mode(app: &mut CalculatorApp, mode: Mode) {
    if app.mode == mode {
        return;
    }
    match app.mode {
        Mode::Solve => app.solve_input = app.input.clone(),
        Mode::Inverse => app.inverse_input = app.input.clone(),
    }
    app.mode = mode;
    app.copied = None;
    app.input = match mode {
        Mode::Solve => app.solve_input.clone(),
        Mode::Inverse => app.inverse_input.clone(),
    };
    app.response = None;
    app.plot = None;
    if !app.input.trim().is_empty() {
        run_current(app);
    } else {
        app.plot_cache.clear();
    }
}

/// Build the graph for a solved response, focusing on real roots when known.
fn build_plot(
    input: &str,
    mode: Mode,
    response: &SolveResponse,
    lang: Lang,
) -> Option<Plot> {
    if mode == Mode::Inverse || solver::inverse::is_inverse_request(input) {
        let has_inverse = response.status == Status::Solved;
        plot::build_inverse(input, has_inverse, lang)
    } else {
        // Real roots guide the viewport, so `log(x) = 5` is framed around 100000
        // instead of the default window.
        let hints: Vec<f64> = response
            .solutions
            .iter()
            .flat_map(|set| set.assignments.iter())
            .filter_map(|assignment| assignment.numeric)
            .collect();
        plot::build_with_hints(input, &hints, lang)
    }
}

/// Run the active tool on the current input, refresh history and the graph.
/// Results are cached per expression and mode so revisiting history or
/// switching tools does not solve or sample the graph again.
fn run_current(app: &mut CalculatorApp) {
    let input = app.input.trim().to_owned();
    if input.is_empty() {
        return;
    }
    let mode = app.mode;
    let lang = app.lang;

    let cached = app
        .history
        .iter()
        .find(|item| item.input == input && item.mode == mode && item.lang == lang)
        .cloned();

    let (response, plot) = if let Some(item) = cached {
        let plot = if app.show_steps {
            match item.plot {
                Some(plot) => Some(plot),
                None => build_plot(&input, mode, &item.response, lang).map(Arc::new),
            }
        } else {
            None
        };
        (item.response, plot)
    } else {
        let response = Arc::new(match mode {
            Mode::Solve => solver::solve(&input, lang),
            Mode::Inverse => solver::invert(&input, lang),
        });
        // Sampling curves is comparatively expensive; only do it when the
        // steps (which host the graph) are visible.
        let plot = if app.show_steps {
            build_plot(&input, mode, &response, lang).map(Arc::new)
        } else {
            None
        };
        (response, plot)
    };

    let summary = solution_summary(&response);
    let solved = response.status == Status::Solved;
    match mode {
        Mode::Solve => app.solve_input = input.clone(),
        Mode::Inverse => app.inverse_input = input.clone(),
    }
    app.history
        .retain(|item| item.input != input || item.mode != mode);
    app.history.insert(
        0,
        HistoryItem {
            input,
            summary,
            mode,
            solved,
            lang,
            response: response.clone(),
            plot: plot.clone(),
        },
    );
    app.history.truncate(20);
    // Keep graphs for the most recent entries only: each plot owns hundreds
    // of sampled points, and older entries can rebuild theirs in milliseconds
    // when reopened from history.
    for item in app.history.iter_mut().skip(4) {
        item.plot = None;
    }
    app.response = Some(response);
    app.plot = plot;
    app.plot_cache.clear();
}

// ------------------------------------------------------------------- view ---

fn view(app: &CalculatorApp) -> Element<'_, Message> {
    // The same state drives two layouts: the wide desktop window (history
    // rail beside the work column) and a compact stack for phones, narrow
    // browser windows and Android WebView.  `responsive` reports the real
    // available size, so no platform flag is needed.
    responsive(move |size| {
        let compact = size.width < COMPACT_WIDTH;
        if compact {
            compact_view(app)
        } else {
            desktop_view(app)
        }
    })
    .into()
}

fn desktop_view(app: &CalculatorApp) -> Element<'_, Message> {
    container(dir_row(app.lang, vec![sidebar(app), main_area(app)]).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(root_box)
        .into()
}

/// Phone layout: a small header, then either the history screen or the work
/// column with the same cards as the desktop view.
fn compact_view(app: &CalculatorApp) -> Element<'_, Message> {
    let content = if app.show_history {
        compact_history(app)
    } else {
        compact_main(app)
    };
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(root_box)
        .into()
}

fn compact_main(app: &CalculatorApp) -> Element<'_, Message> {
    // Header and mode controls stay fixed at the top so history, language
    // and steps are always one tap away, even while reading a long solution.
    let top = column![compact_header(app), compact_top_bar(app)]
        .spacing(10)
        .width(Length::Fill);

    let mut body = column![input_card(app, true)].spacing(14).width(Length::Fill);

    if let Some(response) = &app.response {
        body = body.push(render_response(
            app,
            response,
            app.show_steps,
            app.plot.as_deref(),
            &app.plot_cache,
            true,
        ));
    }

    // Examples live below the answer on phones: they help while choosing an
    // equation, but should never stand between solving and seeing the result.
    body = body.push(examples_block(app, true));

    // Keep a small inset for the scroll rail, like the desktop body.
    let body = body.padding(Padding {
        top: 0.0,
        right: 12.0,
        bottom: 20.0,
        left: 0.0,
    });
    let scroller = container(scrollable(body).height(Length::Fill).style(scroll_style))
        .padding(Padding {
            top: 8.0,
            right: 10.0,
            bottom: 8.0,
            left: 14.0,
        })
        .width(Length::Fill)
        .height(Length::Fill);

    column![
        container(top)
            .padding(Padding {
                top: 14.0,
                right: 10.0,
                bottom: 4.0,
                left: 14.0,
            })
            .width(Length::Fill),
        scroller,
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Development hook for desktop screenshots (`CALC_COMPACT=1`): hides the
/// chrome above the answer so the result, graph and steps fit in a short
/// window.  It has no effect on the compact layout or the web build.
fn compact_screenshot_mode() -> bool {
    cfg!(not(target_arch = "wasm32")) && std::env::var_os("CALC_COMPACT").is_some()
}

fn main_area(app: &CalculatorApp) -> Element<'_, Message> {
    let compact_chrome = compact_screenshot_mode();
    let mut body = if compact_chrome {
        column![].spacing(18).width(Length::Fill)
    } else {
        column![
            top_bar(app),
            input_card(app, false),
            examples_block(app, false),
        ]
        .spacing(18)
        .width(Length::Fill)
    };

    if let Some(response) = &app.response {
        body = body.push(render_response(
            app,
            response,
            app.show_steps,
            app.plot.as_deref(),
            &app.plot_cache,
            false,
        ));
    }

    // iced draws the scroll rail inside the scrollable bounds, over the
    // content, so the body keeps a small inset on that side.
    let body = body.padding(Padding {
        top: 0.0,
        right: 14.0,
        bottom: 8.0,
        left: 0.0,
    });
    container(scrollable(body).height(Length::Fill).style(scroll_style))
        .padding(Padding {
            top: 24.0,
            right: 20.0,
            bottom: 24.0,
            left: 28.0,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

// -------------------------------------------------------------- web bridge ---

#[cfg(target_arch = "wasm32")]
mod web {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        /// Defined in `web/index.html`; uses the Android native bridge when
        /// present and falls back to `navigator.clipboard` / `execCommand`.
        #[wasm_bindgen(js_name = "jabrCopy")]
        fn js_jabr_copy(value: &str);
    }

    pub fn copy_to_clipboard(value: &str) {
        js_jabr_copy(value);
    }
}

// ----------------------------------------------------------------- summary ---

fn solution_summary(response: &SolveResponse) -> String {
    let values: Vec<String> = response
        .solutions
        .iter()
        .flat_map(|set| set.assignments.iter())
        .map(|assignment| {
            if assignment.variable.is_empty() {
                assignment.plain.clone()
            } else {
                format!("{} = {}", assignment.variable, assignment.plain)
            }
        })
        .collect();
    if values.is_empty() {
        response.headline.clone()
    } else {
        values.join(",  ")
    }
}
