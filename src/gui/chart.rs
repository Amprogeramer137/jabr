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

pub(super) fn plot_panel<'a>(lang: Lang, plot: Plot) -> Element<'a, Message> {
    let caption = fill(label(lang, plot.caption.clone()).size(10).color(FAINT));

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
                .height(Length::Fixed(190.0)),
            dir_row(lang, footer).spacing(10).align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Length::Fill),
    )
    .padding(10)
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

/// A compact axes-and-curves drawing of the current equation or function.
struct PlotCanvas {
    plot: Plot,
}

impl canvas::Program<Message> for PlotCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let left = 26.0_f64;
        let right = 14.0_f64;
        let top = 10.0_f64;
        let bottom = 18.0_f64;
        let width = (frame.width() as f64 - left - right).max(1.0);
        let height = (frame.height() as f64 - top - bottom).max(1.0);
        let plot = &self.plot;

        let to_x = |value: f64| left + (value - plot.x_min) / (plot.x_max - plot.x_min) * width;
        let to_y =
            |value: f64| top + height - (value - plot.y_min) / (plot.y_max - plot.y_min) * height;

        // Rounded drawing area.
        frame.fill(
            &Path::rounded_rectangle(Point::new(0.0, 0.0), bounds.size(), Radius::from(10.0)),
            SURFACE_2,
        );

        let step = if plot.x_max - plot.x_min <= 8.0 {
            1.0
        } else if plot.x_max - plot.x_min <= 24.0 {
            2.0
        } else {
            5.0
        };

        // A light grid clipped to the plot rectangle.
        let grid = Path::new(|path| {
            let mut x = (plot.x_min / step).ceil() * step;
            while x <= plot.x_max {
                let px = to_x(x) as f32;
                path.move_to(Point::new(px, top as f32));
                path.line_to(Point::new(px, (top + height) as f32));
                x += step;
            }
            let mut y = (plot.y_min / step).ceil() * step;
            while y <= plot.y_max {
                let py = to_y(y) as f32;
                path.move_to(Point::new(left as f32, py));
                path.line_to(Point::new((left + width) as f32, py));
                y += step;
            }
        });
        frame.stroke(
            &grid,
            Stroke::default().with_color(BORDER_SOFT).with_width(1.0),
        );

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
                Point::new(left as f32, to_y(0.0) as f32),
                Point::new((left + width) as f32, to_y(0.0) as f32),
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

        // Each curve is one path; discontinuities simply start a new segment.
        for curve in &plot.curves {
            let color = match curve.kind {
                CurveKind::Main => ACCENT,
                CurveKind::Other => AMBER,
                CurveKind::Inverse => ANSWER,
            };
            let path = Path::new(|builder| {
                let mut drawing = false;
                for (x, y) in &curve.points {
                    // Reflected inverse points can leave the window sideways,
                    // so both coordinates are clipped.
                    if *x < plot.x_min || *x > plot.x_max || *y < plot.y_min || *y > plot.y_max {
                        drawing = false;
                        continue;
                    }
                    let point = Point::new(to_x(*x) as f32, to_y(*y) as f32);
                    if drawing {
                        builder.line_to(point);
                    } else {
                        builder.move_to(point);
                        drawing = true;
                    }
                }
            });
            frame.stroke(&path, Stroke::default().with_color(color).with_width(2.0));
        }

        // Real solutions are marked with a mint target dot.
        for (x, y) in &plot.marks {
            let center = Point::new(to_x(*x) as f32, to_y(*y) as f32);
            frame.fill(&Path::circle(center, 4.2), ANSWER);
            frame.fill(&Path::circle(center, 1.8), SURFACE_2);
        }

        frame.fill_text(CanvasText {
            content: "x".to_owned(),
            position: Point::new(
                (left + width - 10.0) as f32,
                (to_y(0.0).clamp(top, top + height - 12.0)) as f32 + 3.0,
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
