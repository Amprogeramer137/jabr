//! Compact plots for the worked-solution section.
//!
//! The input is parsed with the very same expression parser the solver uses,
//! then sampled over a window that contains the real roots.  A single-variable
//! equation draws its two sides (their crossings are the solutions); a system
//! draws each equation as a curve in the x–y plane.

use crate::i18n::{self, Lang};
use crate::solver::inverse;
use crate::solver::parser::{
    Expr, normalize_input, parse_expression, split_equation, split_statements,
};
use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveKind {
    /// The left-hand side (or the first equation of a system).
    Main,
    /// The right-hand side (or the following equations).
    Other,
    /// One branch of an inverse function.
    Inverse,
}

#[derive(Clone, Debug)]
pub struct Curve {
    pub points: Vec<(f64, f64)>,
    pub kind: CurveKind,
}

#[derive(Clone, Debug)]
pub struct Plot {
    pub curves: Vec<Curve>,
    /// Real solutions, drawn as dots on the x-axis.
    pub marks: Vec<(f64, f64)>,
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    /// Draw the mirror line `y = x` (used by inverse plots).
    pub identity: bool,
    pub caption: String,
}

/// Build a plot from the original input, if it contains plottable equations.
pub fn build(input: &str, lang: Lang) -> Option<Plot> {
    let normalized = normalize_input(input);
    let statements = split_statements(&normalized);
    if statements.is_empty() || statements.len() > 3 {
        return None;
    }

    let mut equations = Vec::new();
    for statement in &statements {
        let (left, right) = split_equation(statement).ok()??;
        equations.push((
            parse_expression(&left).ok()?,
            parse_expression(&right).ok()?,
        ));
    }
    if equations.is_empty() {
        return None;
    }

    let plot = if equations.len() == 1 {
        let (left, right) = &equations[0];
        single(left, right, lang)?
    } else {
        system(&equations, lang)?
    };

    if plot.curves.iter().all(|curve| curve.points.is_empty()) {
        None
    } else {
        Some(plot)
    }
}

fn eval(expr: &Expr, x: f64, y: f64) -> Option<f64> {
    eval_named(expr, "x", x, y)
}

/// Evaluate `expr` with `x` bound to `variable`.  Other unknown variables
/// yield `None`, except `y` in system plots.
fn eval_named(expr: &Expr, variable: &str, x: f64, y: f64) -> Option<f64> {
    let finite = |value: f64| {
        if value.is_finite() && value.abs() < 1e12 {
            Some(value)
        } else {
            None
        }
    };

    match expr {
        Expr::Num(value) => finite(value.to_f64()?),
        Expr::Var(name) => {
            if name == variable {
                finite(x)
            } else if name == "y" {
                finite(y)
            } else {
                None
            }
        }
        Expr::Neg(inner) => finite(-eval_named(inner, variable, x, y)?),
        Expr::Add(items) => {
            let mut sum = 0.0;
            for item in items {
                sum += eval_named(item, variable, x, y)?;
            }
            finite(sum)
        }
        Expr::Sub(a, b) => finite(eval_named(a, variable, x, y)? - eval_named(b, variable, x, y)?),
        Expr::Mul(items) => {
            let mut product = 1.0;
            for item in items {
                product *= eval_named(item, variable, x, y)?;
            }
            finite(product)
        }
        Expr::Div(a, b) => {
            let denominator = eval_named(b, variable, x, y)?;
            if denominator.abs() < 1e-12 {
                return None;
            }
            finite(eval_named(a, variable, x, y)? / denominator)
        }
        Expr::Pow(base, exponent) => {
            let base = eval_named(base, variable, x, y)?;
            let exponent = eval_named(exponent, variable, x, y)?;
            if base < 0.0 && exponent.fract().abs() > 1e-9 {
                // Odd roots of negative numbers are real: ∛(−8) = −2.
                if (exponent - 1.0 / 3.0).abs() < 1e-9 {
                    return finite(-(-base).powf(exponent));
                }
                return None;
            }
            finite(base.powf(exponent))
        }
        Expr::Sqrt(inner) => {
            let value = eval_named(inner, variable, x, y)?;
            if value < 0.0 {
                return None;
            }
            finite(value.sqrt())
        }
    }
}

