//! Compact plots for the worked-solution section.
//!
//! The input is parsed with the very same expression parser the solver uses,
//! then sampled over a window that contains the real roots.  A single-variable
//! equation draws its two sides (their crossings are the solutions); a system
//! draws every equation as one or more curves in the x–y plane.

use std::f64::consts::PI;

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

/// What the plot represents, so the chart can label its legend naturally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlotMode {
    Equation,
    System,
    Inverse,
}

#[derive(Clone, Debug)]
pub struct Curve {
    pub points: Vec<(f64, f64)>,
    pub kind: CurveKind,
    /// Indices in `points` where a new (disconnected) segment begins.
    pub breaks: Vec<usize>,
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
    pub mode: PlotMode,
    pub caption: String,
}

/// Build a plot from the original input, if it contains plottable equations.
pub fn build(input: &str, lang: Lang) -> Option<Plot> {
    build_with_hints(input, &[], lang)
}

/// Build a plot, using known real solutions to centre the viewport even when
/// a root lies far outside the default sampling window (for example
/// `log(x) = 5`, whose root is 100000).
pub fn build_with_hints(input: &str, hints: &[f64], lang: Lang) -> Option<Plot> {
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
        single(left, right, hints, lang)?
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
        Expr::Const(c) => finite(c.value()),
        Expr::Func(func, inner) => func.eval(eval_named(inner, variable, x, y)?),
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

// ------------------------------------------------------------- root search ---

/// Bisect a sign change of `f(x) = 0`.
fn bisect_x(f: &Expr, mut low: f64, mut high: f64) -> f64 {
    let mut f_low = eval(f, low, 0.0).unwrap_or(0.0);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        let Some(f_middle) = eval(f, middle, 0.0) else {
            break;
        };
        if f_middle == 0.0 {
            return middle;
        }
        if f_middle.signum() == f_low.signum() {
            low = middle;
            f_low = f_middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// Scan `[low, high]` for sign changes and collect verified roots.
fn scan_roots(f: &Expr, low: f64, high: f64, step: f64, roots: &mut Vec<f64>) {
    let mut x = low;
    let mut previous: Option<(f64, f64)> = None;
    while x <= high + step * 0.5 {
        match eval(f, x, 0.0) {
            Some(value) => {
                if value == 0.0 {
                    roots.push(x);
                } else if let Some((before_x, before_value)) = previous
                    && before_value.signum() != value.signum()
                    && before_value.abs() < 1e8
                    && value.abs() < 1e8
                {
                    let root = bisect_x(f, before_x, x);
                    let tolerance = 1e-6 * (1.0 + before_value.abs().max(value.abs()));
                    if eval(f, root, 0.0).is_some_and(|value| value.abs() <= tolerance) {
                        roots.push(root);
                    }
                }
                previous = Some((x, value));
            }
            None => previous = None,
        }
        x += step;
    }
}

/// Find real roots in a generous window, then merge in any hints supplied by
/// the exact solver.  A coarse wide scan also catches roots such as
/// `log(x) = 2` at x = 100.
fn find_roots(f: &Expr, hints: &[f64]) -> Vec<f64> {
    let mut roots: Vec<f64> = hints
        .iter()
        .copied()
        .filter(|x| x.is_finite() && x.abs() < 1e9)
        .collect();
    if roots.is_empty() {
        scan_roots(f, -24.0, 24.0, 0.05, &mut roots);
        // A wide, coarse pass catches far-away roots when no exact hint is
        // known (for example a bare expression passed straight to `build`).
        scan_roots(f, -200.0, 200.0, 1.0, &mut roots);
    } else {
        // The solver already knows the interesting roots.  Scan only around
        // them, keeping the sample count bounded, so large roots such as
        // `log(x) = 5` at 100000 do not trigger a needless scan of -24..24.
        let low = roots.iter().copied().fold(f64::INFINITY, f64::min);
        let high = roots.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let margin = ((high - low) * 0.35).max(4.0);
        let span = (high - low) + 2.0 * margin;
        let step = (span / 720.0).max(0.05);
        scan_roots(f, low - margin, high + margin, step, &mut roots);
    }
    roots.sort_by(|a, b| a.total_cmp(b));
    roots.dedup_by(|a, b| (*a - *b).abs() <= 1e-5 * (1.0 + a.abs().max(b.abs())));
    roots.truncate(256);
    roots
}

/// Pick a viewport that shows the interesting part of the graph.
fn choose_window(roots: &[f64]) -> (f64, f64) {
    if roots.is_empty() {
        return (-5.0, 5.0);
    }
    let low = roots.iter().copied().fold(f64::INFINITY, f64::min);
    let high = roots.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = high - low;

    // Many roots spread far apart are almost always a periodic equation:
    // show a couple of full periods instead of zooming out into a dense comb.
    if roots.len() > 10 && span > 20.0 {
        let center = if low <= 0.0 && high >= 0.0 {
            0.0
        } else {
            (low + high) / 2.0
        };
        return (center - 2.0 * PI, center + 2.0 * PI);
    }
    if roots.len() == 1 {
        let padding = (low.abs() * 0.25).max(2.0);
        return (low - padding, low + padding);
    }
    let padding = (span * 0.3).max(2.0);
    (low - padding, high + padding)
}

// -------------------------------------------------------------- sampling ---

fn make_curve(xs: &[f64], values: &[Option<f64>], kind: CurveKind) -> Curve {
    let mut points = Vec::with_capacity(xs.len());
    let mut breaks = Vec::new();
    let mut missing = true;
    for (x, value) in xs.iter().zip(values) {
        if let Some(y) = value {
            if missing {
                breaks.push(points.len());
                missing = false;
            }
            points.push((*x, *y));
        } else {
            missing = true;
        }
    }
    if breaks.first() == Some(&0) {
        breaks.remove(0);
    }
    Curve {
        points,
        kind,
        breaks,
    }
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() - 1) as f64 * q.clamp(0.0, 1.0)).round() as usize;
    sorted[index]
}

/// A robust vertical window: percentile trimming keeps asymptotes from
/// squashing the interesting part of the graph.
fn y_bounds(values: &[f64], required: &[f64]) -> (f64, f64) {
    let mut sorted: Vec<f64> = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect();
    sorted.sort_by(|a, b| a.total_cmp(b));

    let (mut low, mut high) = if sorted.is_empty() {
        (-1.0, 1.0)
    } else {
        (quantile(&sorted, 0.02), quantile(&sorted, 0.98))
    };
    if high - low > 80.0 {
        low = quantile(&sorted, 0.10);
        high = quantile(&sorted, 0.90);
    }
    if high - low > 80.0 {
        low = quantile(&sorted, 0.25);
        high = quantile(&sorted, 0.75);
    }

    for value in required {
        if value.is_finite() {
            low = low.min(*value);
            high = high.max(*value);
        }
    }
    if high - low < 1e-9 {
        let center = (low + high) / 2.0;
        return (center - 1.0, center + 1.0);
    }
    let padding = ((high - low) * 0.08).max(0.1);
    (low - padding, high + padding)
}

fn is_zero(expr: &Expr) -> bool {
    matches!(expr, Expr::Num(value) if value.to_f64() == Some(0.0))
}

fn single(left: &Expr, right: &Expr, hints: &[f64], lang: Lang) -> Option<Plot> {
    let difference = Expr::Sub(Box::new(left.clone()), Box::new(right.clone()));
    let roots = find_roots(&difference, hints);
    let (x_min, x_max) = choose_window(&roots);

    let samples = 300usize;
    let xs: Vec<f64> = (0..=samples)
        .map(|index| x_min + (x_max - x_min) * index as f64 / samples as f64)
        .collect();
    let left_values: Vec<Option<f64>> = xs.iter().map(|&x| eval(left, x, 0.0)).collect();
    let right_values: Vec<Option<f64>> = xs.iter().map(|&x| eval(right, x, 0.0)).collect();

    let visible_roots: Vec<f64> = roots
        .into_iter()
        .filter(|x| *x >= x_min && *x <= x_max)
        .collect();
    let mut marks: Vec<(f64, f64)> = visible_roots
        .iter()
        .map(|&x| {
            let y = eval(left, x, 0.0)
                .or_else(|| eval(right, x, 0.0))
                .unwrap_or(0.0);
            (x, y)
        })
        .collect();
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));

    let right_is_zero = is_zero(right);
    let mut values: Vec<f64> = left_values
        .iter()
        .chain(right_values.iter())
        .filter_map(|value| *value)
        .collect();
    if right_is_zero {
        values.push(0.0);
    }
    let required: Vec<f64> = marks.iter().map(|(_, y)| *y).collect();
    let (y_min, y_max) = y_bounds(&values, &required);

    let mut curves = vec![make_curve(&xs, &left_values, CurveKind::Main)];
    if !right_is_zero {
        curves.push(make_curve(&xs, &right_values, CurveKind::Other));
    }

    Some(Plot {
        curves,
        marks,
        x_min,
        x_max,
        y_min,
        y_max,
        identity: false,
        mode: PlotMode::Equation,
        caption: i18n::pick_str(
            lang,
            "نمودار · محل برخوردها همان جواب‌ها است",
            "Graph · the crossings are the solutions",
        )
        .to_owned(),
    })
}

