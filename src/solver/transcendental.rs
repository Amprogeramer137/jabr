//! Logarithmic, exponential and trigonometric equation solver.
//!
//! These equations need their own algebra: logarithms are combined and
//! exponentiated, exponentials are reduced to a polynomial in a common power,
//! and trigonometric equations are solved as general families with the period
//! written in terms of π.  Every candidate produced by a transformation is
//! checked in the original equation, so extraneous roots (for example a
//! negative argument of a logarithm) are rejected and reported.

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::engine::{self, Failure, Outcome, PolySolution, RootEntry};
use super::math;
use super::parser::{self, Const, Expr, Func};
use super::poly::{self, Poly};
use super::rational::{self, Rat};
use super::{Assignment, SolutionSet, Status, Step};
use crate::tr;

const LOG_FUNCS: &[Func] = &[Func::Log, Func::Ln, Func::Log2];
const TRIG_FUNCS: &[Func] = &[
    Func::Sin,
    Func::Cos,
    Func::Tan,
    Func::Cot,
    Func::Asin,
    Func::Acos,
    Func::Atan,
];

/// Entry point used by the main solver when the equation contains a
/// transcendental function, an irrational constant or a variable exponent.
pub(super) fn solve(
    lhs: &Expr,
    rhs: &Expr,
    variable: &str,
    normalized: &str,
) -> Result<Outcome, Failure> {
    let has_trig = lhs.contains_func(TRIG_FUNCS) || rhs.contains_func(TRIG_FUNCS);
    let has_log = lhs.contains_func(LOG_FUNCS) || rhs.contains_func(LOG_FUNCS);

    if has_trig {
        if let Some(result) = try_solve_trig(lhs, rhs, variable, normalized) {
            return result;
        }
        if !has_log && let Some(result) = numeric_fallback(lhs, rhs, variable, normalized) {
            return result;
        }
        return Err(Failure::unsupported(
            tr!(
                fa: "این معادلهٔ مثلثاتی با شکل‌های پشتیبانی‌شدهٔ این نسخه جور نیست.",
                en: "This trigonometric equation is not in one of the forms this version solves."
            ),
            tr!(
                fa: "معادله‌هایی مانند sin(x) = 1/2، cos(2x) = 0، tan(x) = 1، 2sin^2(x) - 3sin(x) + 1 = 0 یا sin(x) + cos(x) = 1 را امتحان کنید.",
                en: "Try equations such as sin(x) = 1/2, cos(2x) = 0, tan(x) = 1, 2sin^2(x) - 3sin(x) + 1 = 0 or sin(x) + cos(x) = 1."
            ),
        ));
    }

    if let Some(result) = try_solve_log(lhs, rhs, variable, normalized) {
        return result;
    }
    if let Some(result) = try_solve_exp(lhs, rhs, variable, normalized) {
        return result;
    }
    if let Some(result) = numeric_fallback(lhs, rhs, variable, normalized) {
        return result;
    }
    Err(Failure::unsupported(
        tr!(
            fa: "این معادلهٔ غیرجبری با روش‌های این نسخه حل نشد.",
            en: "This transcendental equation could not be solved with the methods in this version."
        ),
        tr!(
            fa: "معادله‌هایی مانند log(x) = 2، ln(x) + ln(x - 1) = ln(2)، 2^x = 8، 4^x - 3·2^x + 2 = 0 را امتحان کنید.",
            en: "Try equations such as log(x) = 2, ln(x) + ln(x - 1) = ln(2), 2^x = 8 or 4^x - 3*2^x + 2 = 0."
        ),
    ))
}

// ------------------------------------------------------------- utilities ---