/// Bisect a sign change of `f(x) = 0`.
fn bisect_x(f: &Expr, mut low: f64, mut high: f64) -> f64 {
    let mut f_low = eval(f, low, 0.0).unwrap_or(0.0);
    for _ in 0..50 {
        let middle = (low + high) / 2.0;
        let Some(f_middle) = eval(f, middle, 0.0) else {
            break;
        };
        if f_middle.signum() == f_low.signum() {
            low = middle;
            f_low = f_middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// Scan a generous interval for real roots of a single-variable expression.
fn find_roots(f: &Expr) -> Vec<f64> {
    let mut roots = Vec::new();
    let mut previous: Option<(f64, f64)> = None;
    let mut x = -24.0;

    while x <= 24.0 {
        let value = eval(f, x, 0.0);
        if let (Some((before, former)), Some(current)) = (previous, value)
            && former.abs() < 1e3
            && current.abs() < 1e3
        {
            if former == 0.0 {
                roots.push(before);
            } else if former.signum() != current.signum() {
                let root = bisect_x(f, before, x);
                if !roots.iter().any(|old: &f64| (old - root).abs() < 1e-3) {
                    roots.push(root);
                }
            }
        }
        previous = value.map(|value| (x, value));
        x += 0.05;
    }

    roots.sort_by(|a, b| a.total_cmp(b));
    roots.truncate(12);
    roots
}

fn single(left: &Expr, right: &Expr, lang: Lang) -> Option<Plot> {
    let difference = Expr::Sub(Box::new(left.clone()), Box::new(right.clone()));
    let roots = find_roots(&difference);

    let (x_min, x_max) = if roots.is_empty() {
        (-5.0, 5.0)
    } else {
        let low = roots.iter().copied().fold(f64::INFINITY, f64::min);
        let high = roots.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let padding = ((high - low) * 0.3).max(2.0);
        (low - padding, high + padding)
    };

    let samples = 220usize;
    let mut grid = Vec::with_capacity(samples + 1);
    for index in 0..=samples {
        let x = x_min + (x_max - x_min) * index as f64 / samples as f64;
        grid.push((x, eval(left, x, 0.0), eval(right, x, 0.0)));
    }

    let mut values: Vec<f64> = grid
        .iter()
        .flat_map(|(_, a, b)| [*a, *b].into_iter().flatten())
        .collect();
    values.push(0.0);
    if values.is_empty() {
        return None;
    }

    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let extra = ((high - low) * 0.08).max(0.5);
    let y_min = (low - extra).max(-60.0);
    let y_max = (high + extra).min(60.0);

    let main = grid
        .iter()
        .filter_map(|(x, a, _)| a.map(|y| (*x, y)))
        .collect();
    let right_is_zero = matches!(right, Expr::Num(value) if value.to_f64() == Some(0.0));

    let mut curves = vec![Curve {
        points: main,
        kind: CurveKind::Main,
    }];
    if !right_is_zero {
        curves.push(Curve {
            points: grid
                .iter()
                .filter_map(|(x, _, b)| b.map(|y| (*x, y)))
                .collect(),
            kind: CurveKind::Other,
        });
    }

    Some(Plot {
        curves,
        // Put the dot on the actual crossing, not on a possibly off-screen
        // x-axis.
        marks: roots
            .into_iter()
            .map(|x| {
                let y = eval(left, x, 0.0)
                    .or_else(|| eval(right, x, 0.0))
                    .unwrap_or(0.0);
                (x, y)
            })
            .collect(),
        x_min,
        x_max,
        y_min,
        y_max,
        identity: false,
        caption: i18n::pick_str(
            lang,
            "نمودار · محل برخوردها همان جوابها است",
            "Graph · the crossings are the solutions",
        )
        .to_owned(),
    })
}

fn bisect_y(f: &Expr, x: f64, mut low: f64, mut high: f64) -> f64 {
    let mut f_low = eval(f, x, low).unwrap_or(0.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        let Some(f_middle) = eval(f, x, middle) else {
            break;
        };
        if f_middle.signum() == f_low.signum() {
            low = middle;
            f_low = f_middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

fn solve_for_y(f: &Expr, x: f64) -> Option<f64> {
    let low = -8.0;
    let high = 8.0;
    let steps = 220usize;
    let mut previous: Option<(f64, f64)> = None;

    for index in 0..=steps {
        let y = low + (high - low) * index as f64 / steps as f64;
        let value = eval(f, x, y);
        if let (Some((before, former)), Some(current)) = (previous, value)
            && former.abs() < 1e3
            && current.abs() < 1e3
            && former.signum() != current.signum()
        {
            return Some(bisect_y(f, x, before, y));
        }
        previous = value.map(|value| (y, value));
    }
    None
}

fn system(equations: &[(Expr, Expr)], lang: Lang) -> Option<Plot> {
    let functions: Vec<Expr> = equations
        .iter()
        .map(|(left, right)| Expr::Sub(Box::new(left.clone()), Box::new(right.clone())))
        .collect();

    let samples = 160usize;
    let mut curves = Vec::with_capacity(functions.len());

    for (index, function) in functions.iter().enumerate() {
        let mut points = Vec::with_capacity(samples + 1);
        for sample in 0..=samples {
            let x = -6.0 + 12.0 * sample as f64 / samples as f64;
            if let Some(y) = solve_for_y(function, x)
                && (-8.0..=8.0).contains(&y)
            {
                points.push((x, y));
            }
        }
        curves.push(Curve {
            points,
            kind: if index == 0 {
                CurveKind::Main
            } else {
                CurveKind::Other
            },
        });
    }

    // Mark the intersection of the first two curves — that is the solution.
    let mut marks = Vec::new();
    if curves.len() >= 2 {
        let mut best: Option<((f64, f64), f64)> = None;
        for first in &curves[0].points {
            for second in &curves[1].points {
                let distance = (first.0 - second.0).powi(2) + (first.1 - second.1).powi(2);
                if best.is_none_or(|(_, previous)| distance < previous) {
                    best = Some((
                        ((first.0 + second.0) / 2.0, (first.1 + second.1) / 2.0),
                        distance,
                    ));
                }
            }
        }
        if let Some((point, _)) = best {
            marks.push(point);
        }
    }

    Some(Plot {
        curves,
        marks,
        x_min: -6.0,
        x_max: 6.0,
        y_min: -8.0,
        y_max: 8.0,
        identity: false,
        caption: i18n::pick_str(
            lang,
            "نمودار · هر منحنی یک معادله است",
            "Graph · each curve is one equation",
        )
        .to_owned(),
    })
}

// ----------------------------------------------------------- inverse plots ---

/// Plot a function and, when the inverse tool solved it, its inverse `f⁻¹(x)`.
///
/// The original curve comes from the function definition (`f(x) = …`, `y = …`
/// or a bare expression).  The inverse is drawn as the reflection of that very
/// curve across `y = x`: reflecting the sampled points `(x, f(x))` to
/// `(f(x), x)` yields the exact graph of the inverse, automatically keeping
/// two-branch inverses, radical domains and vertical/horizontal asymptotes
/// consistent with the original function.
pub fn build_inverse(input: &str, has_inverse: bool, lang: Lang) -> Option<Plot> {
    let (variable, original) = inverse::function_for_plot(input)?;

    let samples = 480usize;
    let half = 12.0_f64;
    let mut original_points = Vec::with_capacity(samples + 1);
    let mut reflected_points = Vec::new();
    let mut extent = 4.0_f64;

    for index in 0..=samples {
        let x = -half + 2.0 * half * index as f64 / samples as f64;
        let Some(y) = eval_named(&original, &variable, x, 0.0) else {
            continue;
        };
        if y.abs() > 60.0 {
            // Far outside any sensible window: keep the original point (the
            // canvas clips it) but do not let it stretch the window.
            original_points.push((x, y));
            continue;
        }
        extent = extent.max(y.abs());
        original_points.push((x, y));
        if has_inverse {
            reflected_points.push((y, x));
        }
    }

    if original_points.is_empty() {
        return None;
    }

    // A symmetric window keeps the mirror line `y = x` at 45 degrees.
    let bound = extent.clamp(4.0, half);

    let mut curves = vec![Curve {
        points: original_points,
        kind: CurveKind::Main,
    }];
    if has_inverse && !reflected_points.is_empty() {
        curves.push(Curve {
            points: reflected_points,
            kind: CurveKind::Inverse,
        });
    }

    Some(Plot {
        curves,
        marks: Vec::new(),
        x_min: -bound,
        x_max: bound,
        y_min: -bound,
        y_max: bound,
        identity: true,
        caption: i18n::pick_str(
            lang,
            "نمودار · تابع و وارون آن نسبت به خط y = x قرینه‌اند",
            "Graph · the function and its inverse mirror across y = x",
        )
        .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plots_a_quadratic_with_two_roots() {
        let plot = build("x^2 - 5x + 6 = 0", Lang::En).unwrap();
        assert_eq!(plot.marks.len(), 2);
        assert!((plot.marks[0].0 - 2.0).abs() < 1e-3);
        assert!((plot.marks[1].0 - 3.0).abs() < 1e-3);
    }

    #[test]
    fn plots_both_sides_of_a_radical_equation() {
        let plot = build("sqrt(x + 3) = x - 3", Lang::En).unwrap();
        assert_eq!(plot.curves.len(), 2);
    }

    #[test]
    fn plots_a_linear_system() {
        let plot = build("x + y = 5; x - y = 1", Lang::En).unwrap();
        assert_eq!(plot.curves.len(), 2);
    }

    #[test]
    fn ignores_plain_expressions() {
        assert!(build("2 + 3 * 4", Lang::En).is_none());
    }

    #[test]
    fn plots_a_function_and_its_inverse() {
        let plot = build_inverse("f(x) = 2x + 3", true, Lang::En).unwrap();
        assert!(plot.identity);
        assert_eq!(plot.curves.len(), 2);
        assert_eq!(plot.curves[0].kind, CurveKind::Main);
        assert_eq!(plot.curves[1].kind, CurveKind::Inverse);
        assert!(!plot.curves[0].points.is_empty());
        assert!(!plot.curves[1].points.is_empty());
        // The inverse of 2x + 3 passes through (3, 0).
        let point = plot.curves[1]
            .points
            .iter()
            .min_by(|a, b| (a.0 - 3.0).abs().total_cmp(&(b.0 - 3.0).abs()))
            .unwrap();
        assert!((point.1 - 0.0).abs() < 0.05);
    }

    #[test]
    fn plots_both_branches_of_a_quadratic_inverse() {
        let plot = build_inverse("f(x) = x^2 - 5x + 6", true, Lang::En).unwrap();
        assert_eq!(plot.curves.len(), 2);
        let inverse = &plot.curves[1].points;
        assert!(!inverse.is_empty());
        // The reflected parabola turns sideways: its tip is the vertex of the
        // original parabola, (x, y) = (-1/4, 5/2).
        let tip = inverse.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        assert!((tip.0 + 0.25).abs() < 0.15, "{tip:?}");
        assert!((tip.1 - 2.5).abs() < 0.15, "{tip:?}");
        // Both branches exist: one above the vertex, one below it.
        assert!(inverse.iter().any(|(_, y)| *y > 3.0));
        assert!(inverse.iter().any(|(_, y)| *y < 0.0));
    }

    #[test]
    fn plots_inverse_of_a_cube_root_branch() {
        let plot = build_inverse("f(x) = x^3 + 1", true, Lang::En).unwrap();
        assert_eq!(plot.curves.len(), 2);
        // The inverse is ∛(x - 1), real for negative x too: it passes through
        // (0, -1), the reflection of (-1, 0) on the original curve.
        let point = plot.curves[1]
            .points
            .iter()
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
            .unwrap();
        assert!((point.1 + 1.0).abs() < 0.1, "{point:?}");
    }

    #[test]
    fn inverse_of_a_radical_keeps_only_the_valid_half() {
        // f(x) = sqrt(x + 3) has range y >= 0, so its inverse x^2 - 3 is only
        // defined for x >= 0: the left half of the parabola must not appear.
        let plot = build_inverse("f(x) = sqrt(x + 3)", true, Lang::En).unwrap();
        let inverse = &plot.curves[1].points;
        assert!(!inverse.is_empty());
        assert!(
            inverse.iter().all(|(x, _)| *x >= -1e-9),
            "inverse points must lie in x >= 0"
        );
        // And it starts at the reflection of the original start: (0, -3).
        let start = inverse.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        assert!((start.1 + 3.0).abs() < 0.05, "{start:?}");
    }

    #[test]
    fn unsupported_inverse_draws_only_the_function() {
        let plot = build_inverse("f(x) = x^5 + x", false, Lang::En).unwrap();
        assert_eq!(plot.curves.len(), 1);
        assert_eq!(plot.curves[0].kind, CurveKind::Main);
    }

    #[test]
    fn plots_a_bare_function_expression() {
        let plot = build_inverse("2x + 3", true, Lang::En).unwrap();
        assert_eq!(plot.curves.len(), 2);
    }
}