// ----------------------------------------------------------------- system ---

/// Roots in y when `f(x, y)` is a polynomial of degree at most two in `y`.
///
/// Most textbook systems (`x^2 + y^2 = 25`, `y = x^2`, circles, parabolas and
/// lines) are covered here.  A handful of samples in y fit `a y^2 + b y + c`
/// and verify it at extra points, so these curves are drawn exactly without
/// scanning the whole vertical line.
fn poly_y_roots(f: &Expr, x: f64) -> Option<Vec<f64>> {
    let v0 = eval(f, x, 0.0)?;
    let vm1 = eval(f, x, -1.0)?;
    let v1 = eval(f, x, 1.0)?;
    let v2 = eval(f, x, 2.0)?;

    // Affine first: three points decide, one more verifies.
    let slope = v1 - v0;
    let linear_tolerance = 1e-7 * (1.0 + v0.abs() + slope.abs());
    if (vm1 - (v0 - slope)).abs() <= linear_tolerance
        && (v2 - (v0 + 2.0 * slope)).abs() <= linear_tolerance
    {
        let roots = if slope.abs() < 1e-12 {
            Vec::new()
        } else {
            vec![-v0 / slope]
        };
        return Some(roots);
    }

    // Quadratic: fit from y = -1, 0, 1 and verify at y = 2, 3.
    let c = v0;
    let a = (v1 + vm1) / 2.0 - c;
    let b = (v1 - vm1) / 2.0;
    let tolerance = 1e-7 * (1.0 + c.abs() + a.abs() + b.abs());
    let v3 = eval(f, x, 3.0)?;
    if (v2 - (4.0 * a + 2.0 * b + c)).abs() > tolerance
        || (v3 - (9.0 * a + 3.0 * b + c)).abs() > tolerance
    {
        return None;
    }

    let mut roots = Vec::new();
    let discriminant = b * b - 4.0 * a * c;
    if discriminant > 1e-12 * (1.0 + (b * b).abs() + (4.0 * a * c).abs()) {
        let sqrt = discriminant.sqrt();
        roots.push((-b - sqrt) / (2.0 * a));
        roots.push((-b + sqrt) / (2.0 * a));
    } else if discriminant >= 0.0 {
        roots.push(-b / (2.0 * a));
    }
    // The fitted polynomial can agree with a non-polynomial at the sample
    // points; keep only roots that really satisfy the original equation.
    let scale = 1.0 + c.abs() + a.abs() + b.abs();
    roots.retain(|y| eval(f, x, *y).is_some_and(|value| value.abs() <= 1e-5 * scale));
    roots.sort_by(|a, b| a.total_cmp(b));
    roots.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    Some(roots)
}

