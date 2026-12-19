//! The graph card: axes, curves, the dashed `y = x` mirror line and legend.

use super::Message;
use super::theme::*;
use crate::i18n::{self, Lang};
use crate::plot::{CurveKind, Plot};
use iced::border::Radius;
use iced::widget::canvas::{
    self, Canvas, Frame, Geometry, LineDash, Path, Stroke, Text as CanvasText,
};
use iced::widget::{Row, column, container};
use iced::{Alignment, Element, Length, Point, Rectangle, Theme, mouse};

// ------------------------------------------------------------------- plot ---

pub(super) fn plot_panel<'a>(
    lang: Lang,
    plot: &'a Plot,
    compact: bool,
) -> Element<'a, Message> {
    let caption = fill(lang, prose(lang, rtl_marked(lang, plot.caption.as_str())).size(10).color(FAINT));

    // Inverse plots get a legend: function, inverse branch(es) and y = x.
    let legend: Option<Row<'a, Message>> = if plot.identity {
        let mut items: Vec<Element<'a, Message>> = vec![legend_item(
            lang,
            dot(ACCENT, 8.0),
            i18n::pick_str(lang, "تابع", "function"),
        )];
        if plot
            .curves
            .iter()
            .any(|curve| curve.kind == CurveKind::Inverse)
        {
            items.push(legend_item(
                lang,
                dot(ANSWER, 8.0),
                i18n::pick_str(lang, "وارون", "inverse"),
            ));
        }
        items.push(legend_item(lang, line_swatch(FAINT, 14.0, 2.0), "y = x"));
        Some(compact_row(lang, items).spacing(12))
    } else {
        None
    };

    let mut footer: Vec<Element<'a, Message>> = vec![caption];
    if let Some(legend) = legend {
        footer.push(legend.into());
    }

    container(
        column![
            Canvas::new(PlotCanvas { plot })
                .width(Length::Fill)
                .height(Length::Fixed(if compact { 196.0 } else { 232.0 })),
            dir_row(lang, footer).spacing(10).align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Length::Fill),
    )
    .padding(if compact { 8 } else { 10 })
    .width(Length::Fill)
    .style(plot_box)
    .into()
}

fn legend_item<'a>(
    lang: Lang,
    swatch: Element<'a, Message>,
    text_value: &'static str,
) -> Element<'a, Message> {
    compact_row(lang, vec![swatch, tight_ui(lang, text_value, 10.0, FAINT)])
        .spacing(5)
        .into()
}

/// Choose a "nice" grid step (1, 2 or 5 times a power of ten) so that the
/// window is divided into roughly `target` intervals.
fn nice_step(span: f64, target: f64) -> f64 {
    if !span.is_finite() || span <= 0.0 {
        return 1.0;
    }
    let raw = span / target;
    let magnitude = 10.0_f64.powf(raw.log10().floor());
    let normalized = raw / magnitude;
    let factor = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };
    factor * magnitude
}

/// Short label for a grid tick: `-2`, `0.5`, `1.5k`.
fn tick_label(value: f64, step: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let decimals = if step >= 1.0 {
        0
    } else {
        (-step.log10().floor()) as usize + 1
    };
    if value.abs() >= 10_000.0 {
        let scaled = value / 1000.0;
        return format!("{scaled:.0}k");
    }
    let text = format!("{value:.decimals$}");
    if decimals == 0 {
        return text;
    }
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A compact axes-and-curves drawing of the current equation or function.
struct PlotCanvas<'a> {
    plot: &'a Plot,
}

/// Cursor position while hovering, so the canvas can draw a readout.
type HoverState = Option<Point>;

impl<'a> canvas::Program<Message> for PlotCanvas<'a> {
    type State = HoverState;