fn normalized_text(normalized: &str) -> Option<String> {
    let trimmed = normalized.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn flatten_sum(expr: &Expr, sign: i32, out: &mut Vec<(i32, Expr)>) {
    match expr {
        Expr::Add(items) => {
            for item in items {
                flatten_sum(item, sign, out);
            }
        }
        Expr::Sub(a, b) => {
            flatten_sum(a, sign, out);
            flatten_sum(b, -sign, out);
        }
        Expr::Neg(inner) => flatten_sum(inner, -sign, out),
        other => out.push((sign, other.clone())),
    }
}

fn const_rat(expr: &Expr) -> Option<Rat> {
    parser::eval_constant(expr).ok()
}

pub(super) fn eval_constant_f64(expr: &Expr) -> Option<f64> {
    const_f64(expr)
}

fn const_f64(expr: &Expr) -> Option<f64> {
    let value = match expr {
        Expr::Num(value) => rational::to_f64(value),
        Expr::Const(c) => c.value(),
        Expr::Var(_) => return None,
        Expr::Neg(inner) => -const_f64(inner)?,
        Expr::Add(items) => {
            let mut sum = 0.0;
            for item in items {
                sum += const_f64(item)?;
            }
            sum
        }
        Expr::Sub(a, b) => const_f64(a)? - const_f64(b)?,
        Expr::Mul(items) => {
            let mut product = 1.0;
            for item in items {
                product *= const_f64(item)?;
            }
            product
        }
        Expr::Div(a, b) => {
            let denominator = const_f64(b)?;
            if denominator == 0.0 {
                return None;
            }
            const_f64(a)? / denominator
        }
        Expr::Pow(base, exponent) => const_f64(base)?.powf(const_f64(exponent)?),
        Expr::Sqrt(inner) => {
            let value = const_f64(inner)?;
            if value < 0.0 {
                return None;
            }
            value.sqrt()
        }
        Expr::Func(func, inner) => func.eval(const_f64(inner)?)?,
    };
    value.is_finite().then_some(value)
}

fn rat_pow_int(base: &Rat, exponent: i32) -> Rat {
    if exponent >= 0 {
        rational::pow(base, exponent as u32)
    } else {
        rational::one() / rational::pow(base, (-exponent) as u32)
    }
}

/// Exact rational `n`-th root, when it exists.
fn rational_nth_root(value: &Rat, degree: u32) -> Option<Rat> {
    if degree == 0 {
        return None;
    }
    if value.is_zero() {
        return Some(rational::zero());
    }
    if value.is_negative() {
        return None;
    }
    let numerator = integer_nth_root(value.numer().to_u64()?, degree)?;
    let denominator = integer_nth_root(value.denom().to_u64()?, degree)?;
    Some(Rat::new(BigInt::from(numerator), BigInt::from(denominator)))
}

fn integer_nth_root(n: u64, degree: u32) -> Option<u64> {
    if n == 1 {
        return Some(1);
    }
    let mut remaining = n;
    let mut root = 1u64;
    let mut factor = 2u64;
    while factor * factor <= remaining {
        if remaining.is_multiple_of(factor) {
            let mut count = 0u32;
            while remaining.is_multiple_of(factor) {
                remaining /= factor;
                count += 1;
            }
            if !count.is_multiple_of(degree) {
                return None;
            }
            root = root.checked_mul(factor.pow(count / degree))?;
        }
        factor = if factor == 2 { 3 } else { factor + 2 };
    }
    if remaining > 1 {
        if degree != 1 {
            return None;
        }
        root = root.checked_mul(remaining)?;
    }
    Some(root)
}

/// Smallest positive integer `m` with `base^m = value`, if one exists.
fn exact_power_int(base: &Rat, value: &Rat) -> Option<i32> {
    if value.is_one() {
        return Some(0);
    }
    (-32..=32).find(|&exponent| exponent != 0 && rat_pow_int(base, exponent) == *value)
}

/// Rational exponent `p/q` with `base^(p/q) = value`, if one exists.
fn exact_rational_power(base: &Rat, value: &Rat) -> Option<Rat> {
    if value.is_one() {
        return Some(rational::zero());
    }
    for degree in 1..=8u32 {
        if let Some(root) = rational_nth_root(base, degree)
            && let Some(exponent) = exact_power_int(&root, value)
        {
            return Some(Rat::new(BigInt::from(exponent), BigInt::from(degree)));
        }
    }
    None
}

/// Find a common rational base `g` and integer exponents `m_i` such that
/// `bases[i] = g^(m_i)`.
fn common_base(bases: &[Rat]) -> Option<(Rat, Vec<i32>)> {
    if bases.is_empty() {
        return None;
    }
    let smallest = bases
        .iter()
        .min_by(|a, b| rational::to_f64(a).total_cmp(&rational::to_f64(b)))?
        .clone();
    for degree in 1..=16u32 {
        let Some(candidate) = rational_nth_root(&smallest, degree) else {
            continue;
        };
        if candidate.is_one() {
            continue;
        }
        let mut exponents = Vec::with_capacity(bases.len());
        let mut ok = true;
        for base in bases {
            match exact_power_int(&candidate, base) {
                Some(exponent) => exponents.push(exponent),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            return Some((candidate, exponents));
        }
    }
    None
}

// ----------------------------------------------------------- formatting ---

pub(super) fn fmt_f64(value: f64) -> String {
    if !value.is_finite() {
        return "\u{221e}".to_string();
    }
    if value.abs() < 1e-12 {
        return "0".to_string();
    }
    let mut text = format!("{value:.6}");
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if text == "-0" { "0".to_string() } else { text }
}

fn format_pi_ratio(value: &Rat) -> String {
    if value.is_zero() {
        return "0".to_string();
    }
    let negative = value.is_negative();
    let abs = rational::abs(value);
    let numerator = abs.numer();
    let denominator = abs.denom();
    let one = BigInt::one();
    let body = if *denominator == one {
        if *numerator == one {
            "π".to_string()
        } else {
            format!("{numerator}π")
        }
    } else if *numerator == one {
        format!("π/{denominator}")
    } else {
        format!("{numerator}π/{denominator}")
    };
    if negative { format!("-{body}") } else { body }
}

fn format_affine_pi(pi: &Rat, constant: &Rat) -> String {
    if pi.is_zero() {
        return rational::plain(constant);
    }
    let head = format_pi_ratio(pi);
    if constant.is_zero() {
        head
    } else if constant.is_positive() {
        format!("{head} + {}", rational::plain(constant))
    } else {
        format!("{head} - {}", rational::plain(&rational::abs(constant)))
    }
}

fn format_k_pi(coefficient: &Rat) -> String {
    if coefficient.is_zero() {
        return "0".to_string();
    }
    let negative = coefficient.is_negative();
    let abs = rational::abs(coefficient);
    let numerator = abs.numer();
    let denominator = abs.denom();
    let one = BigInt::one();
    let body = if *denominator == one {
        if *numerator == one {
            "kπ".to_string()
        } else {
            format!("{numerator}kπ")
        }
    } else if *numerator == one {
        format!("kπ/{denominator}")
    } else {
        format!("{numerator}kπ/{denominator}")
    };
    if negative { format!("-{body}") } else { body }
}

fn format_family(offset_pi: &Rat, offset_constant: &Rat, period_pi: &Rat) -> String {
    let period = if period_pi.is_negative() {
        -period_pi.clone()
    } else {
        period_pi.clone()
    };
    let offset = format_affine_pi(offset_pi, offset_constant);
    let period_term = format_k_pi(&period);
    if offset == "0" {
        period_term
    } else {
        format!("{offset} + {period_term}")
    }
}

fn format_numeric_family(offset: f64, period_pi: &Rat) -> String {
    let period = if period_pi.is_negative() {
        -period_pi.clone()
    } else {
        period_pi.clone()
    };
    let period_term = format_k_pi(&period);
    let offset_text = fmt_f64(offset);
    if offset_text == "0" {
        period_term
    } else {
        format!("{offset_text} + {period_term}")
    }
}

fn assignment(
    variable: &str,
    plain: String,
    approx: Vec<String>,
    approximate: bool,
    numeric: Option<f64>,
) -> Assignment {
    let latex = plain.replace('π', "\\pi ");
    Assignment {
        variable: variable.to_string(),
        exact: math::text(plain.clone()),
        plain,
        latex,
        approx,
        complex: false,
        approximate,
        numeric,
        multiplicity: None,
    }
}

fn headline_for_count(count: usize, approximate: bool) -> String {
    if approximate {
        if count == 1 {
            tr!(
                fa: "یک جواب تقریبی",
                en: "One approximate solution"
            )
            .to_string()
        } else {
            tr!(
                fa: format!("{count} جواب تقریبی"),
                en: format!("{count} approximate solutions")
            )
        }
    } else if count == 1 {
        tr!(fa: "یک جواب حقیقی", en: "One real solution").to_string()
    } else {
        tr!(
            fa: format!("{count} جواب حقیقی"),
            en: format!("{count} real solutions")
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn make_outcome(
    category: String,
    headline: String,
    assignments: Vec<Assignment>,
    steps: Vec<Step>,
    warnings: Vec<String>,
    approximate: bool,
    normalized: &str,
    message: Option<String>,
) -> Outcome {
    Outcome {
        category,
        status: Status::Solved,
        headline,
        message,
        hint: None,
        complex: false,
        approximate,
        solutions: vec![SolutionSet { assignments }],
        steps,
        warnings,
        normalized: normalized_text(normalized),
    }
}

/// Solve a polynomial with the main engine and wrap the result.
fn poly_outcome(
    polynomial: &Poly,
    variable: &str,
    category: &str,
    prefix_steps: Vec<Step>,
    mut warnings: Vec<String>,
    normalized: &str,
) -> Result<Outcome, Failure> {
    if polynomial.is_zero() {
        return Err(Failure::infinite(tr!(
            fa: "دو طرف به یک عبارت یکسان ساده می‌شوند، پس هر مقدار مجاز متغیر جواب است.",
            en: "Both sides simplify to the same expression, so every allowed value of the variable is a solution."
        ))
        .with_category(category)
        .with_steps(prefix_steps));
    }
    let solution: PolySolution = engine::solve_polynomial(polynomial, variable)?;
    let mut steps = prefix_steps;
    steps.extend(solution.steps.clone());
    warnings.extend(solution.warnings.clone());
    if !solution.complete {
        return Err(Failure::unsupported(
            tr!(
                fa: "معادله به چندجمله‌ای‌ای رسید که دقیق تجزیه نشد.",
                en: "The equation reduced to a polynomial that could not be factored exactly."
            ),
            tr!(
                fa: "این حل‌کننده چندجمله‌ای‌های خطی، درجه دوم و تجزیه‌پذیر را دقیق حل می‌کند.",
                en: "This solver handles linear, quadratic and factorable polynomials exactly."
            ),
        )
        .with_category(category)
        .with_steps(steps)
        .with_warnings(warnings));
    }
    if solution.roots.is_empty() && solution.pair.is_none() {
        return Err(Failure::no_solution(tr!(
            fa: "معادلهٔ حاصل جواب حقیقی ندارد.",
            en: "The resulting equation has no real solution."
        ))
        .with_category(category)
        .with_steps(steps)
        .with_warnings(warnings));
    }
    let assignments = engine::build_assignments(&solution.roots, solution.pair.as_ref(), variable);
    let approximate = solution.approximate;
    let headline = headline_for_count(assignments.len(), approximate);
    Ok(make_outcome(
        category.to_string(),
        headline,
        assignments,
        steps,
        warnings,
        approximate,
        normalized,
        None,
    ))
}

/// Solve `a·x + b = target` for `x` and present the symbolic answer.
#[allow(clippy::too_many_arguments)]
fn symbolic_linear_solution(
    target: &str,
    target_value: f64,
    a: &Rat,
    b: &Rat,
    variable: &str,
    category: &str,
    normalized: &str,
    steps: Vec<Step>,
) -> Result<Outcome, Failure> {
    if a.is_zero() {
        return Err(Failure::no_solution(tr!(
            fa: "ضریب متغیر صفر است، پس معادله جوابی ندارد.",
            en: "The coefficient of the variable is zero, so the equation has no solution."
        ))
        .with_category(category));
    }
    let a_f64 = rational::to_f64(a);
    let b_f64 = rational::to_f64(b);
    let value = (target_value - b_f64) / a_f64;
    let numerator = if b.is_zero() {
        target.to_string()
    } else if b.is_positive() {
        format!("{target} - {}", rational::plain(b))
    } else {
        format!("{target} + {}", rational::plain(&rational::abs(b)))
    };
    let plain = if a.is_one() {
        numerator
    } else if *a == rational::int(-1) {
        format!("-({numerator})")
    } else {
        format!("({numerator})/{}", rational::plain(a))
    };
    let assignment = assignment(variable, plain, vec![fmt_f64(value)], false, Some(value));
    Ok(make_outcome(
        category.to_string(),
        tr!(fa: "جواب دقیق", en: "Exact solution").to_string(),
        vec![assignment],
        steps,
        Vec::new(),
        false,
        normalized,
        None,
    ))
}

// ------------------------------------------------------------- logarithms ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LogBase {
    Ten,
    E,
    Two,
}

impl LogBase {
    fn from_func(func: Func) -> Option<Self> {
        match func {
            Func::Log => Some(LogBase::Ten),
            Func::Ln => Some(LogBase::E),
            Func::Log2 => Some(LogBase::Two),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
struct LogTerm {
    coeff: Rat,
    base: LogBase,
    arg: Expr,
}

fn extract_log_term(expr: &Expr, sign: i32) -> Option<LogTerm> {
    match expr {
        Expr::Func(func, arg) => {
            let base = LogBase::from_func(*func)?;
            Some(LogTerm {
                coeff: rational::int(i64::from(sign)),
                base,
                arg: arg.as_ref().clone(),
            })
        }
        Expr::Neg(inner) => extract_log_term(inner, -sign),
        Expr::Mul(items) => {
            let mut log_index = None;
            for (index, item) in items.iter().enumerate() {
                if item.contains_func(LOG_FUNCS) {
                    if log_index.is_some() {
                        return None;
                    }
                    log_index = Some(index);
                }
            }
            let index = log_index?;
            let mut coefficient = rational::int(i64::from(sign));
            for (other_index, item) in items.iter().enumerate() {
                if other_index == index {
                    continue;
                }
                coefficient *= const_rat(item)?;
            }
            let mut term = extract_log_term(&items[index], 1)?;
            term.coeff *= coefficient;
            Some(term)
        }
        Expr::Div(numerator, denominator) => {
            if denominator.contains_func(LOG_FUNCS) || denominator.contains_var() {
                return None;
            }
            let divisor = const_rat(denominator)?;
            if divisor.is_zero() {
                return None;
            }
            let mut term = extract_log_term(numerator, sign)?;
            term.coeff /= divisor;
            Some(term)
        }
        _ => None,
    }
}

fn try_solve_log(
    lhs: &Expr,
    rhs: &Expr,
    variable: &str,
    normalized: &str,
) -> Option<Result<Outcome, Failure>> {
    let difference = Expr::Sub(Box::new(lhs.clone()), Box::new(rhs.clone()));
    let mut terms = Vec::new();
    flatten_sum(&difference, 1, &mut terms);

    let mut logs: Vec<LogTerm> = Vec::new();
    let mut constant = rational::zero();
    for (sign, term) in &terms {
        if term.contains_func(LOG_FUNCS) {
            logs.push(extract_log_term(term, *sign)?);
        } else if !term.contains_var() {
            let value = const_rat(term)?;
            constant += if *sign > 0 { value } else { -value };
        } else {
            // A variable outside every logarithm: not a pure log equation.
            return None;
        }
    }
    if logs.is_empty() {
        return None;
    }
    let base = logs[0].base;
    if logs.iter().any(|term| term.base != base) {
        return None;
    }

    let rhs_exponent = -constant;
    if rhs_exponent.abs() > rational::int(64) {
        return None;
    }

    // Natural logarithms with an irrational right-hand side: only a single
    // first-degree logarithm can be written in closed form.
    if base == LogBase::E && !rhs_exponent.is_zero() {
        if logs.len() != 1 || logs[0].coeff != rational::one() {
            return None;
        }
        let (a, b) = linear_rat(&logs[0].arg, variable)?;
        let power = &rhs_exponent;
        let target = format_e_power(power);
        let target_value = rational::to_f64(power).exp();
        let steps = vec![
            Step::new(tr!(
                fa: "معادلهٔ لگاریتمی را بشناسید",
                en: "Recognise the logarithmic equation"
            ))
            .detail(tr!(
                fa: "یک لگاریتم طبیعی تنها داریم؛ آن را جدا می‌کنیم و دو طرف را به صورت توانی با پایهٔ e می‌نویسیم.",
                en: "There is a single natural logarithm. Isolate it and rewrite both sides as powers of e."
            )),
            Step::new(tr!(
                fa: "صورت توانی را جایگزین کنید",
                en: "Rewrite in exponential form"
            ))
            .detail(tr!(
                fa: format!(
                    "از تعریف لگاریتم استفاده کنید: ln(A) = c یعنی A = e^c، پس A = {}.",
                    target
                ),
                en: format!(
                    "Use the definition of a logarithm: ln(A) = c means A = e^c, so A = {}.",
                    target
                )
            )),
            Step::new(tr!(
                fa: "معادلهٔ حاصل را حل کنید",
                en: "Solve the resulting equation"
            ))
            .detail(tr!(
                fa: "عبارت داخل لگاریتم را با e^c برابر قرار دهید و متغیر را جدا کنید.",
                en: "Set the argument of the logarithm equal to e^c and isolate the variable."
            )),
        ];
        return Some(symbolic_linear_solution(
            &target,
            target_value,
            &a,
            &b,
            variable,
            tr!(fa: "معادلهٔ لگاریتمی", en: "Logarithmic equation"),
            normalized,
            steps,
        ));
    }

    // `to_integer()` truncates, so make sure the exponent really is an
    // integer before exponentiating.  A fractional right-hand side such as
    // log(x) = 1/2 falls back to the numeric solver instead.
    if !rhs_exponent.is_integer() {
        return None;
    }
    let rhs_exponent_int = rhs_exponent.to_integer().to_i32()?;
    let rhs_value = match base {
        LogBase::Ten => rat_pow_int(&rational::int(10), rhs_exponent_int),
        LogBase::Two => rat_pow_int(&rational::int(2), rhs_exponent_int),
        LogBase::E => rational::one(),
    };

    if !logs.iter().all(|term| term.coeff.is_integer()) {
        return None;
    }
    let mut product = engine::RatFunc {
        num: Poly::constant(rational::one()),
        den: Poly::constant(rational::one()),
    };
    for term in &logs {
        let function = match engine::to_ratfunc(&term.arg, variable) {
            Ok(function) => function,
            Err(_) => return None,
        };
        let exponent = term.coeff.to_integer().to_i32()?;
        if exponent.abs() > 16 {
            return None;
        }
        let powered = match function.pow(exponent) {
            Ok(powered) => powered,
            Err(_) => return None,
        };
        product = product.mul(&powered);
    }
    if product.den.is_zero() {
        return None;
    }

    // product = rhs  ⇔  num - rhs·den = 0
    let polynomial = product.num.sub(&product.den.scale(&rhs_value));
    let category = tr!(fa: "معادلهٔ لگاریتمی", en: "Logarithmic equation").to_string();

    let mut prefix_steps = vec![
        Step::new(tr!(
            fa: "لگاریتم‌ها را ترکیب کنید",
            en: "Combine the logarithms"
        ))
        .detail(tr!(
            fa: "همهٔ لگاریتم‌ها را با پایهٔ یکسان در یک طرف جمع کنید و از log(A) + log(B) = log(A·B) استفاده کنید.",
            en: "Gather logarithms of the same base on one side and use log(A) + log(B) = log(A·B)."
        )),
        Step::new(tr!(
            fa: "به صورت توانی بنویسید",
            en: "Rewrite in exponential form"
        ))
        .detail(tr!(
            fa: format!(
                "معادله به شکل log(X) = c درآمد؛ با تعریف لگاریتم X = b^c = {}.",
                rational::plain(&rhs_value)
            ),
            en: format!(
                "The equation now has the form log(X) = c; by definition X = b^c = {}.",
                rational::plain(&rhs_value)
            )
        ))
        .math(
            poly::equation_math(&polynomial, variable),
            poly::equation_latex(&polynomial, variable),
        ),
    ];

    let solution = match engine::solve_polynomial(&polynomial, variable) {
        Ok(solution) => solution,
        Err(_) => return None,
    };
    if !solution.complete {
        return None;
    }
    prefix_steps.extend(solution.steps.clone());

    let mut accepted: Vec<RootEntry> = Vec::new();
    let mut rejected: Vec<String> = Vec::new();
    let mut warnings = solution.warnings.clone();
    for entry in &solution.roots {
        let Some(value) = entry.real_value() else {
            rejected.push(tr!(
                fa: format!("{} (حقیقی نیست)", entry.plain()),
                en: format!("{} (not real)", entry.plain())
            ));
            continue;
        };
        let valid = match (
            engine::evaluate_expr_real(lhs, value, variable),
            engine::evaluate_expr_real(rhs, value, variable),
        ) {
            (Some(left), Some(right)) => {
                let scale = left.abs().max(right.abs()).max(1.0);
                (left - right).abs() <= 1e-7 * scale
            }
            _ => false,
        };
        if valid {
            accepted.push(entry.clone());
        } else {
            rejected.push(entry.plain());
        }
    }

    if !rejected.is_empty() {
        warnings.push(tr!(
            fa: format!(
                "کاندیدهای ردشده: {}. مقدار داخل هر لگاریتم باید مثبت باشد.",
                rejected.join("، ")
            ),
            en: format!(
                "Rejected candidate{}: {}. Every logarithm's argument must be positive.",
                if rejected.len() == 1 { "" } else { "s" },
                rejected.join(", ")
            )
        ));
        prefix_steps.push(
            Step::new(tr!(
                fa: "دامنه را بررسی کنید",
                en: "Check the domain"
            ))
            .detail(tr!(
                fa: format!(
                    "{} در معادلهٔ اصلی تعریف‌نشده است، چون آرگومان لگاریتم را نامثبت می‌کند.",
                    rejected.join("، ")
                ),
                en: format!(
                    "{} {} not valid in the original equation because {} a logarithm's argument non-positive.",
                    rejected.join(", "),
                    if rejected.len() == 1 { "is" } else { "are" },
                    if rejected.len() == 1 { "it makes" } else { "they make" }
                )
            )),
        );
    }

    if accepted.is_empty() {
        return Some(Err(Failure::no_solution(tr!(
            fa: "همهٔ کاندیدها خارج از دامنهٔ لگاریتم بودند، پس جوابی وجود ندارد.",
            en: "Every candidate was outside the domain of the logarithm, so there is no solution."
        ))
        .with_category(category)
        .with_steps(prefix_steps)
        .with_warnings(warnings)));
    }

    let assignments = engine::build_assignments(&accepted, None, variable);
    let approximate = solution.approximate;
    let headline = headline_for_count(assignments.len(), approximate);
    Some(Ok(make_outcome(
        category,
        headline,
        assignments,
        prefix_steps,
        warnings,
        approximate,
        normalized,
        None,
    )))
}

fn format_e_power(power: &Rat) -> String {
    if power.is_one() {
        "e".to_string()
    } else if *power == rational::int(-1) {
        "1/e".to_string()
    } else {
        format!("e^({})", rational::plain(power))
    }
}

// ------------------------------------------------------------ exponentials ---

#[derive(Clone, Debug, PartialEq)]
enum ExpBase {
    Num(Rat),
    E,
}

#[derive(Clone, Debug)]
struct ExpTerm {
    coeff: Rat,
    base: ExpBase,
    exponent: Expr,
}

fn is_exp_term(expr: &Expr) -> bool {
    match expr {
        Expr::Func(Func::Exp, inner) => inner.contains_var(),
        Expr::Pow(_, exponent) => exponent.contains_var(),
        Expr::Neg(inner) => is_exp_term(inner),
        Expr::Mul(items) => items.iter().any(is_exp_term),
        Expr::Div(numerator, denominator) => is_exp_term(numerator) || is_exp_term(denominator),
        _ => false,
    }
}

fn extract_exp_term(expr: &Expr, sign: i32) -> Option<ExpTerm> {
    match expr {
        Expr::Func(Func::Exp, inner) => Some(ExpTerm {
            coeff: rational::int(i64::from(sign)),
            base: ExpBase::E,
            exponent: inner.as_ref().clone(),
        }),
        Expr::Pow(base_expr, exponent) => {
            if !exponent.contains_var() {
                return None;
            }
            let base = match base_expr.as_ref() {
                Expr::Const(Const::E) => ExpBase::E,
                other if !other.contains_var() && !other.contains_transcendental() => {
                    let value = const_rat(other)?;
                    if value <= rational::zero() || value.is_one() {
                        return None;
                    }
                    ExpBase::Num(value)
                }
                _ => return None,
            };
            Some(ExpTerm {
                coeff: rational::int(i64::from(sign)),
                base,
                exponent: exponent.as_ref().clone(),
            })
        }
        Expr::Neg(inner) => extract_exp_term(inner, -sign),
        Expr::Mul(items) => {
            let mut exp_index = None;
            for (index, item) in items.iter().enumerate() {
                if is_exp_term(item) {
                    if exp_index.is_some() {
                        return None;
                    }
                    exp_index = Some(index);
                }
            }
            let index = exp_index?;
            let mut coefficient = rational::int(i64::from(sign));
            for (other_index, item) in items.iter().enumerate() {
                if other_index == index {
                    continue;
                }
                coefficient *= const_rat(item)?;
            }
            let mut term = extract_exp_term(&items[index], 1)?;
            term.coeff *= coefficient;
            Some(term)
        }
        Expr::Div(numerator, denominator) => {
            if is_exp_term(denominator) || denominator.contains_var() {
                return None;
            }
            let divisor = const_rat(denominator)?;
            if divisor.is_zero() {
                return None;
            }
            let mut term = extract_exp_term(numerator, sign)?;
            term.coeff /= divisor;
            Some(term)
        }
        _ => None,
    }
}

fn try_solve_exp(
    lhs: &Expr,
    rhs: &Expr,
    variable: &str,
    normalized: &str,
) -> Option<Result<Outcome, Failure>> {
    let difference = Expr::Sub(Box::new(lhs.clone()), Box::new(rhs.clone()));
    let mut terms = Vec::new();
    flatten_sum(&difference, 1, &mut terms);

    let mut exponentials: Vec<ExpTerm> = Vec::new();
    let mut constant = rational::zero();
    for (sign, term) in &terms {
        if is_exp_term(term) {
            exponentials.push(extract_exp_term(term, *sign)?);
        } else if !term.contains_var() {
            let value = const_rat(term)?;
            constant += if *sign > 0 { value } else { -value };
        } else {
            return None;
        }
    }
    if exponentials.is_empty() {
        return None;
    }
    let category = tr!(fa: "معادلهٔ نمایی", en: "Exponential equation").to_string();

    // The same base on both sides: g^A = g^B  →  A = B (g > 0).  This keeps
    // equations such as e^x = e^3 exact instead of numeric.
    if constant.is_zero() && exponentials.len() == 2 {
        let first = &exponentials[0];
        let second = &exponentials[1];
        if first.base == second.base && first.coeff == -&second.coeff && !first.coeff.is_zero() {
            let (a1, b1) = linear_rat(&first.exponent, variable)?;
            let (a2, b2) = linear_rat(&second.exponent, variable)?;
            let a = &a1 - &a2;
            let b = &b1 - &b2;
            if !a.is_zero() {
                let polynomial = Poly::from_coeffs(vec![b, a]);
                let steps = vec![
                    Step::new(tr!(
                        fa: "پایه‌ها را یکسان کنید",
                        en: "Match the bases"
                    ))
                    .detail(tr!(
                        fa: "دو طرف توانی با پایهٔ یکسان هستند، پس توان‌ها باید برابر باشند.",
                        en: "Both sides are powers of the same base, so their exponents must be equal."
                    )),
                    Step::new(tr!(
                        fa: "توان‌ها را برابر قرار دهید",
                        en: "Equate the exponents"
                    ))
                    .detail(tr!(
                        fa: "از g^A = g^B نتیجه می‌شود A = B؛ سپس معادلهٔ خطی حاصل را حل کنید.",
                        en: "From g^A = g^B it follows that A = B; solve the resulting linear equation."
                    )),
                ];
                return Some(poly_outcome(
                    &polynomial,
                    variable,
                    &category,
                    steps,
                    Vec::new(),
                    normalized,
                ));
            }
        }
    }

    // One exponential term: c·b^(f(x)) + k = 0  →  b^(f(x)) = -k/c.
    if exponentials.len() == 1 {
        let term = &exponentials[0];
        let value = -constant.clone() / term.coeff.clone();
        if !value.is_positive() {
            return Some(Err(Failure::no_solution(tr!(
                fa: "طرف دیگر معادله نامثبت است و یک توان با پایهٔ مثبت هرگز منفی یا صفر نمی‌شود.",
                en: "The other side is not positive, and a positive base raised to any power is never negative or zero."
            ))
            .with_category(category)));
        }
        let (a, b) = linear_rat(&term.exponent, variable)?;
        match &term.base {
            ExpBase::E => {
                if value.is_one() {
                    // e^(a x + b) = 1  →  a x + b = 0
                    let polynomial = Poly::from_coeffs(vec![b.clone(), a.clone()]);
                    let steps = vec![
                        Step::new(tr!(
                            fa: "معادلهٔ نمایی را بشناسید",
                            en: "Recognise the exponential equation"
                        ))
                        .detail(tr!(
                            fa: "یک جملهٔ نمایی با پایهٔ e داریم؛ آن را جدا می‌کنیم.",
                            en: "There is a single exponential term with base e; isolate it."
                        )),
                        Step::new(tr!(
                            fa: "توان‌ها را برابر قرار دهید",
                            en: "Equate the exponents"
                        ))
                        .detail(tr!(
                            fa: "چون e^u = 1 = e^0 است، توان باید صفر باشد.",
                            en: "Since e^u = 1 = e^0, the exponent must be zero."
                        )),
                    ];
                    return Some(poly_outcome(
                        &polynomial,
                        variable,
                        &category,
                        steps,
                        Vec::new(),
                        normalized,
                    ));
                }
                let target = format!("ln({})", rational::plain(&value));
                let target_value = rational::to_f64(&value).ln();
                let steps = vec![
                    Step::new(tr!(
                        fa: "معادلهٔ نمایی را بشناسید",
                        en: "Recognise the exponential equation"
                    ))
                    .detail(tr!(
                        fa: "یک جملهٔ نمایی با پایهٔ e داریم؛ آن را جدا می‌کنیم.",
                        en: "There is a single exponential term with base e; isolate it."
                    )),
                    Step::new(tr!(
                        fa: "از دو طرف لگاریتم طبیعی بگیرید",
                        en: "Take the natural logarithm of both sides"
                    ))
                    .detail(tr!(
                        fa: format!(
                            "لگاریتم طبیعی و توان e یکدیگر را خنثی می‌کنند: توان = {}.",
                            target
                        ),
                        en: format!(
                            "The natural logarithm undoes the power of e: the exponent equals {}.",
                            target
                        )
                    )),
                ];
                return Some(symbolic_linear_solution(
                    &target,
                    target_value,
                    &a,
                    &b,
                    variable,
                    &category,
                    normalized,
                    steps,
                ));
            }
            ExpBase::Num(base) => {
                if let Some(exponent) = exact_rational_power(base, &value) {
                    let polynomial = Poly::from_coeffs(vec![&b - &exponent, a.clone()]);
                    let steps = vec![
                        Step::new(tr!(
                            fa: "معادلهٔ نمایی را بشناسید",
                            en: "Recognise the exponential equation"
                        ))
                        .detail(tr!(
                            fa: "یک جملهٔ نمایی داریم؛ آن را جدا می‌کنیم.",
                            en: "There is a single exponential term; isolate it."
                        )),
                        Step::new(tr!(
                            fa: "دو طرف را با پایهٔ یکسان بنویسید",
                            en: "Write both sides with the same base"
                        ))
                        .detail(tr!(
                            fa: format!(
                                "{} را می‌توان به صورت ({})^{} نوشت، پس توان‌ها برابر می‌شوند.",
                                rational::plain(&value),
                                rational::plain(base),
                                rational::plain(&exponent)
                            ),
                            en: format!(
                                "{} can be written as ({})^{}, so the exponents are equal.",
                                rational::plain(&value),
                                rational::plain(base),
                                rational::plain(&exponent)
                            )
                        )),
                    ];
                    return Some(poly_outcome(
                        &polynomial,
                        variable,
                        &category,
                        steps,
                        Vec::new(),
                        normalized,
                    ));
                }
                let target = format_log_base(base, &rational::plain(&value));
                let target_value = rational::to_f64(&value).ln() / rational::to_f64(base).ln();
                let steps = vec![
                    Step::new(tr!(
                        fa: "معادلهٔ نمایی را بشناسید",
                        en: "Recognise the exponential equation"
                    ))
                    .detail(tr!(
                        fa: "یک جملهٔ نمایی داریم؛ آن را جدا می‌کنیم.",
                        en: "There is a single exponential term; isolate it."
                    )),
                    Step::new(tr!(
                        fa: "از دو طرف لگاریتم بگیرید",
                        en: "Take logarithms of both sides"
                    ))
                    .detail(tr!(
                        fa: format!(
                            "توان را پایین می‌آوریم: توان = {}. این مقدار فرم بستهٔ دقیق دارد و تقریب اعشاری آن هم نمایش داده می‌شود.",
                            target
                        ),
                        en: format!(
                            "Bring the exponent down: the exponent equals {}. This is an exact closed form, and its decimal approximation is shown too.",
                            target
                        )
                    )),
                ];
                return Some(symbolic_linear_solution(
                    &target,
                    target_value,
                    &a,
                    &b,
                    variable,
                    &category,
                    normalized,
                    steps,
                ));
            }
        }
    }

    // Several exponential terms: try to write the equation as a polynomial in
    // a common power u = g^x.
    let mut all_e = true;
    let mut numeric_bases = Vec::new();
    for term in &exponentials {
        match &term.base {
            ExpBase::E => {}
            ExpBase::Num(value) => {
                all_e = false;
                numeric_bases.push(value.clone());
            }
        }
    }
    let (base_rat, exponents_for_bases): (Option<Rat>, Vec<i32>) = if all_e {
        (None, vec![1; exponentials.len()])
    } else {
        let (common, exps) = common_base(&numeric_bases)?;
        // Map each term's base to its exponent in the common base.
        let mut mapped = Vec::with_capacity(exponentials.len());
        for (next_numeric, term) in exponentials.iter().enumerate() {
            if matches!(term.base, ExpBase::E) {
                return None;
            }
            mapped.push(exps[next_numeric]);
        }
        (Some(common), mapped)
    };

    // Build a Laurent polynomial in u = g^x.  Negative powers (for example
    // e^x + e^(-x) = 2 or 2^x + 2^(-x) = 3) are shifted up by multiplying by
    // a power of u, which is safe because u is always strictly positive.
    const DEGREE_LIMIT: i32 = 16;
    let width = (2 * DEGREE_LIMIT + 1) as usize;
    let mut coefficients: Vec<Rat> = vec![rational::zero(); width];
    for (index, term) in exponentials.iter().enumerate() {
        let (a, b) = linear_rat(&term.exponent, variable)?;
        let multiplier = rational::int(i64::from(exponents_for_bases[index]));
        let degree = &a * &multiplier;
        if !degree.is_integer() {
            return None;
        }
        let degree_i32 = degree.to_integer().to_i32()?;
        if !(-DEGREE_LIMIT..=DEGREE_LIMIT).contains(&degree_i32) {
            return None;
        }
        let offset = &b * &multiplier;
        if !offset.is_integer() {
            return None;
        }
        let offset_i32 = offset.to_integer().to_i32()?;
        let factor = match &base_rat {
            Some(base) => rat_pow_int(base, offset_i32),
            None => {
                if offset_i32 != 0 {
                    return None;
                }
                rational::one()
            }
        };
        coefficients[(degree_i32 + DEGREE_LIMIT) as usize] += &term.coeff * factor;
    }
    coefficients[DEGREE_LIMIT as usize] += constant;
    let low = coefficients.iter().position(|c| !c.is_zero());
    let high = coefficients.iter().rposition(|c| !c.is_zero());
    let (Some(low), Some(high)) = (low, high) else {
        return Some(Err(Failure::infinite(tr!(
            fa: "دو طرف به یک عبارت یکسان ساده می‌شوند، پس هر مقدار حقیقی متغیر جواب است.",
            en: "Both sides simplify to the same expression, so every real value of the variable is a solution."
        ))
        .with_category(category)));
    };
    let shifted = coefficients[low..=high].to_vec();
    let polynomial = Poly::from_coeffs(shifted);

    let solution = match engine::solve_polynomial(&polynomial, "u") {
        Ok(solution) => solution,
        Err(_) => return None,
    };
    if !solution.complete {
        return None;
    }

    let mut steps = vec![
        Step::new(tr!(
            fa: "پایه‌ها را یکسان کنید",
            en: "Rewrite with a common base"
        ))
        .detail(match &base_rat {
            Some(base) => tr!(
                fa: format!(
                    "همهٔ پایه‌ها توان‌هایی از {} هستند؛ پس توان‌ها را یکی می‌کنیم و هر جمله را به صورت توانی از {} می‌نویسیم.",
                    rational::plain(base),
                    rational::plain(base)
                ),
                en: format!(
                    "All bases are powers of {}; rewrite each term as a power of {}.",
                    rational::plain(base),
                    rational::plain(base)
                )
            ),
            None => tr!(
                fa: "همهٔ پایه‌ها e هستند؛ توان‌ها را برحسب e^x مرتب می‌کنیم.".to_string(),
                en: "All bases are e; group the exponents in terms of e^x.".to_string()
            ),
        }),
        Step::new(tr!(
            fa: "تغییر متغیر بدهید",
            en: "Substitute a new variable"
        ))
        .detail(match &base_rat {
            Some(base) => tr!(
                fa: format!("قرار دهید u = {0}^x؛ با ساده‌کردن توان‌های u (که همیشه مثبت است) معادله به یک چندجمله‌ای برحسب u تبدیل می‌شود.", rational::plain(base)),
                en: format!("Let u = {0}^x; simplifying the powers of u (always positive) turns the equation into a polynomial in u.", rational::plain(base))
            ),
            None => tr!(
                fa: "قرار دهید u = e^x؛ با ساده‌کردن توان‌های u (که همیشه مثبت است) معادله به یک چندجمله‌ای برحسب u تبدیل می‌شود.".to_string(),
                en: "Let u = e^x; simplifying the powers of u (always positive) turns the equation into a polynomial in u.".to_string()
            ),
        })
        .math(
            poly::equation_math(&polynomial, "u"),
            poly::equation_latex(&polynomial, "u"),
        ),
    ];
    steps.extend(solution.steps.clone());
    steps.push(
        Step::new(tr!(
            fa: "برای x حل کنید",
            en: "Solve for x"
        ))
        .detail(tr!(
            fa: "برای هر ریشهٔ مثبت u، معادلهٔ g^x = u را حل کنید؛ ریشه‌های نامثبت کنار گذاشته می‌شوند چون g^x همیشه مثبت است.",
            en: "For each positive root u, solve g^x = u; non-positive roots are discarded because g^x is always positive."
        )),
    );

    let mut assignments: Vec<Assignment> = Vec::new();
    let mut warnings = solution.warnings.clone();
    let mut rejected = Vec::new();
    let mut any_approximate = solution.approximate;
    for entry in &solution.roots {
        let Some(value) = entry.real_value() else {
            rejected.push(tr!(
                fa: format!("{} (مختلط)", entry.plain()),
                en: format!("{} (complex)", entry.plain())
            ));
            continue;
        };
        if value <= 1e-12 {
            rejected.push(format!("u = {} (≤ 0)", entry.plain()));
            continue;
        }
        let (root_expr, root_value, exact_rational_root, approximate_root) = match entry.surd() {
            Some(surd) if surd.is_rational() => {
                let rational_value = surd.value();
                (
                    rational::plain(&rational_value),
                    value,
                    Some(rational_value),
                    false,
                )
            }
            Some(_) => (entry.plain(), value, None, false),
            None => (fmt_f64(value), value, None, true),
        };
        if let Some(rational_root) = &exact_rational_root {
            if let Some(base) = &base_rat
                && let Some(exponent) = exact_rational_power(base, rational_root)
            {
                assignments.push(assignment(
                    variable,
                    rational::plain(&exponent),
                    Vec::new(),
                    false,
                    Some(rational::to_f64(&exponent)),
                ));
                continue;
            }
            if rational_root.is_one() {
                assignments.push(assignment(
                    variable,
                    "0".to_string(),
                    Vec::new(),
                    false,
                    Some(0.0),
                ));
                continue;
            }
        }
        if base_rat.is_none() && root_value == 1.0 {
            assignments.push(assignment(
                variable,
                "0".to_string(),
                Vec::new(),
                false,
                Some(0.0),
            ));
            continue;
        }
        let target = match &base_rat {
            Some(base) => format_log_base(base, &root_expr),
            None => format!("ln({root_expr})"),
        };
        let target_value = match &base_rat {
            Some(base) => root_value.ln() / rational::to_f64(base).ln(),
            None => root_value.ln(),
        };
        if approximate_root {
            any_approximate = true;
        }
        assignments.push(assignment(
            variable,
            target,
            vec![fmt_f64(target_value)],
            approximate_root,
            Some(target_value),
        ));
    }

    if !rejected.is_empty() {
        warnings.push(tr!(
            fa: format!(
                "ریشه‌های نامثبت یا مختلط u کنار گذاشته شدند: {}.",
                rejected.join("، ")
            ),
            en: format!(
                "Non-positive or complex roots for u were discarded: {}.",
                rejected.join(", ")
            )
        ));
    }

    if assignments.is_empty() {
        return Some(Err(Failure::no_solution(tr!(
            fa: "معادلهٔ حاصل برای u هیچ ریشهٔ مثبتی ندارد، پس معادلهٔ نمایی جواب حقیقی ندارد.",
            en: "The polynomial for u has no positive root, so the exponential equation has no real solution."
        ))
        .with_category(category)
        .with_steps(steps)
        .with_warnings(warnings)));
    }

    let headline = if any_approximate {
        tr!(fa: "جواب تقریبی", en: "Approximate solution").to_string()
    } else {
        tr!(fa: "جواب دقیق", en: "Exact solution").to_string()
    };
    Some(Ok(make_outcome(
        category,
        headline,
        assignments,
        steps,
        warnings,
        any_approximate,
        normalized,
        None,
    )))
}

fn format_log_base(base: &Rat, argument: &str) -> String {
    if *base == rational::int(10) {
        format!("log({argument})")
    } else if *base == rational::int(2) {
        format!("log2({argument})")
    } else {
        format!("log({argument})/log({})", rational::plain(base))
    }
}

// --------------------------------------------------------------- linear ---

/// An affine expression `a·x + b + p·π` with rational coefficients.
#[derive(Clone, Debug, PartialEq)]
struct LinearPi {
    a: Rat,
    b: Rat,
    p: Rat,
}

impl LinearPi {
    fn constant(value: Rat) -> Self {
        Self {
            a: rational::zero(),
            b: value,
            p: rational::zero(),
        }
    }

    fn is_constant(&self) -> bool {
        self.a.is_zero() && self.p.is_zero()
    }

    fn add(&self, other: &LinearPi) -> Self {
        Self {
            a: &self.a + &other.a,
            b: &self.b + &other.b,
            p: &self.p + &other.p,
        }
    }

    fn sub(&self, other: &LinearPi) -> Self {
        Self {
            a: &self.a - &other.a,
            b: &self.b - &other.b,
            p: &self.p - &other.p,
        }
    }

    fn neg(&self) -> Self {
        Self {
            a: -self.a.clone(),
            b: -self.b.clone(),
            p: -self.p.clone(),
        }
    }

    fn scale(&self, factor: &Rat) -> Self {
        Self {
            a: &self.a * factor,
            b: &self.b * factor,
            p: &self.p * factor,
        }
    }
}

fn linear_pi(expr: &Expr, variable: &str) -> Option<LinearPi> {
    match expr {
        Expr::Num(value) => Some(LinearPi::constant(value.clone())),
        Expr::Const(Const::Pi) => Some(LinearPi {
            a: rational::zero(),
            b: rational::zero(),
            p: rational::one(),
        }),
        Expr::Const(Const::E) => None,
        Expr::Var(name) if name == variable => Some(LinearPi {
            a: rational::one(),
            b: rational::zero(),
            p: rational::zero(),
        }),
        Expr::Var(_) => None,
        Expr::Neg(inner) => Some(linear_pi(inner, variable)?.neg()),
        Expr::Add(items) => {
            let mut sum = LinearPi::constant(rational::zero());
            for item in items {
                sum = sum.add(&linear_pi(item, variable)?);
            }
            Some(sum)
        }
        Expr::Sub(a, b) => Some(linear_pi(a, variable)?.sub(&linear_pi(b, variable)?)),
        Expr::Mul(items) => {
            let mut acc = LinearPi::constant(rational::one());
            for item in items {
                let factor = linear_pi(item, variable)?;
                if factor.is_constant() {
                    acc = acc.scale(&factor.b);
                } else if acc.is_constant() {
                    let scale = acc.b.clone();
                    acc = factor.scale(&scale);
                } else {
                    return None;
                }
            }
            Some(acc)
        }
        Expr::Div(a, b) => {
            let denominator = linear_pi(b, variable)?;
            if !denominator.is_constant() || denominator.b.is_zero() {
                return None;
            }
            Some(linear_pi(a, variable)?.scale(&(rational::one() / denominator.b)))
        }
        Expr::Pow(base, exponent) => {
            let power = const_rat(exponent)?;
            if power == rational::one() {
                linear_pi(base, variable)
            } else {
                None
            }
        }
        Expr::Sqrt(_) | Expr::Func(_, _) => None,
    }
}

fn linear_rat(expr: &Expr, variable: &str) -> Option<(Rat, Rat)> {
    let form = linear_pi(expr, variable)?;
    if form.p.is_zero() {
        Some((form.a, form.b))
    } else {
        None
    }
}

// ----------------------------------------------------------- trigonometry ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrigKind {
    Sin,
    Cos,
    Tan,
    Cot,
}

impl TrigKind {
    fn from_func(func: Func) -> Option<Self> {
        match func {
            Func::Sin => Some(TrigKind::Sin),
            Func::Cos => Some(TrigKind::Cos),
            Func::Tan => Some(TrigKind::Tan),
            Func::Cot => Some(TrigKind::Cot),
            _ => None,
        }
    }

    /// Period of the function in units of π.
    fn period_pi_ratio(self) -> Rat {
        match self {
            TrigKind::Sin | TrigKind::Cos => rational::int(2),
            TrigKind::Tan | TrigKind::Cot => rational::one(),
        }
    }
}

#[derive(Clone, Debug)]
struct TrigTerm {
    coeff: Rat,
    func: TrigKind,
    arg_linear: LinearPi,
    power: u32,
}

fn extract_trig_term(expr: &Expr, sign: i32, variable: &str) -> Option<TrigTerm> {
    match expr {
        Expr::Func(func, arg) => {
            let kind = TrigKind::from_func(*func)?;
            let arg_linear = linear_pi(arg, variable)?;
            Some(TrigTerm {
                coeff: rational::int(i64::from(sign)),
                func: kind,
                arg_linear,
                power: 1,
            })
        }
        Expr::Neg(inner) => extract_trig_term(inner, -sign, variable),
        Expr::Pow(base, exponent) => {
            let exponent_value = const_rat(exponent)?;
            if !exponent_value.is_integer() {
                return None;
            }
            let power = exponent_value.to_integer().to_i32()?;
            if !(1..=8).contains(&power) {
                return None;
            }
            let Expr::Func(func, arg) = base.as_ref() else {
                return None;
            };
            let kind = TrigKind::from_func(*func)?;
            let arg_linear = linear_pi(arg, variable)?;
            Some(TrigTerm {
                coeff: rational::int(i64::from(sign)),
                func: kind,
                arg_linear,
                power: power as u32,
            })
        }
        Expr::Mul(items) => {
            let mut trig_index = None;
            for (index, item) in items.iter().enumerate() {
                if item.contains_func(TRIG_FUNCS) {
                    if trig_index.is_some() {
                        return None;
                    }
                    trig_index = Some(index);
                }
            }
            let index = trig_index?;
            let mut coefficient = rational::int(i64::from(sign));
            for (other_index, item) in items.iter().enumerate() {
                if other_index == index {
                    continue;
                }
                coefficient *= const_rat(item)?;
            }
            let mut term = extract_trig_term(&items[index], 1, variable)?;
            term.coeff *= coefficient;
            Some(term)
        }
        Expr::Div(numerator, denominator) => {
            if denominator.contains_func(TRIG_FUNCS) || denominator.contains_var() {
                return None;
            }
            let divisor = const_rat(denominator)?;
            if divisor.is_zero() {
                return None;
            }
            let mut term = extract_trig_term(numerator, sign, variable)?;
            term.coeff /= divisor;
            Some(term)
        }
        _ => None,
    }
}

/// A base angle: either an exact rational multiple of π or a numeric radian
/// value.
#[derive(Clone, Debug)]
enum BaseAngle {
    Exact(Rat),
    Numeric(f64),
}

struct TrigFamilies {
    families: Vec<String>,
    approx: Vec<String>,
    approximate: bool,
}

enum TrigValueResult {
    Families(TrigFamilies),
    NoSolution,
}

fn special_angles(func: TrigKind, value: f64) -> Option<Vec<Rat>> {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let table: &[(f64, &[(i64, i64)])] = match func {
        TrigKind::Sin => &[
            (0.0, &[(0, 1), (1, 1)]),
            (0.5, &[(1, 6), (5, 6)]),
            (std::f64::consts::FRAC_1_SQRT_2, &[(1, 4), (3, 4)]),
            (3.0_f64.sqrt() / 2.0, &[(1, 3), (2, 3)]),
            (1.0, &[(1, 2)]),
            (-0.5, &[(7, 6), (11, 6)]),
            (-std::f64::consts::FRAC_1_SQRT_2, &[(5, 4), (7, 4)]),
            (-3.0_f64.sqrt() / 2.0, &[(4, 3), (5, 3)]),
            (-1.0, &[(3, 2)]),
        ],
        TrigKind::Cos => &[
            (1.0, &[(0, 1)]),
            (0.5, &[(1, 3), (5, 3)]),
            (std::f64::consts::FRAC_1_SQRT_2, &[(1, 4), (7, 4)]),
            (3.0_f64.sqrt() / 2.0, &[(1, 6), (11, 6)]),
            (0.0, &[(1, 2), (3, 2)]),
            (-0.5, &[(2, 3), (4, 3)]),
            (-std::f64::consts::FRAC_1_SQRT_2, &[(3, 4), (5, 4)]),
            (-3.0_f64.sqrt() / 2.0, &[(5, 6), (7, 6)]),
            (-1.0, &[(1, 1)]),
        ],
        TrigKind::Tan => &[
            (0.0, &[(0, 1)]),
            (1.0, &[(1, 4)]),
            (3.0_f64.sqrt(), &[(1, 3)]),
            (1.0 / 3.0_f64.sqrt(), &[(1, 6)]),
            (-1.0, &[(3, 4)]),
            (-3.0_f64.sqrt(), &[(2, 3)]),
            (-1.0 / 3.0_f64.sqrt(), &[(5, 6)]),
        ],
        TrigKind::Cot => &[
            (0.0, &[(1, 2)]),
            (1.0, &[(1, 4)]),
            (3.0_f64.sqrt(), &[(1, 6)]),
            (1.0 / 3.0_f64.sqrt(), &[(1, 3)]),
            (-1.0, &[(3, 4)]),
            (-3.0_f64.sqrt(), &[(5, 6)]),
            (-1.0 / 3.0_f64.sqrt(), &[(2, 3)]),
        ],
    };
    for (candidate, ratios) in table {
        if close(value, *candidate) {
            return Some(
                ratios
                    .iter()
                    .map(|(n, d)| rational::from_ints(*n, *d))
                    .collect(),
            );
        }
    }
    None
}

fn arctan_exact(value: f64) -> Option<Rat> {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let root3 = 3.0_f64.sqrt();
    let root2 = 2.0_f64.sqrt();
    let table: &[(f64, (i64, i64))] = &[
        (0.0, (0, 1)),
        (1.0, (1, 4)),
        (-1.0, (-1, 4)),
        (root3, (1, 3)),
        (-root3, (-1, 3)),
        (1.0 / root3, (1, 6)),
        (-1.0 / root3, (-1, 6)),
        (root2 - 1.0, (1, 8)),
        (1.0 - root2, (-1, 8)),
        (root2 + 1.0, (3, 8)),
        (-(root2 + 1.0), (-3, 8)),
    ];
    for (candidate, ratio) in table {
        if close(value, *candidate) {
            return Some(rational::from_ints(ratio.0, ratio.1));
        }
    }
    None
}

fn angle_to_family(angle: &BaseAngle, arg: &LinearPi, period_ratio: &Rat) -> (String, f64) {
    let a_f64 = rational::to_f64(&arg.a);
    let b_f64 = rational::to_f64(&arg.b);
    let p_f64 = rational::to_f64(&arg.p);
    let period_pi = period_ratio / &arg.a;
    match angle {
        BaseAngle::Exact(theta_pi) => {
            let offset_pi = (theta_pi - &arg.p) / &arg.a;
            let offset_constant = -&arg.b / &arg.a;
            let offset_value = rational::to_f64(&offset_pi) * std::f64::consts::PI
                + rational::to_f64(&offset_constant);
            (
                format_family(&offset_pi, &offset_constant, &period_pi),
                offset_value,
            )
        }
        BaseAngle::Numeric(theta) => {
            let offset = (theta - b_f64 - p_f64 * std::f64::consts::PI) / a_f64;
            (format_numeric_family(offset, &period_pi), offset)
        }
    }
}

fn solve_trig_value(func: TrigKind, value: f64, arg: &LinearPi) -> TrigValueResult {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    if arg.a.is_zero() {
        // The argument is constant: the statement is either always true or false.
        let angle = rational::to_f64(&arg.b) + rational::to_f64(&arg.p) * std::f64::consts::PI;
        let result = match func {
            TrigKind::Sin => angle.sin(),
            TrigKind::Cos => angle.cos(),
            TrigKind::Tan => angle.tan(),
            TrigKind::Cot => 1.0 / angle.tan(),
        };
        return if close(result, value) {
            TrigValueResult::Families(TrigFamilies {
                families: vec!["every real x".to_string()],
                approx: Vec::new(),
                approximate: false,
            })
        } else {
            TrigValueResult::NoSolution
        };
    }

    if matches!(func, TrigKind::Sin | TrigKind::Cos) && value.abs() > 1.0 + 1e-9 {
        return TrigValueResult::NoSolution;
    }
    // Only sine and cosine are bounded; tangent and cotangent take every real
    // value, so clamping must not touch them.
    let clamped = if matches!(func, TrigKind::Sin | TrigKind::Cos) {
        value.clamp(-1.0, 1.0)
    } else {
        value
    };

    let period_ratio = func.period_pi_ratio();
    let mut angles: Vec<BaseAngle> = Vec::new();
    let mut exact = true;

    if let Some(ratios) = special_angles(func, clamped) {
        angles.extend(ratios.into_iter().map(BaseAngle::Exact));
    } else {
        exact = false;
        match func {
            TrigKind::Sin => {
                let base = clamped.asin();
                angles.push(BaseAngle::Numeric(base));
                let second = std::f64::consts::PI - base;
                if (second - base).abs() > 1e-9 {
                    angles.push(BaseAngle::Numeric(second));
                }
            }
            TrigKind::Cos => {
                let base = clamped.acos();
                angles.push(BaseAngle::Numeric(base));
                if base.abs() > 1e-9 && (std::f64::consts::TAU - base).abs() > 1e-9 {
                    angles.push(BaseAngle::Numeric(-base));
                }
            }
            TrigKind::Tan => {
                let mut base = clamped.atan();
                if base < 0.0 {
                    base += std::f64::consts::PI;
                }
                angles.push(BaseAngle::Numeric(base));
            }
            TrigKind::Cot => {
                let base = if clamped.abs() < 1e-12 {
                    std::f64::consts::FRAC_PI_2
                } else {
                    let mut angle = (1.0 / clamped).atan();
                    if angle < 0.0 {
                        angle += std::f64::consts::PI;
                    }
                    angle
                };
                angles.push(BaseAngle::Numeric(base));
            }
        }
    }

    let mut families = Vec::new();
    let mut approx = Vec::new();
    for angle in &angles {
        let (family, value) = angle_to_family(angle, arg, &period_ratio);
        if !families.contains(&family) {
            families.push(family);
            approx.push(fmt_f64(value));
        }
    }
    TrigValueResult::Families(TrigFamilies {
        families,
        approx,
        approximate: !exact,
    })
}

/// Solve `a·sin(L) + b·cos(L) = c` where `L` is affine in x.
fn solve_sin_cos_combo(a: f64, b: f64, c: f64, arg: &LinearPi) -> TrigValueResult {
    if a.abs() < 1e-12 {
        return solve_trig_value(TrigKind::Cos, c / b, arg);
    }
    if b.abs() < 1e-12 {
        return solve_trig_value(TrigKind::Sin, c / a, arg);
    }
    if c.abs() < 1e-12 {
        // a·sin(L) + b·cos(L) = 0  ⇔  tan(L) = -b/a.
        return solve_trig_value(TrigKind::Tan, -b / a, arg);
    }
    let amplitude = a.hypot(b);
    if c.abs() > amplitude + 1e-9 {
        return TrigValueResult::NoSolution;
    }

    // Half-angle substitution t = tan(L/2):
    // (b + c) t² - 2a t + (c - b) = 0.
    let qa = b + c;
    let qb = -2.0 * a;
    let qc = c - b;
    let mut roots: Vec<f64> = Vec::new();
    let mut has_infinite_root = false;
    if qa.abs() < 1e-12 {
        // Degenerate quadratic: one finite root plus t = ∞, i.e. L = π + 2kπ.
        has_infinite_root = true;
        if qb.abs() > 1e-12 {
            roots.push(-qc / qb);
        }
    } else {
        let discriminant = qb * qb - 4.0 * qa * qc;
        if discriminant < -1e-9 {
            return TrigValueResult::NoSolution;
        }
        let root = discriminant.max(0.0).sqrt();
        roots.push((-qb + root) / (2.0 * qa));
        let second = (-qb - root) / (2.0 * qa);
        if (second - roots[0]).abs() > 1e-9 {
            roots.push(second);
        }
    }

    let period_ratio = rational::int(2);
    let mut families = Vec::new();
    let mut approx = Vec::new();
    let mut approximate = false;

    let mut push_angle = |angle: BaseAngle| {
        let (family, value) = angle_to_family(&angle, arg, &period_ratio);
        if !families.contains(&family) {
            families.push(family);
            approx.push(fmt_f64(value));
        }
    };

    if has_infinite_root {
        // t = ∞ corresponds to L = π + 2kπ, which is exact.
        push_angle(BaseAngle::Exact(rational::one()));
    }
    for root in roots {
        if let Some(ratio) = arctan_exact(root) {
            push_angle(BaseAngle::Exact(&ratio * rational::int(2)));
        } else {
            approximate = true;
            push_angle(BaseAngle::Numeric(2.0 * root.atan()));
        }
    }

    if families.is_empty() {
        TrigValueResult::NoSolution
    } else {
        TrigValueResult::Families(TrigFamilies {
            families,
            approx,
            approximate,
        })
    }
}

fn trig_solution_outcome(
    families: &[TrigFamilies],
    rejected: &[String],
    variable: &str,
    normalized: &str,
) -> Option<Result<Outcome, Failure>> {
    let mut all_families: Vec<String> = Vec::new();
    let mut all_approx: Vec<String> = Vec::new();
    let mut approximate = false;
    for family in families {
        for item in &family.families {
            if !all_families.contains(item) {
                all_families.push(item.clone());
            }
        }
        for item in &family.approx {
            if !all_approx.contains(item) {
                all_approx.push(item.clone());
            }
        }
        approximate |= family.approximate;
    }
    if all_families.is_empty() {
        return None;
    }
    let category = tr!(
        fa: "معادلهٔ مثلثاتی",
        en: "Trigonometric equation"
    )
    .to_string();
    // A logical-or sign keeps the answer readable in the mathematical font,
    // which has no Persian glyphs.
    let separator = "  ∨  ";
    let suffix = tr!(fa: "  (k ∈ ℤ)", en: "  (k ∈ ℤ)");
    let plain = format!("{}{}", all_families.join(separator), suffix);
    let assignment = assignment(variable, plain, all_approx, approximate, None);
    let mut steps = vec![
        Step::new(tr!(
            fa: "معادله را برحسب یک تابع مثلثاتی بنویسید",
            en: "Write the equation in one trigonometric function"
        ))
        .detail(tr!(
            fa: "عبارت‌ها را ساده کنید تا معادله به شکل sin(L) = مقدار، cos(L) = مقدار یا tan(L) = مقدار برسد.",
            en: "Simplify the expression until it has the form sin(L) = value, cos(L) = value or tan(L) = value."
        )),
        Step::new(tr!(
            fa: "زاویه‌های پایه را پیدا کنید",
            en: "Find the base angles"
        ))
        .detail(tr!(
            fa: "زاویه‌های استاندارد را روی دایرهٔ مثلثاتی پیدا کنید و دورهٔ تابع را در نظر بگیرید.",
            en: "Locate the standard angles on the unit circle and account for the period of the function."
        )),
        Step::new(tr!(
            fa: "جواب کلی را بنویسید",
            en: "Write the general solution"
        ))
        .detail(tr!(
            fa: "با افزودن مضرب‌های صحیح دورهٔ تابع (2π برای سینوس و کسینوس، π برای تانژانت و کتانژانت) همهٔ جواب‌ها به دست می‌آیند.",
            en: "Adding integer multiples of the period (2π for sine and cosine, π for tangent and cotangent) gives every solution."
        )),
    ];
    let mut warnings = Vec::new();
    if !rejected.is_empty() {
        warnings.push(tr!(
            fa: format!(
                "این مقادیر کنار گذاشته شدند: {}.",
                rejected.join("، ")
            ),
            en: format!(
                "These values were rejected: {}.",
                rejected.join(", ")
            )
        ));
        steps.push(
            Step::new(tr!(
                fa: "مقادیر خارج از برد را کنار بگذارید",
                en: "Reject values outside the range"
            ))
            .detail(tr!(
                fa: "سینوس و کسینوس همیشه بین ۱− و ۱ هستند، پس ریشه‌های بیرون این بازه جوابی ندارند.",
                en: "Sine and cosine always lie between -1 and 1, so roots outside this range give no solution."
            )),
        );
    }
    let headline = if approximate {
        tr!(fa: "جواب کلی (تقریبی)", en: "General solution (approximate)").to_string()
    } else {
        tr!(fa: "جواب کلی", en: "General solution").to_string()
    };
    Some(Ok(make_outcome(
        category,
        headline,
        vec![assignment],
        steps,
        warnings,
        approximate,
        normalized,
        None,
    )))
}

/// Solve a relation `a·x + b + p·π = C·π + k·P·π` for `x` and format the
/// resulting family.
fn linear_relation_family(
    first: &LinearPi,
    second: &LinearPi,
    combine: bool,
    rhs_pi: Rat,
    period_pi_num: Rat,
) -> Option<(String, f64)> {
    let (da, db, dp) = if combine {
        (
            &first.a + &second.a,
            &first.b + &second.b,
            &first.p + &second.p,
        )
    } else {
        (
            &first.a - &second.a,
            &first.b - &second.b,
            &first.p - &second.p,
        )
    };
    if da.is_zero() {
        return None;
    }
    let offset_pi = (&rhs_pi - &dp) / &da;
    let offset_constant = (-&db) / &da;
    let period_pi = period_pi_num / &da;
    let value =
        rational::to_f64(&offset_pi) * std::f64::consts::PI + rational::to_f64(&offset_constant);
    Some((
        format_family(&offset_pi, &offset_constant, &period_pi),
        value,
    ))
}

/// Solve `f(A) = ±f(B)` for sine, cosine, tangent and cotangent.
fn same_trig_equality(
    trig_terms: &[TrigTerm],
    constant: f64,
    variable: &str,
    normalized: &str,
) -> Option<Result<Outcome, Failure>> {
    if trig_terms.len() != 2 || constant.abs() > 1e-9 {
        return None;
    }
    let first = &trig_terms[0];
    let second = &trig_terms[1];
    if first.power != 1
        || second.power != 1
        || first.func != second.func
        || first.coeff.is_zero()
        || second.coeff.is_zero()
    {
        return None;
    }
    // The terms represent first.coeff·f(A) + second.coeff·f(B) = 0.
    let sign = if first.coeff == -&second.coeff {
        1
    } else if first.coeff == second.coeff {
        -1
    } else {
        return None;
    };
    let specs: &[(bool, i64, i64)] = match (first.func, sign) {
        (TrigKind::Sin, 1) => &[(false, 0, 2), (true, 1, 2)],
        (TrigKind::Sin, -1) => &[(true, 0, 2), (false, 1, 2)],
        (TrigKind::Cos, 1) => &[(false, 0, 2), (true, 0, 2)],
        (TrigKind::Cos, -1) => &[(true, 1, 2), (false, 1, 2)],
        (TrigKind::Tan | TrigKind::Cot, 1) => &[(false, 0, 1)],
        (TrigKind::Tan | TrigKind::Cot, -1) => &[(true, 0, 1)],
        _ => return None,
    };
    let mut families = Vec::new();
    let mut approx = Vec::new();
    for &(combine, c, p) in specs {
        if let Some((family, value)) = linear_relation_family(
            &first.arg_linear,
            &second.arg_linear,
            combine,
            rational::int(c),
            rational::int(p),
        ) && !families.contains(&family)
        {
            families.push(family);
            approx.push(fmt_f64(value));
        }
    }
    if families.is_empty() {
        return None;
    }
    trig_solution_outcome(
        &[TrigFamilies {
            families,
            approx,
            approximate: false,
        }],
        &[],
        variable,
        normalized,
    )
}

fn try_solve_trig(
    lhs: &Expr,
    rhs: &Expr,
    variable: &str,
    normalized: &str,
) -> Option<Result<Outcome, Failure>> {
    if lhs.contains_func(&[Func::Asin, Func::Acos, Func::Atan])
        || rhs.contains_func(&[Func::Asin, Func::Acos, Func::Atan])
    {
        return None;
    }
    let difference = Expr::Sub(Box::new(lhs.clone()), Box::new(rhs.clone()));
    let mut terms = Vec::new();
    flatten_sum(&difference, 1, &mut terms);

    let mut trig_terms: Vec<TrigTerm> = Vec::new();
    let mut constant_f64 = 0.0;
    let mut constant_rat = Some(rational::zero());
    for (sign, term) in &terms {
        if term.contains_func(TRIG_FUNCS) {
            trig_terms.push(extract_trig_term(term, *sign, variable)?);
        } else if !term.contains_var() {
            let value = const_f64(term)?;
            constant_f64 += if *sign > 0 { value } else { -value };
            match (&mut constant_rat, const_rat(term)) {
                (Some(accumulated), Some(value)) => {
                    if *sign > 0 {
                        *accumulated += value;
                    } else {
                        *accumulated -= value;
                    }
                }
                _ => constant_rat = None,
            }
        } else {
            // Polynomial in x mixed with a trigonometric function.
            return None;
        }
    }
    if trig_terms.is_empty() {
        return None;
    }
    let category = tr!(
        fa: "معادلهٔ مثلثاتی",
        en: "Trigonometric equation"
    )
    .to_string();

    // Fold c·sin²(L) + c·cos²(L) into the constant c.
    let mut index = 0;
    while index < trig_terms.len() {
        let pair = ((index + 1)..trig_terms.len()).find(|&other| {
            let first = &trig_terms[index];
            let second = &trig_terms[other];
            first.power == 2
                && second.power == 2
                && first.arg_linear == second.arg_linear
                && first.coeff == second.coeff
                && matches!(
                    (first.func, second.func),
                    (TrigKind::Sin, TrigKind::Cos) | (TrigKind::Cos, TrigKind::Sin)
                )
        });
        if let Some(other) = pair {
            let coefficient = trig_terms[index].coeff.clone();
            constant_f64 += rational::to_f64(&coefficient);
            if let Some(accumulated) = &mut constant_rat {
                *accumulated += &coefficient;
            }
            trig_terms.remove(other);
            trig_terms.remove(index);
            index = 0;
        } else {
            index += 1;
        }
    }
    if trig_terms.is_empty() {
        return Some(if constant_f64.abs() < 1e-9 {
            Err(Failure::infinite(tr!(
                fa: "این گزاره برای همهٔ مقادیر حقیقی درست است.",
                en: "This statement is true for every real value of the variable."
            ))
            .with_category(category))
        } else {
            Err(Failure::no_solution(tr!(
                fa: "عبارت مثلثاتی حذف می‌شود و دو طرف برابر نیستند، پس جوابی وجود ندارد.",
                en: "The trigonometric terms cancel and the two sides are not equal, so there is no solution."
            ))
            .with_category(category))
        });
    }

    let first = &trig_terms[0];
    let all_same = trig_terms
        .iter()
        .all(|term| term.func == first.func && term.arg_linear == first.arg_linear);

    if all_same {
        let max_power = trig_terms.iter().map(|t| t.power).max().unwrap_or(1);
        if max_power == 1 {
            // Linear in one trigonometric function.
            let mut coefficient = rational::zero();
            for term in &trig_terms {
                coefficient += &term.coeff;
            }
            let coefficient_f64 = rational::to_f64(&coefficient);
            if coefficient_f64.abs() < 1e-12 {
                return if constant_f64.abs() < 1e-9 {
                    Some(Err(Failure::infinite(tr!(
                        fa: "دو طرف به یک عبارت یکسان ساده می‌شوند، پس هر مقدار مجاز متغیر جواب است.",
                        en: "Both sides simplify to the same expression, so every allowed value of the variable is a solution."
                    ))
                    .with_category(category)))
                } else {
                    Some(Err(Failure::no_solution(tr!(
                        fa: "عبارت مثلثاتی حذف می‌شود و دو طرف برابر نیستند، پس جوابی وجود ندارد.",
                        en: "The trigonometric terms cancel and the two sides are not equal, so there is no solution."
                    ))
                    .with_category(category)))
                };
            }
            let target = -constant_f64 / coefficient_f64;
            match solve_trig_value(first.func, target, &first.arg_linear) {
                TrigValueResult::Families(families) => {
                    if families.families.len() == 1 && families.families[0] == "every real x" {
                        return Some(Err(Failure::infinite(tr!(
                            fa: "این گزاره برای همهٔ مقادیر حقیقی درست است.",
                            en: "This statement is true for every real value of the variable."
                        ))
                        .with_category(category)));
                    }
                    return trig_solution_outcome(&[families], &[], variable, normalized);
                }
                TrigValueResult::NoSolution => {
                    let message = if matches!(first.func, TrigKind::Sin | TrigKind::Cos) {
                        tr!(
                            fa: format!(
                                "مقدار {} خارج از بازهٔ ۱− تا ۱ است؛ سینوس و کسینوس هرگز چنین مقداری نمی‌گیرند.",
                                fmt_f64(target)
                            ),
                            en: format!(
                                "The value {} lies outside the interval -1 to 1; sine and cosine never take such a value.",
                                fmt_f64(target)
                            )
                        )
                    } else {
                        tr!(
                            fa: "این معادلهٔ مثلثاتی جواب حقیقی ندارد.",
                            en: "This trigonometric equation has no real solution."
                        )
                        .to_string()
                    };
                    return Some(Err(Failure::no_solution(message)
                        .with_category(category)
                        .with_steps(vec![Step::new(tr!(
                            fa: "برد تابع را بررسی کنید",
                            en: "Check the range of the function"
                        ))
                        .detail(tr!(
                            fa: "مقدار سمت راست باید در برد تابع مثلثاتی باشد.",
                            en: "The right-hand side must lie in the range of the trigonometric function."
                        ))])));
                }
            }
        }

        // Polynomial in one trigonometric function, e.g. 2sin²(x) - 3sin(x) + 1 = 0.
        let constant = constant_rat?;
        let mut coefficients = vec![rational::zero(); max_power as usize + 1];
        for term in &trig_terms {
            coefficients[term.power as usize] += &term.coeff;
        }
        coefficients[0] += constant;
        let polynomial = Poly::from_coeffs(coefficients);
        let solution = match engine::solve_polynomial(&polynomial, variable) {
            Ok(solution) => solution,
            Err(_) => return None,
        };
        if !solution.complete {
            return None;
        }
        let mut families = Vec::new();
        let mut rejected = Vec::new();
        for entry in &solution.roots {
            let Some(value) = entry.real_value() else {
                continue;
            };
            if matches!(first.func, TrigKind::Sin | TrigKind::Cos) && value.abs() > 1.0 + 1e-9 {
                rejected.push(entry.plain());
                continue;
            }
            match solve_trig_value(first.func, value, &first.arg_linear) {
                TrigValueResult::Families(found) => families.push(found),
                TrigValueResult::NoSolution => rejected.push(entry.plain()),
            }
        }
        if families.is_empty() {
            let message = if rejected.is_empty() {
                tr!(
                    fa: "معادلهٔ حاصل جواب حقیقی ندارد.",
                    en: "The resulting equation has no real solution."
                )
                .to_string()
            } else {
                tr!(
                    fa: format!(
                        "ریشه‌های معادلهٔ چندجمله‌ای ({}) خارج از بازهٔ مجاز تابع مثلثاتی هستند، پس جوابی وجود ندارد.",
                        rejected.join("، ")
                    ),
                    en: format!(
                        "The roots of the polynomial equation ({}) lie outside the range of the trigonometric function, so there is no solution.",
                        rejected.join(", ")
                    )
                )
            };
            return Some(Err(Failure::no_solution(message).with_category(category)));
        }
        return trig_solution_outcome(&families, &rejected, variable, normalized);
    }

    // f(A) = ±f(B) for two angles of the same trigonometric function.
    if let Some(result) = same_trig_equality(&trig_terms, constant_f64, variable, normalized) {
        return Some(result);
    }

    // A linear combination a·sin(L) + b·cos(L) = c.
    let all_linear = trig_terms.iter().all(|term| term.power == 1);
    let same_arg = trig_terms
        .iter()
        .all(|term| term.arg_linear == first.arg_linear);
    let only_sin_cos = trig_terms
        .iter()
        .all(|term| matches!(term.func, TrigKind::Sin | TrigKind::Cos));
    if all_linear && same_arg && only_sin_cos {
        let mut a = 0.0;
        let mut b = 0.0;
        for term in &trig_terms {
            match term.func {
                TrigKind::Sin => a += rational::to_f64(&term.coeff),
                TrigKind::Cos => b += rational::to_f64(&term.coeff),
                _ => {}
            }
        }
        let c = -constant_f64;
        if a.abs() < 1e-12 && b.abs() < 1e-12 {
            return None;
        }
        return match solve_sin_cos_combo(a, b, c, &first.arg_linear) {
            TrigValueResult::Families(families) => {
                trig_solution_outcome(&[families], &[], variable, normalized)
            }
            TrigValueResult::NoSolution => Some(Err(Failure::no_solution(tr!(
                fa: "دامنهٔ تغییر عبارت a·sin(L) + b·cos(L) از قدر مطلق دامنهٔ موج کوچک‌تر است، پس جوابی وجود ندارد.",
                en: "The right-hand side lies outside the amplitude of a·sin(L) + b·cos(L), so there is no solution."
            ))
            .with_category(category))),
        };
    }
    None
}

// -------------------------------------------------------- numeric fallback ---

fn numeric_fallback(
    lhs: &Expr,
    rhs: &Expr,
    variable: &str,
    normalized: &str,
) -> Option<Result<Outcome, Failure>> {
    let difference = |x: f64| -> Option<f64> {
        let left = engine::evaluate_expr_real(lhs, x, variable)?;
        let right = engine::evaluate_expr_real(rhs, x, variable)?;
        let value = left - right;
        value.is_finite().then_some(value)
    };
    let bisect = |mut low: f64, mut high: f64| -> f64 {
        let mut f_low = difference(low).unwrap_or(0.0);
        for _ in 0..80 {
            let middle = (low + high) / 2.0;
            let Some(f_middle) = difference(middle) else {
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
    };

    let low = -30.0;
    let high = 30.0;
    let samples = 3000usize;
    let mut roots: Vec<f64> = Vec::new();
    let mut previous: Option<(f64, f64)> = None;
    let mut finite_samples = 0usize;
    let mut near_zero_samples = 0usize;
    for index in 0..=samples {
        let x = low + (high - low) * index as f64 / samples as f64;
        let value = difference(x);
        if let Some(current) = value {
            finite_samples += 1;
            if current.abs() < 1e-9 {
                near_zero_samples += 1;
            }
            if current.abs() < 1e-12 {
                roots.push(x);
            } else if let Some((before_x, before_value)) = previous
                && before_value.signum() != current.signum()
                && before_value.abs() < 1e6
                && current.abs() < 1e6
            {
                let root = bisect(before_x, x);
                if difference(root).is_some_and(|v| v.abs() < 1e-6) {
                    roots.push(root);
                }
            }
            previous = Some((x, current));
        } else {
            previous = None;
        }
    }
    // An identity such as sin²(x) + cos²(x) = 1 is zero everywhere; listing
    // arbitrary sample points as roots would be wrong.
    if finite_samples > samples / 2 && near_zero_samples * 50 >= finite_samples * 49 {
        return Some(Err(Failure::infinite(tr!(
            fa: "این گزاره برای همهٔ مقادیر مجاز متغیر درست است.",
            en: "This statement is true for every allowed value of the variable."
        ))
        .with_category(tr!(
            fa: "معادلهٔ غیرجبری",
            en: "Transcendental equation"
        ))));
    }
    roots.sort_by(|a, b| a.total_cmp(b));
    let mut unique: Vec<f64> = Vec::new();
    for root in roots {
        if unique.last().is_none_or(|last| (root - last).abs() > 1e-5) {
            unique.push(root);
        }
    }
    unique.truncate(16);
    if unique.is_empty() {
        return None;
    }

    let assignments: Vec<Assignment> = unique
        .iter()
        .map(|&root| assignment(variable, fmt_f64(root), Vec::new(), true, Some(root)))
        .collect();
    let category = tr!(
        fa: "معادلهٔ غیرجبری",
        en: "Transcendental equation"
    )
    .to_string();
    let headline = headline_for_count(assignments.len(), true);
    let steps = vec![
        Step::new(tr!(
            fa: "جست‌وجوی عددی جواب‌ها",
            en: "Search for roots numerically"
        ))
        .detail(tr!(
            fa: "این معادله فرم بستهٔ ساده‌ای با روش‌های بالا ندارد؛ بازهٔ حقیقی با گام‌های ریز بررسی شد و هر تغییر علامت با نصف‌کردن بازه دقیق شد.",
            en: "This equation has no simple closed form with the methods above; the real line was scanned in fine steps and every sign change was refined by bisection."
        )),
    ];
    let warnings = vec![tr!(
        fa: "جواب‌ها عددی و تقریبی‌اند و فقط در بازهٔ ۳۰− تا ۳۰ جست‌وجو شده‌اند.",
        en: "These solutions are numerical approximations found by scanning the interval -30 to 30."
    )
    .to_string()];
    Some(Ok(make_outcome(
        category,
        headline,
        assignments,
        steps,
        warnings,
        true,
        normalized,
        None,
    )))
}