fn bisect_y(f: &Expr, x: f64, mut low: f64, mut high: f64) -> f64 {
    let mut f_low = eval(f, x, low).unwrap_or(0.0);
    for _ in 0..50 {
        let middle = (low + high) / 2.0;
        let Some(f_middle) = eval(f, x, middle) else {
            break;
        };
        if f_middle == 0.0 {
            return middle;
        }
        if f_middle.signum() == f_low.signum() {
            low = middle;
            f_low = f_middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// Find every branch crossing the vertical line x = constant.
fn roots_in_y(f: &Expr, x: f64, low: f64, high: f64) -> Vec<f64> {
    let step = (high - low) / 200.0;
    let mut roots = Vec::new();
    let mut previous: Option<(f64, f64)> = None;
    let mut y = low;
    while y <= high {
        match eval(f, x, y) {
            Some(value) => {
                if value == 0.0 {
                    roots.push(y);
                } else if let Some((before_y, before_value)) = previous
                    && before_value.signum() != value.signum()
                    && before_value.abs() < 1e8
                    && value.abs() < 1e8
                {
                    let root = bisect_y(f, x, before_y, y);
                    if eval(f, x, root).is_some_and(|value| value.abs() < 1e-5) {
                        roots.push(root);
                    }
                }
                previous = Some((y, value));
            }
            None => previous = None,
        }
        y += step;
    }
    roots.sort_by(|a, b| a.total_cmp(b));
    roots.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    roots
}

/// Trace sampled roots into separate curves by matching each root with the
/// nearest branch from the previous column.
fn branch_curves(samples: &[(f64, Vec<f64>)], kind: CurveKind, step: f64) -> Vec<Curve> {
    /// Points, segment breaks and the x of the last sample.
    type Branch = (Vec<(f64, f64)>, Vec<usize>, f64);
    let mut branches: Vec<Branch> = Vec::new();
    // (branch index, y of the previous column)
    let mut active: Vec<(usize, f64)> = Vec::new();

    for (x, ys) in samples {
        let mut next_active = Vec::new();
        let mut available = active.clone();
        for &y in ys {
            let best = available
                .iter()
                .enumerate()
                .filter(|(_, (_, last_y))| (last_y - y).abs() <= 1.5)
                .min_by(|(_, (_, a)), (_, (_, b))| (a - y).abs().total_cmp(&(b - y).abs()));
            let index = match best {
                Some((position, &(index, _))) => {
                    available.remove(position);
                    index
                }
                None => {
                    let index = branches.len();
                    branches.push((Vec::new(), Vec::new(), *x));
                    index
                }
            };
            let (points, breaks, previous_x) = &mut branches[index];
            if !points.is_empty() && (*x - *previous_x) > step * 1.6 {
                breaks.push(points.len());
            }
            points.push((*x, y));
            *previous_x = *x;
            next_active.push((index, y));
        }
        active = next_active;
    }

    branches
        .into_iter()
        .filter(|(points, _, _)| points.len() >= 2)
        .map(|(points, breaks, _)| Curve {
            points,
            kind,
            breaks,
        })
        .collect()
}

fn system(equations: &[(Expr, Expr)], lang: Lang) -> Option<Plot> {
    let functions: Vec<Expr> = equations
        .iter()
        .map(|(left, right)| Expr::Sub(Box::new(left.clone()), Box::new(right.clone())))
        .collect();

    let samples = 180usize;
    let x_min = -8.0;
    let x_max = 8.0;
    let step = (x_max - x_min) / samples as f64;
    let xs: Vec<f64> = (0..=samples)
        .map(|index| x_min + step * index as f64)
        .collect();

    let mut equation_curves: Vec<Vec<Curve>> = Vec::with_capacity(functions.len());
    for (index, function) in functions.iter().enumerate() {
        let kind = if index == 0 {
            CurveKind::Main
        } else {
            CurveKind::Other
        };
        let mut columns: Vec<(f64, Vec<f64>)> = Vec::with_capacity(xs.len());
        let mut closed_form = true;
        for &x in &xs {
            match poly_y_roots(function, x) {
                Some(roots) => columns.push((x, roots)),
                None => {
                    closed_form = false;
                    break;
                }
            }
        }
        if closed_form {
            // One root per column is an ordinary curve (lines, most
            // functions of x); skip branch matching entirely.
            if columns.iter().all(|(_, roots)| roots.len() <= 1) {
                let values: Vec<Option<f64>> = columns
                    .iter()
                    .map(|(_, roots)| roots.first().copied())
                    .collect();
                let curve = make_curve(&xs, &values, kind);
                equation_curves.push(if curve.points.is_empty() {
                    Vec::new()
                } else {
                    vec![curve]
                });
            } else {
                equation_curves.push(branch_curves(&columns, kind, step));
            }
            continue;
        }
        // Functions such as sin(y) or y^3 need a real root search.
        let columns: Vec<(f64, Vec<f64>)> = xs
            .iter()
            .map(|&x| (x, roots_in_y(function, x, -20.0, 20.0)))
            .collect();
        equation_curves.push(branch_curves(&columns, kind, step));
    }

    // Intersections of the first two equations are the solutions of the system.
    let mut marks = Vec::new();
    if equation_curves.len() >= 2 {
        for first in &equation_curves[0] {
            for second in &equation_curves[1] {
                for (x1, y1) in &first.points {
                    for (x2, y2) in &second.points {
                        let distance = (x1 - x2).powi(2) + (y1 - y2).powi(2);
                        if distance < 0.04 {
                            marks.push(((x1 + x2) / 2.0, (y1 + y2) / 2.0));
                        }
                    }
                }
            }
        }
        marks.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        marks.dedup_by(|a, b| (a.0 - b.0).abs() < 0.2 && (a.1 - b.1).abs() < 0.2);
        marks.truncate(12);
    }

    let curves: Vec<Curve> = equation_curves.into_iter().flatten().collect();
    if curves.is_empty() {
        return None;
    }

    let mut values = Vec::new();
    for curve in &curves {
        values.extend(curve.points.iter().map(|(_, y)| *y));
    }
    let required: Vec<f64> = marks.iter().map(|(_, y)| *y).collect();
    let (y_min, y_max) = y_bounds(&values, &required);

    Some(Plot {
        curves,
        marks,
        x_min,
        x_max,
        y_min,
        y_max,
        identity: false,
        mode: PlotMode::System,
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

    let samples = 300usize;
    let half = 12.0_f64;
    let mut original_points = Vec::with_capacity(samples + 1);
    let mut original_breaks = Vec::new();
    let mut reflected_points = Vec::new();
    let mut reflected_breaks = Vec::new();
    let mut original_missing = true;
    let mut reflected_missing = true;
    let mut extent = 4.0_f64;

    for index in 0..=samples {
        let x = -half + 2.0 * half * index as f64 / samples as f64;
        let Some(y) = eval_named(&original, &variable, x, 0.0) else {
            original_missing = true;
            reflected_missing = true;
            continue;
        };
        if original_missing {
            original_breaks.push(original_points.len());
            original_missing = false;
        }
        original_points.push((x, y));
        if y.abs() > 60.0 || !has_inverse {
            reflected_missing = true;
            continue;
        }
        extent = extent.max(y.abs());
        if reflected_missing {
            reflected_breaks.push(reflected_points.len());
            reflected_missing = false;
        }
        reflected_points.push((y, x));
    }
    if original_breaks.first() == Some(&0) {
        original_breaks.remove(0);
    }
    if reflected_breaks.first() == Some(&0) {
        reflected_breaks.remove(0);
    }

    if original_points.is_empty() {
        return None;
    }

    // A symmetric window keeps the mirror line `y = x` at 45 degrees.
    let bound = extent.clamp(4.0, half);

    let mut curves = vec![Curve {
        points: original_points,
        kind: CurveKind::Main,
        breaks: original_breaks,
    }];
    if has_inverse && !reflected_points.is_empty() {
        curves.push(Curve {
            points: reflected_points,
            kind: CurveKind::Inverse,
            breaks: reflected_breaks,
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
        mode: PlotMode::Inverse,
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
        assert_eq!(plot.marks.len(), 1);
        assert!((plot.marks[0].0 - 3.0).abs() < 0.1);
        assert!((plot.marks[0].1 - 2.0).abs() < 0.1);
    }

    #[test]
    fn plots_a_nonlinear_system_with_both_branches() {
        let plot = build("x^2 + y^2 = 25; y = x", Lang::En).unwrap();
        assert!(plot.curves.len() >= 3);
        assert_eq!(plot.marks.len(), 2);
    }

    #[test]
    fn ignores_plain_expressions() {
        assert!(build("2 + 3 * 4", Lang::En).is_none());
    }

    #[test]
    fn plots_a_logarithmic_equation_at_a_large_root() {
        let plot = build_with_hints("log(x) = 2", &[100.0], Lang::En).unwrap();
        assert_eq!(plot.marks.len(), 1);
        assert!((plot.marks[0].0 - 100.0).abs() < 1e-6);
        assert!(plot.x_max > 100.0);
        assert!(
            plot.curves
                .iter()
                .any(|curve| curve.points.iter().any(|(x, _)| *x > 90.0))
        );
    }

    #[test]
    fn plots_trigonometric_curves_and_roots() {
        let plot = build("sin(x) = 1/2", Lang::En).unwrap();
        assert_eq!(plot.mode, PlotMode::Equation);
        assert!(!plot.marks.is_empty());
        assert!(plot.x_max - plot.x_min < 30.0);
        assert_eq!(plot.curves.len(), 2);
    }

    #[test]
    fn plots_an_exponential_equation() {
        let root = 5.0_f64.ln();
        let plot = build_with_hints("e^x = 5", &[root], Lang::En).unwrap();
        assert_eq!(plot.marks.len(), 1);
        assert!((plot.marks[0].0 - root).abs() < 1e-6);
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