    fn update(
        &self,
        state: &mut Self::State,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        if let canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) = event {
            let next = cursor.position_in(bounds);
            if next != *state {
                *state = next;
                return (canvas::event::Status::Captured, Some(Message::Hover));
            }
        }
        if let canvas::Event::Mouse(mouse::Event::CursorLeft) = event
            && state.is_some()
        {
            *state = None;
            return (canvas::event::Status::Captured, Some(Message::Hover));
        }
        (canvas::event::Status::Ignored, None)
    }

    fn draw(
        &self,
        state: &HoverState,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let left = 38.0_f64;
        let right = 16.0_f64;
        let top = 12.0_f64;
        let bottom = 22.0_f64;
        let width = (frame.width() as f64 - left - right).max(1.0);
        let height = (frame.height() as f64 - top - bottom).max(1.0);
        let plot = self.plot;

        let to_x = |value: f64| left + (value - plot.x_min) / (plot.x_max - plot.x_min) * width;
        let to_y =
            |value: f64| top + height - (value - plot.y_min) / (plot.y_max - plot.y_min) * height;
        let from_px = |px: f64, py: f64| {
            (
                plot.x_min + (px - left) / width * (plot.x_max - plot.x_min),
                plot.y_min + (top + height - py) / height * (plot.y_max - plot.y_min),
            )
        };

        // Rounded drawing area.
        frame.fill(
            &Path::rounded_rectangle(Point::new(0.0, 0.0), bounds.size(), Radius::from(10.0)),
            SURFACE_2,
        );

        // Grid steps are chosen per axis, so very wide or very tall windows keep
        // a readable number of lines.
        let x_step = nice_step(plot.x_max - plot.x_min, 8.0);
        let y_step = nice_step(plot.y_max - plot.y_min, 5.0);

        let grid = Path::new(|path| {
            let mut x = (plot.x_min / x_step).ceil() * x_step;
            while x <= plot.x_max + x_step * 1e-6 {
                let px = to_x(x) as f32;
                path.move_to(Point::new(px, top as f32));
                path.line_to(Point::new(px, (top + height) as f32));
                x += x_step;
            }
            let mut y = (plot.y_min / y_step).ceil() * y_step;
            while y <= plot.y_max + y_step * 1e-6 {
                let py = to_y(y) as f32;
                path.move_to(Point::new(left as f32, py));
                path.line_to(Point::new((left + width) as f32, py));
                y += y_step;
            }
        });
        frame.stroke(
            &grid,
            Stroke::default().with_color(BORDER_SOFT).with_width(1.0),
        );

        // Tick labels: x along the bottom edge, y along the left edge.
        let axis_y = to_y(0.0).clamp(top, top + height);
        let mut x = (plot.x_min / x_step).ceil() * x_step;
        while x <= plot.x_max + x_step * 1e-6 {
            if x.abs() > x_step * 1e-6 {
                let label = tick_label(x, x_step);
                let approx_width = label.len() as f64 * 4.6;
                let px = (to_x(x) - approx_width / 2.0).clamp(2.0, left + width - approx_width);
                frame.fill_text(CanvasText {
                    content: label,
                    position: Point::new(px as f32, (top + height + 4.0) as f32),
                    color: FAINT,
                    size: 8.5.into(),
                    font: MONO_FONT,
                    ..CanvasText::default()
                });
            }
            x += x_step;
        }
        let mut y = (plot.y_min / y_step).ceil() * y_step;
        while y <= plot.y_max + y_step * 1e-6 {
            if y.abs() > y_step * 1e-6 {
                let label = tick_label(y, y_step);
                let approx_width = label.len() as f64 * 4.6;
                let py = to_y(y).clamp(top + 2.0, top + height - 9.0);
                frame.fill_text(CanvasText {
                    content: label,
                    position: Point::new((left - 4.0 - approx_width).max(2.0) as f32, py as f32),
                    color: FAINT,
                    size: 8.5.into(),
                    font: MONO_FONT,
                    ..CanvasText::default()
                });
            }
            y += y_step;
        }

        // The mirror line y = x, dashed, for inverse plots.
        if plot.identity {
            let from = plot.x_min.max(plot.y_min);
            let to = plot.x_max.min(plot.y_max);
            if from < to {
                let line = Path::line(
                    Point::new(to_x(from) as f32, to_y(from) as f32),
                    Point::new(to_x(to) as f32, to_y(to) as f32),
                );
                let dashed = Stroke {
                    line_dash: LineDash {
                        segments: &[6.0, 5.0],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(FAINT).with_width(1.2)
                };
                frame.stroke(&line, dashed);
            }
        }

        // Axes through the origin, when it is inside the window.
        if plot.y_min <= 0.0 && plot.y_max >= 0.0 {
            let axis = Path::line(
                Point::new(left as f32, axis_y as f32),
                Point::new((left + width) as f32, axis_y as f32),
            );
            frame.stroke(&axis, Stroke::default().with_color(DIM).with_width(1.2));
        }
        if plot.x_min <= 0.0 && plot.x_max >= 0.0 {
            let axis = Path::line(
                Point::new(to_x(0.0) as f32, top as f32),
                Point::new(to_x(0.0) as f32, (top + height) as f32),
            );
            frame.stroke(&axis, Stroke::default().with_color(DIM).with_width(1.2));
        }

        // Each curve is one path; discontinuities and asymptote jumps simply
        // start a new segment instead of drawing a vertical line.
        for curve in &plot.curves {
            let color = match curve.kind {
                CurveKind::Main => ACCENT,
                CurveKind::Other => AMBER,
                CurveKind::Inverse => ANSWER,
            };
            let path = Path::new(|builder| {
                let mut drawing = false;
                let mut last: Option<(f64, f64)> = None;
                for (index, (x, y)) in curve.points.iter().enumerate() {
                    // Reflected inverse points can leave the window sideways,
                    // so both coordinates are clipped.
                    if *x < plot.x_min || *x > plot.x_max || *y < plot.y_min || *y > plot.y_max {
                        drawing = false;
                        last = None;
                        continue;
                    }
                    if curve.breaks.binary_search(&index).is_ok() {
                        drawing = false;
                        last = None;
                    }
                    if let Some((last_x, last_y)) = last {
                        let dx = (to_x(*x) - to_x(last_x)).abs();
                        let dy = (to_y(*y) - to_y(last_y)).abs();
                        // A near-vertical jump means an asymptote between two
                        // in-window samples, not a real segment.
                        if dx < width * 0.02 && dy > height * 0.9 {
                            drawing = false;
                        }
                    }
                    let point = Point::new(to_x(*x) as f32, to_y(*y) as f32);
                    if drawing {
                        builder.line_to(point);
                    } else {
                        builder.move_to(point);
                        drawing = true;
                    }
                    last = Some((*x, *y));
                }
            });
            frame.stroke(&path, Stroke::default().with_color(color).with_width(2.0));
        }

        // Real solutions are marked with a mint target dot.
        for (x, y) in &plot.marks {
            if *x < plot.x_min || *x > plot.x_max || *y < plot.y_min || *y > plot.y_max {
                continue;
            }
            let center = Point::new(to_x(*x) as f32, to_y(*y) as f32);
            frame.fill(&Path::circle(center, 4.2), ANSWER);
            frame.fill(&Path::circle(center, 1.8), SURFACE_2);
        }

        // Hover readout: crosshair plus the coordinates under the cursor.
        if let Some(position) = *state
            && position.x >= left as f32
            && position.x <= (left + width) as f32
            && position.y >= top as f32
            && position.y <= (top + height) as f32
        {
            let (value_x, value_y) = from_px(position.x as f64, position.y as f64);
            let dash = Stroke {
                line_dash: LineDash {
                    segments: &[3.0, 4.0],
                    offset: 0,
                },
                ..Stroke::default().with_color(FAINT).with_width(1.0)
            };
            frame.stroke(
                &Path::line(
                    Point::new(position.x, top as f32),
                    Point::new(position.x, (top + height) as f32),
                ),
                dash,
            );
            frame.stroke(
                &Path::line(
                    Point::new(left as f32, position.y),
                    Point::new((left + width) as f32, position.y),
                ),
                dash,
            );
            let readout = format!(
                "x = {}   y = {}",
                tick_label(value_x, nice_step(plot.x_max - plot.x_min, 40.0)),
                tick_label(value_y, nice_step(plot.y_max - plot.y_min, 40.0))
            );
            let box_width = readout.len() as f64 * 4.9 + 10.0;
            let box_x = (left + width - box_width - 4.0).max(left + 2.0);
            frame.fill(
                &Path::rounded_rectangle(
                    Point::new(box_x as f32, (top + 3.0) as f32),
                    iced::Size::new(box_width as f32, 16.0),
                    Radius::from(4.0),
                ),
                SURFACE_2,
            );
            frame.fill_text(CanvasText {
                content: readout,
                position: Point::new((box_x + 5.0) as f32, (top + 5.0) as f32),
                color: DIM,
                size: 9.0.into(),
                font: MONO_FONT,
                ..CanvasText::default()
            });
        }

        frame.fill_text(CanvasText {
            content: "x".to_owned(),
            position: Point::new(
                (left + width - 10.0) as f32,
                (axis_y + 4.0).clamp(top, top + height) as f32,
            ),
            color: FAINT,
            size: 10.0.into(),
            font: MONO_FONT,
            ..CanvasText::default()
        });
        frame.fill_text(CanvasText {
            content: "y".to_owned(),
            position: Point::new(
                (to_x(0.0).clamp(left + 4.0, left + width - 12.0)) as f32 + 4.0,
                (top + 2.0) as f32,
            ),
            color: FAINT,
            size: 10.0.into(),
            font: MONO_FONT,
            ..CanvasText::default()
        });

        vec![frame.into_geometry()]
    }
}
