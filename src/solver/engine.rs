//! Solving and presentation engine.

use std::collections::{BTreeMap, BTreeSet};

use num_bigint::BigInt;
use num_traits::{Signed, Zero};

use super::math;
use super::numeric::{self, Complex};
use super::parser::{self, Expr, ParseError};
use super::poly::{self, Poly};
use super::rational::{self, Rat};
use super::surd::{self, Formatted, Surd};
use super::{Assignment, SolutionSet, SolveResponse, Status, Step};
use crate::tr;

#[derive(Clone, Debug)]
pub(super) struct RatFunc {
    pub(super) num: Poly,
    pub(super) den: Poly,
}

impl RatFunc {
    pub(super) fn constant(value: Rat) -> Self {
        Self {
            num: Poly::constant(value),
            den: Poly::constant(rational::one()),
        }
    }

    pub(super) fn variable() -> Self {
        Self {
            num: Poly::variable(),
            den: Poly::constant(rational::one()),
        }
    }

    pub(super) fn add(&self, other: &RatFunc) -> Self {
        Self {
            num: self.num.mul(&other.den).add(&other.num.mul(&self.den)),
            den: self.den.mul(&other.den),
        }
    }

    pub(super) fn sub(&self, other: &RatFunc) -> Self {
        Self {
            num: self.num.mul(&other.den).sub(&other.num.mul(&self.den)),
            den: self.den.mul(&other.den),
        }
    }

    pub(super) fn mul(&self, other: &RatFunc) -> Self {
        Self {
            num: self.num.mul(&other.num),
            den: self.den.mul(&other.den),
        }
    }

    pub(super) fn div(&self, other: &RatFunc) -> Result<Self, Failure> {
        if other.num.is_zero() {
            return Err(Failure::error(
                "Division by zero makes this expression undefined.",
                Some("Change the denominator so it is not zero."),
            ));
        }
        Ok(Self {
            num: self.num.mul(&other.den),
            den: self.den.mul(&other.num),
        })
    }

    pub(super) fn neg(&self) -> Self {
        Self {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    pub(super) fn pow(&self, exponent: i32) -> Result<Self, Failure> {
        if exponent == 0 {
            return Ok(RatFunc::constant(rational::one()));
        }
        if exponent > 0 {
            return Ok(Self {
                num: self.num.pow(exponent as u32),
                den: self.den.pow(exponent as u32),
            });
        }
        if self.num.is_zero() {
            return Err(Failure::error(
                "Division by zero: a zero expression cannot be raised to a negative power.",
                Some("Change the expression so the base is not zero."),
            ));
        }
        let positive = (-exponent) as u32;
        Ok(Self {
            num: self.den.pow(positive),
            den: self.num.pow(positive),
        })
    }
}

/// A root is either exact (a quadratic surd, possibly imaginary) or the result
/// of the numeric fallback for a factor with no closed form.
#[derive(Clone, Debug)]
pub(super) enum RootValue {
    Exact(Surd),
    Numeric(Complex),
}

#[derive(Clone, Debug)]
pub(super) struct RootEntry {
    pub(super) value: RootValue,
    pub(super) multiplicity: u32,
}

impl RootEntry {
    fn exact(surd: Surd) -> Self {
        Self {
            value: RootValue::Exact(surd),
            multiplicity: 1,
        }
    }

    fn exact_repeated(surd: Surd, multiplicity: u32) -> Self {
        Self {
            value: RootValue::Exact(surd),
            multiplicity,
        }
    }

    fn approximate(value: Complex, multiplicity: u32) -> Self {
        Self {
            value: RootValue::Numeric(value),
            multiplicity,
        }
    }

    /// `(real, imaginary)` parts, exact where possible.
    pub(super) fn parts(&self) -> (f64, f64) {
        match &self.value {
            RootValue::Exact(surd) => {
                let (real, radical) = surd.approx_parts(1);
                if surd.imag {
                    (real, radical)
                } else {
                    (real + radical, 0.0)
                }
            }
            RootValue::Numeric(value) => (value.re, value.im),
        }
    }

    pub(super) fn real_value(&self) -> Option<f64> {
        let (re, im) = self.parts();
        if im.abs() < 1e-9 { Some(re) } else { None }
    }

    pub(super) fn is_exact(&self) -> bool {
        matches!(self.value, RootValue::Exact(_))
    }

    pub(super) fn is_complex(&self) -> bool {
        self.parts().1.abs() >= 1e-9
    }

    pub(super) fn surd(&self) -> Option<&Surd> {
        match &self.value {
            RootValue::Exact(surd) => Some(surd),
            RootValue::Numeric(_) => None,
        }
    }

    pub(super) fn plain(&self) -> String {
        match &self.value {
            RootValue::Exact(surd) => surd::format_single(surd).plain,
            RootValue::Numeric(value) => numeric::format(*value),
        }
    }

    fn same_value(&self, other: &RootEntry) -> bool {
        match (&self.value, &other.value) {
            (RootValue::Exact(a), RootValue::Exact(b)) => a == b,
            _ => {
                let (ar, ai) = self.parts();
                let (br, bi) = other.parts();
                (ar - br).abs() <= 1e-9 && (ai - bi).abs() <= 1e-9
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct PolySolution {
    pub(super) roots: Vec<RootEntry>,
    pub(super) pair: Option<(Surd, Surd)>,
    pub(super) steps: Vec<Step>,
    pub(super) complete: bool,
    /// At least one root came from the numeric fallback.
    pub(super) approximate: bool,
    pub(super) warnings: Vec<String>,
    pub(super) no_solution: bool,
    pub(super) infinite: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Outcome {
    pub(super) category: String,
    pub(super) status: Status,
    pub(super) headline: String,
    pub(super) message: Option<String>,
    pub(super) hint: Option<String>,
    pub(super) complex: bool,
    pub(super) approximate: bool,
    pub(super) solutions: Vec<SolutionSet>,
    pub(super) steps: Vec<Step>,
    pub(super) warnings: Vec<String>,
    pub(super) normalized: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct Failure {
    pub(super) status: Status,
    pub(super) category: String,
    pub(super) headline: String,
    pub(super) message: String,
    pub(super) hint: Option<String>,
    pub(super) steps: Vec<Step>,
    pub(super) warnings: Vec<String>,
}

impl Failure {
    pub(super) fn error(message: impl Into<String>, hint: Option<&str>) -> Self {
        Self {
            status: Status::Error,
            category: tr!(fa: "خطای ورودی", en: "Input error").to_string(),
            headline: tr!(fa: "نتوانستم این معادله را حل کنم", en: "I couldn't solve that")
                .to_string(),
            message: message.into(),
            hint: hint.map(str::to_string),
            steps: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub(super) fn unsupported(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            status: Status::Unsupported,
            category: tr!(fa: "معادلهٔ پشتیبانی‌نشده", en: "Unsupported equation").to_string(),
            headline:
                tr!(fa: "این معادله روش دیگری می‌خواهد", en: "This one needs a different method")
                    .to_string(),
            message: message.into(),
            hint: Some(hint.into()),
            steps: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub(super) fn no_solution(message: impl Into<String>) -> Self {
        Self {
            status: Status::NoSolution,
            category: tr!(fa: "معادله", en: "Equation").to_string(),
            headline: tr!(fa: "جوابی وجود ندارد", en: "No solution").to_string(),
            message: message.into(),
            hint: None,
            steps: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub(super) fn infinite(message: impl Into<String>) -> Self {
        Self {
            status: Status::Infinite,
            category: tr!(fa: "معادله", en: "Equation").to_string(),
            headline: tr!(fa: "بیشمار جواب", en: "Infinitely many solutions").to_string(),
            message: message.into(),
            hint: None,
            steps: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub(super) fn with_steps(mut self, steps: Vec<Step>) -> Self {
        self.steps = steps;
        self
    }

    pub(super) fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }

    pub(super) fn with_warnings(mut self, warnings: Vec<String>) -> Self {
        self.warnings = warnings;
        self
    }
}

pub fn solve(input: &str) -> SolveResponse {
    // `inverse(...)`, `f(x) = ...` and `y = expr(x)` belong to the inverse tool.
    if super::inverse::is_inverse_request(input) {
        return super::inverse::invert(input);
    }
    let normalized = parser::normalize_input(input);
    let result = solve_inner(input, &normalized);
    match result {
        Ok(outcome) => SolveResponse {
            ok: true,
            input: input.to_string(),
            category: outcome.category,
            status: outcome.status,
            headline: outcome.headline,
            message: outcome.message,
            hint: outcome.hint,
            complex: outcome.complex,
            approximate: outcome.approximate,
            solutions: outcome.solutions,
            steps: outcome.steps,
            warnings: outcome.warnings,
            normalized: outcome.normalized,
        },
        Err(failure) => SolveResponse {
            ok: failure.status != Status::Error,
            input: input.to_string(),
            category: failure.category,
            status: failure.status,
            headline: failure.headline,
            message: Some(failure.message),
            hint: failure.hint,
            complex: false,
            approximate: false,
            solutions: Vec::new(),
            steps: failure.steps,
            warnings: failure.warnings,
            normalized: Some(normalized.trim().to_string()),
        },
    }
}

fn solve_inner(_input: &str, normalized: &str) -> Result<Outcome, Failure> {
    let statements = parser::split_statements(normalized);
    if statements.is_empty() {
        return Err(Failure::error(
            tr!(
                fa: "برای حل، یک معادله بنویسید؛ مثلاً x^2 - 5x + 6 = 0.",
                en: "Type an equation to solve, for example x^2 - 5x + 6 = 0."
            ),
            Some(tr!(
                fa: "یکی از نمونه‌های بالای صفحه را امتحان کنید یا help را برای نحو پشتیبانی‌شده بنویسید.",
                en: "Try one of the examples on the welcome screen, or type help for supported syntax."
            )),
        ));
    }

    if statements.len() > 1 {
        return solve_system(&statements, normalized);
    }

    let statement = &statements[0];
    let split = parser::split_equation(statement).map_err(parse_failure)?;
    match split {
        None => solve_expression(statement, normalized),
        Some((left, right)) => solve_single_equation(&left, &right, normalized),
    }
}

fn parse_failure(error: ParseError) -> Failure {
    Failure::error(error.message, error.hint.as_deref())
}

fn normalized_text(normalized: &str) -> Option<String> {
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn solve_expression(statement: &str, normalized: &str) -> Result<Outcome, Failure> {
    let expr = parser::parse_expression(statement).map_err(parse_failure)?;
    let mut variables = BTreeSet::new();
    expr.collect_variables(&mut variables);
    if !variables.is_empty() {
        return Err(Failure::error(
            tr!(
                fa: format!(
                    "این یک عبارت شامل {} است، نه یک معادله.",
                    join_variables(&variables)
                ),
                en: format!(
                    "This is an expression containing {}, not an equation.",
                    join_variables(&variables)
                )
            ),
            Some(tr!(
                fa: "برای ساختن معادله «= چیزی» را اضافه کنید؛ مثلاً x^2 - 5x + 6 = 0.",
                en: "Add '= something' to make an equation, for example x^2 - 5x + 6 = 0."
            )),
        ));
    }
    if expr.contains_transcendental() {
        let value = super::transcendental::eval_constant_f64(&expr).ok_or_else(|| {
            Failure::error(
                tr!(
                    fa: "این عبارت عددی تعریف‌نشده است.",
                    en: "This numeric expression is undefined."
                ),
                None,
            )
        })?;
        let plain = super::transcendental::fmt_f64(value);
        return Ok(Outcome {
            category: tr!(fa: "عبارت", en: "Expression").to_string(),
            status: Status::Solved,
            headline: tr!(fa: "مقدار تقریبی", en: "Approximate value").to_string(),
            message: Some(
                tr!(
                    fa: "این عبارت شامل π، e یا یک تابع غیرجبری است و به‌صورت عددی محاسبه شده است.",
                    en: "This expression contains π, e or a transcendental function and was evaluated numerically."
                )
                .to_string(),
            ),
            hint: None,
            complex: false,
            approximate: true,
            solutions: vec![SolutionSet {
                assignments: vec![Assignment {
                    variable: String::new(),
                    exact: math::number(&plain),
                    plain: plain.clone(),
                    latex: plain.clone(),
                    approx: Vec::new(),
                    complex: false,
                    approximate: true,
                    numeric: Some(value),
                    multiplicity: None,
                }],
            }],
            steps: vec![
                Step::new(tr!(
                    fa: "محاسبهٔ عددی",
                    en: "Evaluate numerically"
                ))
                .detail(tr!(
                    fa: "مقدار توابع مثلثاتی، لگاریتمی و نمایی با دقت بالا محاسبه و گرد شده است.",
                    en: "The trigonometric, logarithmic or exponential value was computed with high precision and rounded."
                ))
                .math(math::number(&plain), plain),
            ],
            warnings: Vec::new(),
            normalized: normalized_text(normalized),
        });
    }

    let value = parser::eval_constant(&expr).map_err(parse_failure)?;
    let formatted = surd::format_rational(&value);
    let step_math = math::rational(&value);
    Ok(Outcome {
        category: tr!(fa: "عبارت", en: "Expression").to_string(),
        status: Status::Solved,
        headline: tr!(fa: "مقدار دقیق", en: "Exact value").to_string(),
        message: None,
        hint: None,
        complex: false,
        approximate: false,
        solutions: vec![SolutionSet {
            assignments: vec![Assignment {
                variable: String::new(),
                exact: formatted.node,
                plain: formatted.plain,
                latex: formatted.latex,
                approx: Vec::new(),
                complex: false,
                approximate: false,
                numeric: rational::to_f64(&value).into(),
                multiplicity: None,
            }],
        }],
        steps: vec![
            Step::new(tr!(fa: "محاسبهٔ دقیق", en: "Evaluate exactly"))
                .detail(tr!(
                    fa: "اعشار به کسرهای دقیق تبدیل می‌شوند و هیچ گرد‌کردنی انجام نمی‌شود.",
                    en: "Decimals are converted to exact fractions; nothing is rounded."
                ))
                .math(step_math, rational::latex(&value)),
        ],
        warnings: Vec::new(),
        normalized: normalized_text(normalized),
    })
}

fn solve_single_equation(left: &str, right: &str, normalized: &str) -> Result<Outcome, Failure> {
    let lhs = parser::parse_expression(left).map_err(parse_failure)?;
    let rhs = parser::parse_expression(right).map_err(parse_failure)?;

    let mut variables = BTreeSet::new();
    lhs.collect_variables(&mut variables);
    rhs.collect_variables(&mut variables);

    if variables.is_empty() {
        return solve_constant_equation(&lhs, &rhs, normalized);
    }
    if variables.len() > 1 {
        return Err(Failure::error(
            tr!(
                fa: format!(
                    "این معادله بیش از یک متغیر دارد ({}).",
                    join_variables(&variables)
                ),
                en: format!(
                    "This equation contains more than one variable ({}).",
                    join_variables(&variables)
                )
            ),
            Some(tr!(
                fa: "برای دستگاه معادلات، معادله‌ها را با «؛» یا خط جدید جدا کنید؛ مثلاً x + y = 5; x - y = 1.",
                en: "For a system, separate equations with ';' or a new line, e.g. x + y = 5; x - y = 1."
            )),
        ));
    }
    let variable = variables.iter().next().unwrap().clone();

    if lhs.contains_transcendental() || rhs.contains_transcendental() {
        return super::transcendental::solve(&lhs, &rhs, &variable, normalized);
    }
    if lhs.contains_sqrt() || rhs.contains_sqrt() {
        return solve_radical_equation(lhs, rhs, &variable, normalized);
    }

    solve_rational_equation(lhs, rhs, &variable, normalized)
}

fn solve_constant_equation(lhs: &Expr, rhs: &Expr, _normalized: &str) -> Result<Outcome, Failure> {
    if lhs.contains_transcendental() || rhs.contains_transcendental() {
        let left = super::transcendental::eval_constant_f64(lhs).ok_or_else(|| {
            Failure::error(
                tr!(
                    fa: "این عبارت عددی تعریف‌نشده است.",
                    en: "This numeric expression is undefined."
                ),
                None,
            )
        })?;
        let right = super::transcendental::eval_constant_f64(rhs).ok_or_else(|| {
            Failure::error(
                tr!(
                    fa: "این عبارت عددی تعریف‌نشده است.",
                    en: "This numeric expression is undefined."
                ),
                None,
            )
        })?;
        let scale = left.abs().max(right.abs()).max(1.0);
        return if (left - right).abs() <= 1e-9 * scale {
            Err(Failure::infinite(tr!(
                fa: "دو طرف به یک مقدار یکسان می‌رسند؛ این گزاره درست است و متغیری برای حل وجود ندارد.",
                en: "Both sides evaluate to the same value. This statement is true, and there is no variable to solve for."
            ))
            .with_category(tr!(fa: "معادلهٔ ثابت", en: "Constant equation")))
        } else {
            Err(Failure::no_solution(tr!(
                fa: "دو طرف برابر نیستند و متغیری برای حل وجود ندارد.",
                en: "The two sides are not equal, and there is no variable to solve for."
            ))
            .with_category(tr!(fa: "معادلهٔ ثابت", en: "Constant equation")))
        };
    }
    let left = parser::eval_constant(lhs).map_err(parse_failure)?;
    let right = parser::eval_constant(rhs).map_err(parse_failure)?;
    if left == right {
        Err(Failure::infinite(tr!(
            fa: "دو طرف به یک عدد یکسان ساده می‌شوند؛ این گزاره درست است و متغیری برای حل وجود ندارد.",
            en: "Both sides simplify to the same number. This statement is true, and there is no variable to solve for."
        ))
        .with_category(tr!(fa: "معادلهٔ ثابت", en: "Constant equation")))
    } else {
        Err(Failure::no_solution(tr!(
            fa: format!(
                "دو طرف برابر نیستند ({} و {}) و متغیری برای حل وجود ندارد.",
                rational::plain(&left),
                rational::plain(&right)
            ),
            en: format!(
                "The two sides are not equal ({} vs {}), and there is no variable to solve for.",
                rational::plain(&left),
                rational::plain(&right)
            )
        ))
        .with_category(tr!(fa: "معادلهٔ ثابت", en: "Constant equation")))
    }
}

fn join_variables(variables: &BTreeSet<String>) -> String {
    variables.iter().cloned().collect::<Vec<_>>().join(", ")
}

fn category_for(degree: usize) -> String {
    match degree {
        0 => tr!(fa: "معادله", en: "Equation").to_string(),
        1 => tr!(fa: "معادلهٔ خطی", en: "Linear equation").to_string(),
        2 => tr!(fa: "معادلهٔ درجه دوم", en: "Quadratic equation").to_string(),
        3 => tr!(fa: "معادلهٔ درجه سوم", en: "Cubic equation").to_string(),
        4 => tr!(fa: "معادلهٔ درجه چهارم", en: "Quartic equation").to_string(),
        other => tr!(
            fa: format!("معادلهٔ چندجمله‌ای درجهٔ {other}"),
            en: format!("Polynomial equation of degree {other}")
        ),
    }
}

fn solve_rational_equation(
    lhs: Expr,
    rhs: Expr,
    variable: &str,
    normalized: &str,
) -> Result<Outcome, Failure> {
    let left = to_ratfunc(&lhs, variable)?;
    let right = to_ratfunc(&rhs, variable)?;
    let difference = left.sub(&right);
    let degree = difference.num.degree().unwrap_or(0);
    let category = category_for(degree);

    if difference.num.is_zero() {
        let exclusions = real_denominator_roots(&difference.den);
        let mut message = if exclusions.is_empty() {
            tr!(
                fa: "دو طرف به یک عبارت یکسان ساده می‌شوند، پس هر مقدار متغیر جواب است.",
                en: "Both sides simplify to the same expression, so every value of the variable is a solution."
            )
            .to_string()
        } else {
            tr!(
                fa: format!(
                    "دو طرف به یک عبارت یکسان ساده می‌شوند، پس هر مقدار جز مقادیری که مخرج را صفر می‌کنند جواب است: {}.",
                    exclusions.join("، ")
                ),
                en: format!(
                    "Both sides simplify to the same expression, so every value is a solution except where a denominator is zero: {}.",
                    exclusions.join(", ")
                )
            )
        };
        if !difference.den.is_constant() {
            message.push_str(tr!(
                fa: " مقادیر حذف‌شده جزء دامنهٔ تعریف نیستند.",
                en: " The excluded values are not part of the domain."
            ));
        }
        return Err(Failure::infinite(message).with_category(category));
    }

    let mut solution = solve_polynomial(&difference.num, variable)?;
    let mut warnings = std::mem::take(&mut solution.warnings);
    let mut excluded = Vec::new();
    if !difference.den.is_constant() {
        solution.roots.retain(|entry| {
            if denominator_zero_at(&difference.den, entry) {
                excluded.push(entry.plain());
                false
            } else {
                true
            }
        });
        if let Some((a, b)) = &solution.pair
            && (denominator_zero_at_surd(&difference.den, a)
                || denominator_zero_at_surd(&difference.den, b))
        {
            solution.pair = None;
        }
    }

    let headline = headline_for(&solution, degree);
    let mut steps = Vec::new();
    if !difference.den.is_constant() {
        steps.push(
            Step::new(tr!(fa: "مخرج‌ها را حذف کنید", en: "Clear the denominators"))
                .detail(tr!(
                    fa: "دو طرف را در مخرج ضرب کنید و سپس چندجمله‌ای حاصل را حل کنید.",
                    en: "Multiply both sides by the denominator, then solve the resulting polynomial."
                ))
                .math(
                    poly::equation_math(&difference.num, variable),
                    poly::equation_latex(&difference.num, variable),
                ),
        );
        steps.push(
            Step::new(tr!(fa: "دامنه را بررسی کنید", en: "Check the domain")).detail(tr!(
                fa: "هر مقداری که مخرج را صفر کند کنار گذاشته می‌شود، حتی اگر جواب چندجمله‌ای باشد.",
                en: "Any value that makes a denominator zero is excluded, even if it solves the polynomial."
            )),
        );
    }
    steps.extend(solution.steps);
    if !excluded.is_empty() {
        warnings.push(tr!(
            fa: format!(
                "{} حذف شد چون مخرج را صفر می‌کند.",
                excluded.join("، ")
            ),
            en: format!(
                "Excluded {} because it makes a denominator zero.",
                excluded.join(", ")
            )
        ));
        steps.push(
            Step::new(tr!(
                fa: "مقادیر خارج از دامنه را کنار بگذارید",
                en: "Reject values outside the domain"
            ))
            .detail(tr!(
                fa: format!("{} مخرج را صفر می‌کنند.", excluded.join("، ")),
                en: format!("{} make a denominator zero.", excluded.join(", "))
            )),
        );
    }

    if !solution.complete {
        let message = if solution.roots.is_empty() {
            tr!(
                fa: "معادله به چندجمله‌ای‌ای می‌رسد که این حل‌کننده نمی‌تواند آن را به عامل‌های خطی و درجه دوم تجزیه کند.",
                en: "The equation reduces to a polynomial that this solver cannot factor exactly into linear and quadratic pieces."
            )
            .to_string()
        } else {
            tr!(
                fa: "برخی ریشه‌های دقیق پیدا شد، اما عامل باقی‌مانده نه ریشهٔ گویا دارد و نه تجزیهٔ درجه دومی که پشتیبانی شود.",
                en: "Some exact roots were found, but the remaining factor has no rational roots and no supported quadratic factorisation."
            )
            .to_string()
        };
        return Err(Failure::unsupported(
            message,
            tr!(
                fa: "این حل‌کننده معادله‌های خطی، درجه دوم، چندجمله‌ای‌های تجزیه‌پذیر با هر درجه، رادیکالی ساده و گویا را حل می‌کند.",
                en: "This solver handles linear, quadratic, factorable higher-degree polynomial, simple radical, and rational equations."
            ),
        )
        .with_category(category)
        .with_steps(steps)
        .with_warnings(warnings));
    }

    if solution.roots.is_empty() && solution.pair.is_none() {
        if solution.infinite {
            return Err(Failure::infinite(tr!(
                fa: "معادله به 0 = 0 می‌رسد، پس هر مقدار متغیر جواب است.",
                en: "The equation reduces to 0 = 0, so every value of the variable is a solution."
            ))
            .with_category(category)
            .with_steps(steps));
        }
        let message = if excluded.is_empty() {
            tr!(
                fa: "این معادله جوابی ندارد.",
                en: "The equation has no solution."
            )
            .to_string()
        } else {
            tr!(
                fa: format!(
                    "همهٔ گزینه‌ها خارج از دامنه بودند ({})، پس جوابی وجود ندارد.",
                    excluded.join("، ")
                ),
                en: format!(
                    "Every candidate was outside the domain ({}), so there is no solution.",
                    excluded.join(", ")
                )
            )
        };
        return Err(Failure::no_solution(message)
            .with_category(category)
            .with_steps(steps)
            .with_warnings(warnings));
    }

    let complex = solution.roots.iter().any(RootEntry::is_complex);
    let approximate = solution.approximate;
    let assignments = build_assignments(&solution.roots, solution.pair.as_ref(), variable);
    let mut notes = Vec::new();
    if approximate {
        notes.push(tr!(
            fa: "بخشی از ریشه‌ها فرم بستهٔ دقیق ندارند و با روش عددی (دوراند–کرنر) حساب شده‌اند؛ این مقادیر تقریبی‌اند.",
            en: "Some roots have no exact closed form, so they were computed numerically (Durand–Kerner). Those values are approximations."
        ));
    }
    if complex {
        notes.push(tr!(
            fa: "بعضی جواب‌ها مختلط‌اند و با یکای موهومی i نوشته می‌شوند.",
            en: "Some solutions are complex numbers, written with the imaginary unit i."
        ));
    }
    let message = if notes.is_empty() {
        None
    } else {
        Some(notes.join(" "))
    };

    Ok(Outcome {
        category,
        status: Status::Solved,
        headline,
        message,
        hint: None,
        complex,
        approximate,
        solutions: vec![SolutionSet { assignments }],
        steps,
        warnings,
        normalized: normalized_text(normalized),
    })
}

fn real_denominator_roots(denominator: &Poly) -> Vec<String> {
    if denominator.is_constant() {
        return Vec::new();
    }
    let Ok(solution) = solve_polynomial(denominator, "x") else {
        return Vec::new();
    };
    let mut values = Vec::new();
    for entry in &solution.roots {
        let Some(value) = entry.real_value() else {
            continue;
        };
        values.push(rational::approx_f64(value));
        if let Some(surd) = entry.surd()
            && surd.is_rational()
        {
            values.push(surd::format_single(surd).plain);
        }
    }
    values.sort();
    values.dedup();
    values
}

fn denominator_zero_at(denominator: &Poly, entry: &RootEntry) -> bool {
    let Some(real) = entry.real_value() else {
        return false;
    };
    evaluate_poly_f64(denominator, real).abs() < 1e-7
}

fn denominator_zero_at_surd(denominator: &Poly, value: &Surd) -> bool {
    let Some(real) = surd::numeric_value(value) else {
        return false;
    };
    evaluate_poly_f64(denominator, real).abs() < 1e-7
}

fn evaluate_poly_f64(polynomial: &Poly, x: f64) -> f64 {
    let mut value = 0.0;
    for coefficient in polynomial.coeffs.iter().rev() {
        value = value * x + rational::to_f64(coefficient);
    }
    value
}

pub(super) fn to_ratfunc(expr: &Expr, variable: &str) -> Result<RatFunc, Failure> {
    to_ratfunc_depth(expr, variable, 0)
}

fn to_ratfunc_depth(expr: &Expr, variable: &str, depth: u32) -> Result<RatFunc, Failure> {
    if depth > 80 {
        return Err(Failure::error(
            tr!(
                fa: "این عبارت بیش از حد تودرتو است و حل ایمن آن ممکن نیست.",
                en: "This expression is nested too deeply to solve safely."
            ),
            Some(tr!(
                fa: "معادلهٔ ساده‌تری را امتحان کنید.",
                en: "Try a simpler equation."
            )),
        ));
    }
    match expr {
        Expr::Num(value) => Ok(RatFunc::constant(value.clone())),
        Expr::Const(c) => Err(Failure::unsupported(
            tr!(
                fa: format!("ثابت {} در این شکل جبری پشتیبانی نمی‌شود.", c.symbol()),
                en: format!("The constant {} is not supported in this algebraic form.", c.symbol())
            ),
            tr!(
                fa: "معادله‌های نمایی و لگاریتمی شامل e یا π با روش‌های مخصوص خودشان حل می‌شوند.",
                en: "Exponential and logarithmic equations containing e or π are solved by their own methods."
            ),
        )),
        Expr::Func(func, _) => Err(Failure::unsupported(
            tr!(
                fa: format!("تابع {} در این شکل جبری پشتیبانی نمی‌شود.", func.name()),
                en: format!("The function {} is not supported in this algebraic form.", func.name())
            ),
            tr!(
                fa: "معادله‌های لگاریتمی، نمایی و مثلثاتی مسیر حل جداگانه دارند.",
                en: "Logarithmic, exponential and trigonometric equations are handled by a dedicated solver."
            ),
        )),
        Expr::Var(name) => {
            if name == variable {
                Ok(RatFunc::variable())
            } else {
                Err(Failure::error(
                    tr!(
                        fa: format!("متغیر «{name}» با «{variable}» هم‌خوان نیست."),
                        en: format!("The variable '{name}' does not match '{variable}'.")
                    ),
                    Some(tr!(
                        fa: "در هر معادله تنها یک متغیر به کار ببرید. برای دو متغیر، دستگاه خطی را با «؛» جدا کنید.",
                        en: "Use one variable per equation. For two variables, use a linear system separated by ';'."
                    )),
                ))
            }
        }
        Expr::Neg(inner) => Ok(to_ratfunc_depth(inner, variable, depth + 1)?.neg()),
        Expr::Add(items) => {
            let mut sum = RatFunc::constant(rational::zero());
            for item in items {
                sum = sum.add(&to_ratfunc_depth(item, variable, depth + 1)?);
            }
            Ok(sum)
        }
        Expr::Sub(a, b) => Ok(
            to_ratfunc_depth(a, variable, depth + 1)?.sub(&to_ratfunc_depth(
                b,
                variable,
                depth + 1,
            )?),
        ),
        Expr::Mul(items) => {
            let mut product = RatFunc::constant(rational::one());
            for item in items {
                product = product.mul(&to_ratfunc_depth(item, variable, depth + 1)?);
            }
            Ok(product)
        }
        Expr::Div(a, b) => to_ratfunc_depth(a, variable, depth + 1)?.div(&to_ratfunc_depth(
            b,
            variable,
            depth + 1,
        )?),
        Expr::Pow(base, exponent) => {
            let base = to_ratfunc_depth(base, variable, depth + 1)?;
            let exponent = parser::eval_constant(exponent).map_err(|_| {
                Failure::unsupported(
                    tr!(
                        fa: "توان، یک عدد صحیح ثابت نیست.",
                        en: "The exponent is not a constant whole number."
                    ),
                    tr!(
                        fa: "این حل‌کننده توان‌های صحیح مانند x^2 را پشتیبانی می‌کند. توان متغیردار را تغییر دهید یا برای ریشهٔ دوم از sqrt استفاده کنید.",
                        en: "This solver supports integer powers such as x^2. Move variable exponents to a different form, or use sqrt for a square root."
                    ),
                )
            })?;
            if !exponent.is_integer() {
                return Err(Failure::unsupported(
                    tr!(
                        fa: "توان کسری در این شکل پشتیبانی نمی‌شود.",
                        en: "Fractional powers are not supported in this form."
                    ),
                    tr!(
                        fa: "برای ریشهٔ دوم از sqrt(...) استفاده کنید یا توانی صحیح مانند x^2 بنویسید.",
                        en: "Use sqrt(...) for square roots, or write an integer power such as x^2."
                    ),
                ));
            }
            let exponent_integer =
                exponent
                    .to_integer()
                    .to_string()
                    .parse::<i32>()
                    .map_err(|_| {
                        Failure::error(
                            tr!(fa: "توان بیش از حد بزرگ است.", en: "The exponent is too large."),
                            None,
                        )
                    })?;
            if exponent_integer.abs() > 64 {
                return Err(Failure::error(
                    tr!(
                        fa: "توان برای حل دقیق بیش از حد بزرگ است.",
                        en: "The exponent is too large to solve exactly."
                    ),
                    Some(tr!(
                        fa: "توانی با قدر مطلق حداکثر ۶۴ به کار ببرید.",
                        en: "Use an exponent with absolute value at most 64."
                    )),
                ));
            }
            base.pow(exponent_integer)
        }
        Expr::Sqrt(inner) => {
            if inner.contains_var() {
                return Err(Failure::unsupported(
                    tr!(
                        fa: "ریشهٔ دوم یک عبارت متغیردار جدا نشد.",
                        en: "A square root of a variable expression could not be isolated."
                    ),
                    tr!(
                        fa: "این حل‌کننده یک ریشهٔ دوم ساده را حل می‌کند؛ مثلاً sqrt(x + 3) = x - 3.",
                        en: "This solver handles a single simple square root, e.g. sqrt(x + 3) = x - 3."
                    ),
                ));
            }
            let value = parser::eval_constant(inner).map_err(|error| {
                Failure::unsupported(
                    error.message,
                    error.hint.unwrap_or_else(|| {
                        "Square roots must be perfect squares when used as coefficients."
                            .to_string()
                    }),
                )
            })?;
            if value.is_negative() {
                return Err(Failure::unsupported(
                    tr!(
                        fa: "ریشهٔ دوم یک عدد ثابت منفی، عددی حقیقی نیست.",
                        en: "The square root of a negative constant is not a real number."
                    ),
                    tr!(
                        fa: "جواب‌های مختلط به‌طور خودکار از دلتای منفی ساخته می‌شوند، اما ضریب موهومی ثابت پشتیبانی نمی‌شود.",
                        en: "Complex solutions are produced automatically from negative discriminants, but constant imaginary coefficients are not supported."
                    ),
                ));
            }
            let numerator = rational::isqrt(value.numer());
            let denominator = rational::isqrt(value.denom());
            match (numerator, denominator) {
                (Some(n), Some(d)) => Ok(RatFunc::constant(Rat::new(n, d))),
                _ => Err(Failure::unsupported(
                    tr!(
                        fa: "این ریشهٔ دوم گنگ است و نمی‌تواند ضریب دقیق یک چندجمله‌ای باشد.",
                        en: "This square root is irrational, so it cannot be used as an exact polynomial coefficient."
                    ),
                    tr!(
                        fa: "به‌جای آن معادله را برحسب متغیر حل کنید؛ مثلاً x^2 = 2.",
                        en: "Try solving an equation for the variable instead, such as x^2 = 2."
                    ),
                )),
            }
        }
    }
}

pub(super) fn solve_polynomial(polynomial: &Poly, variable: &str) -> Result<PolySolution, Failure> {
    let mut solution = PolySolution {
        complete: true,
        ..PolySolution::default()
    };
    let Some(degree) = polynomial.degree() else {
        solution.infinite = true;
        return Ok(solution);
    };
    if degree == 0 {
        solution.no_solution = true;
        return Ok(solution);
    }

    solution
        .steps
        .push(standard_form_step(polynomial, variable));

    if degree == 1 {
        let (root, steps) = solve_linear(polynomial, variable);
        solution.roots.push(RootEntry::exact(root));
        solution.steps.extend(steps);
        finish_solution(&mut solution, polynomial, variable);
        return Ok(solution);
    }
    if degree == 2 {
        let quadratic = solve_quadratic(polynomial, variable, false);
        solution.roots = quadratic.roots;
        solution.pair = quadratic.pair;
        solution.steps.extend(quadratic.steps);
        solution.warnings.extend(quadratic.warnings);
        finish_solution(&mut solution, polynomial, variable);
        return Ok(solution);
    }

    solution.steps.push(
        Step::new(tr!(
            fa: "جست‌وجوی ریشه‌های گویا",
            en: "Look for rational roots"
        ))
        .detail(tr!(
            fa: "بر پایهٔ قضیهٔ ریشهٔ گویا، عامل‌های جملهٔ ثابت را بر عامل‌های ضریب پیشرو تقسیم کنید و هر کاندید را بیازمایید.",
            en: "Use the Rational Root Theorem: try factors of the constant term divided by factors of the leading coefficient."
        )),
    );
    factor_degree(polynomial, 1, variable, &mut solution, 0);
    finish_solution(&mut solution, polynomial, variable);
    Ok(solution)
}

/// Sort the roots, merge the repeated ones and close the walkthrough with the
/// substitution check.
fn finish_solution(solution: &mut PolySolution, polynomial: &Poly, variable: &str) {
    solution.roots.sort_by(compare_roots);
    solution.roots = merge_roots(std::mem::take(&mut solution.roots));
    if polynomial.degree().unwrap_or(0) >= 2
        && let Some(step) = verification_step(polynomial, variable, &solution.roots)
    {
        solution.steps.push(step);
    }
}

/// Factor one square-free piece of the polynomial and solve every factor.
///
/// `multiplicity` is the power of this piece in the original polynomial, so a
/// root of `(x² + 1)²` is reported with multiplicity two.
fn factor_degree(
    polynomial: &Poly,
    multiplicity: u32,
    variable: &str,
    out: &mut PolySolution,
    depth: u32,
) {
    if depth > 16 {
        out.complete = false;
        return;
    }
    let mut current = polynomial.clone();

    while current.degree().unwrap_or(0) > 2 {
        let candidates = current.rational_roots();
        let Some(root) = candidates.first().cloned() else {
            break;
        };
        out.steps.push(
            Step::new(tr!(
                fa: format!("{variable} = {} یک ریشه است", rational::plain(&root)),
                en: format!("x = {} is a root", rational::plain(&root))
            ))
            .detail(tr!(
                fa: "با جای‌گذاری این مقدار، چندجمله‌ای صفر می‌شود.",
                en: "Substituting this value makes the polynomial equal zero."
            ))
            .math(
                math::row(vec![
                    math::variable(variable),
                    math::text(" = "),
                    math::rational(&root),
                ]),
                format!("{variable} = {}", rational::latex(&root)),
            ),
        );
        current = current.divide_linear(&root);
        out.roots.push(RootEntry::exact_repeated(
            Surd::rational(&root),
            multiplicity,
        ));
        out.steps.push(
            Step::new(tr!(
                fa: "عامل خطی را جدا کنید",
                en: "Factor out the linear term"
            ))
            .detail(tr!(
                fa: format!(
                    "تقسیم بر ({} − {}) چندجمله‌ای‌ای با درجهٔ {} باقی می‌گذارد.",
                    variable,
                    rational::plain(&root),
                    current.degree().unwrap_or(0)
                ),
                en: format!(
                    "Dividing by ({} - {}) leaves a polynomial of degree {}.",
                    variable,
                    rational::plain(&root),
                    current.degree().unwrap_or(0)
                )
            ))
            .math(
                poly::equation_math(&current, variable),
                poly::equation_latex(&current, variable),
            ),
        );
    }

    match current.degree() {
        None | Some(0) => {}
        Some(1) => {
            let (root, steps) = solve_linear(&current, variable);
            out.roots
                .push(RootEntry::exact_repeated(root, multiplicity));
            out.steps.extend(steps);
        }
        Some(2) => {
            let quadratic = solve_quadratic(&current, variable, true);
            out.roots
                .extend(quadratic.roots.into_iter().map(|mut entry| {
                    entry.multiplicity *= multiplicity;
                    entry
                }));
            out.steps.extend(quadratic.steps);
            out.warnings.extend(quadratic.warnings);
        }
        Some(_) => {
            if let Some((first, second)) = current.find_quadratic_factor() {
                out.steps.push(
                    Step::new(tr!(
                        fa: "به دو عامل درجه دوم تجزیه کنید",
                        en: "Factor into two quadratics"
                    ))
                    .detail(tr!(
                        fa: "این بخش با ضرایب صحیح به حاصل‌ضرب دو چندجمله‌ای درجه دوم تجزیه می‌شود.",
                        en: "This piece splits into two quadratics with integer coefficients."
                    ))
                    .math(
                        poly::equation_math(&current, variable),
                        poly::equation_latex(&current, variable),
                    ),
                );
                factor_degree(&first, multiplicity, variable, out, depth + 1);
                factor_degree(&second, multiplicity, variable, out, depth + 1);
            } else {
                numeric_fallback(&current, multiplicity, variable, out);
            }
        }
    }
}

/// Last resort for a factor of degree three or more that is irreducible over
/// the rationals: Durand–Kerner plus a Newton polish.
fn numeric_fallback(polynomial: &Poly, multiplicity: u32, variable: &str, out: &mut PolySolution) {
    let degree = polynomial.degree().unwrap_or(0);
    let coefficients = numeric::coefficients_from_rationals(&polynomial.coeffs);
    let values = numeric::roots(&coefficients);
    if values.is_empty() {
        out.complete = false;
        return;
    }

    out.steps.push(
        Step::new(tr!(
            fa: "حل عددی عامل باقی‌مانده",
            en: "Solve the remaining factor numerically"
        ))
        .detail(tr!(
            fa: format!(
                "عامل باقی‌مانده درجهٔ {degree} دارد و نه ریشهٔ گویا دارد و نه به دو عامل درجه دوم تجزیه می‌شود. پس ریشه‌ها با تکرار دوراند–کرنر روی صفحهٔ مختلط و چند گام نیوتن محاسبه می‌شوند."
            ),
            en: format!(
                "The remaining factor has degree {degree}, no rational root and no quadratic factorisation. Its roots are computed with the Durand–Kerner iteration on the complex plane, then polished with Newton steps."
            )
        ))
        .math(
            poly::equation_math(polynomial, variable),
            poly::equation_latex(polynomial, variable),
        ),
    );

    let mut recovered = 0usize;
    let mut approximate = 0usize;
    for value in values {
        if value.is_real()
            && let Some(candidate) = numeric::snap_rational(value.re)
            && polynomial.eval(&candidate).is_zero()
        {
            out.roots.push(RootEntry::exact_repeated(
                Surd::rational(&candidate),
                multiplicity,
            ));
            recovered += 1;
            continue;
        }
        out.roots.push(RootEntry::approximate(value, multiplicity));
        approximate += 1;
    }

    if approximate > 0 {
        out.approximate = true;
        out.warnings.push(tr!(
            fa: format!(
                "{approximate} ریشه با روش عددی به دست آمد؛ این مقادیر تقریبی‌اند و ممکن است در رقم‌های آخر گرد شده باشند."
            ),
            en: format!(
                "{approximate} root(s) were found numerically; those values are approximations and may be rounded in the last digits."
            )
        ));
    }
    if recovered > 0 {
        out.steps.push(
            Step::new(tr!(
                fa: "ریشه‌های دقیق در میان خروجی عددی",
                en: "Exact roots recovered from the numeric output"
            ))
            .detail(tr!(
                fa: "شماری از مقادیر عددی دقیقاً یک عدد گویا بودند و به شکل دقیق بازنویسی شدند.",
                en: "Some numeric values turned out to be exact rationals and were rewritten exactly."
            )),
        );
    }
}

/// Substitute every real root back into the polynomial.  This is the step that
/// turns a list of answers into a verified solution.
fn verification_step(polynomial: &Poly, _variable: &str, roots: &[RootEntry]) -> Option<Step> {
    if roots.is_empty() {
        return None;
    }
    let mut items = Vec::new();
    for entry in roots.iter().take(8) {
        let Some(value) = entry.real_value() else {
            continue;
        };
        let residual = evaluate_poly_f64(polynomial, value);
        let relation = if residual.abs() < 1e-7 {
            "= 0"
        } else {
            "\u{2248} 0"
        };
        items.push(format!("P({}) {relation}", entry.plain()));
    }
    if items.is_empty() {
        return None;
    }
    Some(
        Step::new(tr!(fa: "بررسی جواب‌ها", en: "Check the solutions")).detail(tr!(
            fa: format!(
                "جای‌گذاری هر جواب در معادلهٔ اصلی: {}.",
                items.join("، ")
            ),
            en: format!(
                "Substituting each solution into the original polynomial: {}.",
                items.join(", ")
            )
        )),
    )
}

fn standard_form_step(polynomial: &Poly, variable: &str) -> Step {
    Step::new(tr!(
        fa: "معادله را به فرم استاندارد بنویسید",
        en: "Write the equation in standard form"
    ))
    .detail(tr!(
        fa: "همهٔ جمله‌ها را به یک طرف ببرید تا معادله برابر صفر شود.",
        en: "Move every term to one side so the equation equals zero."
    ))
    .math(
        poly::equation_math(polynomial, variable),
        poly::equation_latex(polynomial, variable),
    )
}

fn solve_linear(polynomial: &Poly, variable: &str) -> (Surd, Vec<Step>) {
    let a = polynomial.coeff(1);
    let b = polynomial.coeff(0);
    let root = -b.clone() / a.clone();
    let mut steps = Vec::new();
    if !b.is_zero() {
        steps.push(
            Step::new(tr!(
                fa: "جملهٔ ثابت را جابه‌جا کنید",
                en: "Move the constant term"
            ))
            .detail(tr!(
                fa: "جملهٔ متغیر را در یک طرف نگه دارید و عدد ثابت را به طرف دیگر ببرید.",
                en: "Keep the variable term on the left and move the constant to the right."
            ))
            .math(
                math::row(vec![
                    math::rational(&a),
                    math::variable(variable),
                    math::text(" = "),
                    math::rational(&-b.clone()),
                ]),
                format!(
                    "{} {variable} = {}",
                    rational::latex(&a),
                    rational::latex(&(-b.clone()))
                ),
            ),
        );
    }
    steps.push(
        Step::new(tr!(
            fa: "دو طرف را بر ضریب تقسیم کنید",
            en: "Divide both sides by the coefficient"
        ))
        .detail(tr!(
            fa: format!(
                "بر {} تقسیم کنید و سپس کسر را ساده کنید.",
                rational::pretty(&a)
            ),
            en: format!(
                "Divide by {}, then simplify the fraction.",
                rational::pretty(&a)
            )
        ))
        .math(
            math::row(vec![
                math::variable(variable),
                math::text(" = "),
                math::rational(&root),
            ]),
            format!("{variable} = {}", rational::latex(&root)),
        ),
    );
    (Surd::rational(&root), steps)
}

#[derive(Clone, Debug, Default)]
struct QuadraticWork {
    roots: Vec<RootEntry>,
    pair: Option<(Surd, Surd)>,
    steps: Vec<Step>,
    warnings: Vec<String>,
}

fn solve_quadratic(polynomial: &Poly, variable: &str, include_standard: bool) -> QuadraticWork {
    let a = polynomial.coeff(2);
    let b = polynomial.coeff(1);
    let c = polynomial.coeff(0);
    let discriminant = &b * &b - rational::int(4) * &a * &c;
    let mut work = QuadraticWork::default();
    if include_standard {
        work.steps.push(standard_form_step(polynomial, variable));
    }
    work.steps.push(
        Step::new(tr!(
            fa: "ضرایب را مشخص کنید",
            en: "Identify the coefficients"
        ))
        .detail(tr!(
            fa: format!(
                "a = {}، b = {}، c = {}",
                rational::plain(&a),
                rational::plain(&b),
                rational::plain(&c)
            ),
            en: format!(
                "a = {}, b = {}, c = {}",
                rational::plain(&a),
                rational::plain(&b),
                rational::plain(&c)
            )
        ))
        .math(
            math::row(vec![
                math::text("a = "),
                math::rational(&a),
                math::text(",  b = "),
                math::rational(&b),
                math::text(",  c = "),
                math::rational(&c),
            ]),
            format!(
                "a = {},\\quad b = {},\\quad c = {}",
                rational::latex(&a),
                rational::latex(&b),
                rational::latex(&c)
            ),
        ),
    );
    let b_base = if b.is_negative() {
        math::parentheses(math::rational(&b))
    } else {
        math::rational(&b)
    };
    work.steps.push(
        Step::new(tr!(
            fa: "دلتا را حساب کنید",
            en: "Compute the discriminant"
        ))
        .detail(tr!(
            fa: format!(
                "Δ = b² − 4ac = ({})² − 4({})({}) = {}",
                rational::plain(&b),
                rational::plain(&a),
                rational::plain(&c),
                rational::plain(&discriminant)
            ),
            en: format!(
                "Δ = b² - 4ac = ({})² - 4({})({}) = {}",
                rational::plain(&b),
                rational::plain(&a),
                rational::plain(&c),
                rational::plain(&discriminant)
            )
        ))
        .math(
            math::row(vec![
                math::text("Δ = "),
                math::superscript(b_base, math::number("2")),
                math::text(" \u{2212} 4\u{00b7}"),
                math::rational(&a),
                math::text("\u{00b7}"),
                math::rational(&c),
                math::text(" = "),
                math::rational(&discriminant),
            ]),
            format!("\\Delta = b^2 - 4ac = {}", rational::latex(&discriminant)),
        ),
    );

    if discriminant.is_zero() {
        let root = -b / (rational::int(2) * &a);
        work.steps.push(
            Step::new(tr!(
                fa: "دلتا صفر است",
                en: "The discriminant is zero"
            ))
            .detail(tr!(
                fa: "دلتای صفر یک ریشهٔ حقیقی تکراری می‌دهد.",
                en: "A zero discriminant gives one repeated real root."
            ))
            .math(
                math::row(vec![
                    math::text("Δ = 0  \u{21d2}  "),
                    math::variable(variable),
                    math::text(" = "),
                    math::rational(&root),
                ]),
                format!(
                    "\\Delta = 0 \\Rightarrow {variable} = {}",
                    rational::latex(&root)
                ),
            ),
        );
        work.roots
            .push(RootEntry::exact_repeated(Surd::rational(&root), 2));
        return work;
    }

    let negative_discriminant = discriminant.is_negative();
    let absolute_discriminant = if negative_discriminant {
        -discriminant.clone()
    } else {
        discriminant.clone()
    };
    let (sqrt_coefficient, radicand) = surd::sqrt_rational(&absolute_discriminant);
    let center = -b.clone() / (rational::int(2) * &a);
    let spread = sqrt_coefficient.clone() / (rational::int(2) * &a);
    let plus = Surd::from_parts(
        center.clone(),
        spread.clone(),
        rational::one(),
        radicand.clone(),
        negative_discriminant,
    );
    let minus = Surd::from_parts(
        center.clone(),
        -spread.clone(),
        rational::one(),
        radicand.clone(),
        negative_discriminant,
    );

    if negative_discriminant {
        work.steps.push(
            Step::new(tr!(
                fa: "دلتا منفی است",
                en: "The discriminant is negative"
            ))
            .detail(tr!(
                fa: "چون Δ < 0، معادله یک جفت ریشهٔ مختلط مزدوج دارد.",
                en: "Since Δ < 0, the quadratic has a complex conjugate pair of roots."
            ))
            .math(
                math::row(vec![
                    math::text("Δ = "),
                    math::rational(&discriminant),
                    math::text(" < 0"),
                ]),
                format!("\\Delta = {} < 0", rational::latex(&discriminant)),
            ),
        );
    }

    let formula_numerator = if negative_discriminant {
        math::row(vec![
            math::text("−("),
            math::rational(&b),
            math::text(") ± i"),
            math::sqrt(math::rational(&absolute_discriminant)),
        ])
    } else {
        math::row(vec![
            math::text("−("),
            math::rational(&b),
            math::text(") ± "),
            math::sqrt(math::rational(&discriminant)),
        ])
    };
    work.steps.push(
        Step::new(tr!(
            fa: "فرمول ریشه‌های معادلهٔ درجه دوم را به کار ببرید",
            en: "Apply the quadratic formula"
        ))
        .detail(if negative_discriminant {
            tr!(
                fa: format!(
                    "x = (−b ± i√|Δ|) / (2a) با Δ = {}. وجود i باعث می‌شود دو ریشه مزدوج مختلط باشند.",
                    rational::plain(&discriminant)
                ),
                en: format!(
                    "x = (-b ± i√|Δ|) / (2a) with Δ = {}. The i makes both roots complex conjugates.",
                    rational::plain(&discriminant)
                )
            )
        } else {
            tr!(
                fa: format!(
                    "x = (−b ± √Δ) / (2a) با Δ = {}.",
                    rational::plain(&discriminant)
                ),
                en: format!(
                    "x = (-b ± √Δ) / (2a) with Δ = {}.",
                    rational::plain(&discriminant)
                )
            )
        })
            .math(
                math::row(vec![
                    math::variable(variable),
                    math::text(" = "),
                    math::frac(
                        formula_numerator,
                        math::row(vec![
                            math::text("2("),
                            math::rational(&a),
                            math::text(")"),
                        ]),
                    ),
                ]),
                format!(
                    "{variable} = \\frac{{-({}) \\pm {} \\sqrt{{{}}}}}{{2({})}}",
                    rational::latex(&b),
                    if negative_discriminant { "i" } else { "" },
                    rational::latex(&absolute_discriminant),
                    rational::latex(&a)
                ),
            ),
    );

    if radicand > BigInt::from(1) && sqrt_coefficient != rational::one() {
        let simplified = format!(
            "√{} = {}{}",
            absolute_discriminant_pretty(&absolute_discriminant),
            if sqrt_coefficient == rational::one() {
                String::new()
            } else {
                rational::pretty(&sqrt_coefficient)
            },
            if radicand == BigInt::from(1) {
                String::new()
            } else {
                format!("√{}", radicand)
            }
        );
        work.steps.push(
            Step::new(tr!(
                fa: "ریشهٔ دوم را ساده کنید",
                en: "Simplify the radical"
            ))
            .detail(tr!(
                fa: format!("مربع‌های کامل را از زیر ریشه بیرون بکشید: {simplified}."),
                en: format!("Pull perfect squares out of the root: {simplified}.")
            ))
            .math(
                math::row(vec![
                    math::sqrt(math::number(absolute_discriminant_pretty(
                        &absolute_discriminant,
                    ))),
                    math::text(" = "),
                    math::row(vec![
                        math::rational(&sqrt_coefficient),
                        math::sqrt(math::number(radicand.to_string())),
                    ]),
                ]),
                format!(
                    "\\sqrt{{{}}} = {}\\sqrt{{{}}}",
                    absolute_discriminant_pretty(&absolute_discriminant),
                    rational::latex(&sqrt_coefficient),
                    radicand
                ),
            ),
        );
    }

    work.roots.push(RootEntry::exact(plus.clone()));
    work.roots.push(RootEntry::exact(minus.clone()));

    if radicand == BigInt::from(1) {
        if center.is_zero() {
            work.pair = Some((plus, minus));
        }
    } else {
        work.pair = Some((plus, minus));
    }
    work
}

fn absolute_discriminant_pretty(value: &Rat) -> String {
    rational::pretty(value)
}

fn compare_roots(a: &RootEntry, b: &RootEntry) -> std::cmp::Ordering {
    let (ar, ai) = a.parts();
    let (br, bi) = b.parts();
    match ar.partial_cmp(&br) {
        Some(std::cmp::Ordering::Equal) | None => {
            ai.partial_cmp(&bi).unwrap_or(std::cmp::Ordering::Equal)
        }
        Some(order) => order,
    }
}

fn merge_roots(roots: Vec<RootEntry>) -> Vec<RootEntry> {
    let mut merged: Vec<RootEntry> = Vec::new();
    for entry in roots {
        if let Some(existing) = merged
            .iter_mut()
            .find(|candidate| candidate.same_value(&entry))
        {
            existing.multiplicity += entry.multiplicity;
        } else {
            merged.push(entry);
        }
    }
    merged
}

pub(super) fn build_assignments(
    roots: &[RootEntry],
    pair: Option<&(Surd, Surd)>,
    variable: &str,
) -> Vec<Assignment> {
    if let Some((plus, minus)) = pair
        && let Some(assignment) = assignment_for_pair(plus, minus, variable)
    {
        return vec![assignment];
    }
    roots
        .iter()
        .map(|entry| assignment_for_root(entry, variable))
        .collect()
}

fn assignment_for_root(entry: &RootEntry, variable: &str) -> Assignment {
    let multiplicity = if entry.multiplicity > 1 {
        Some(entry.multiplicity)
    } else {
        None
    };
    match &entry.value {
        RootValue::Exact(surd) => {
            let formatted = surd::format_single(surd);
            let approx = if surd.is_rational() {
                Vec::new()
            } else {
                vec![surd.approx_single()]
            };
            Assignment {
                variable: variable.to_string(),
                exact: formatted.node,
                plain: formatted.plain,
                latex: formatted.latex,
                approx,
                complex: surd.imag,
                approximate: false,
                numeric: surd::numeric_value(surd),
                multiplicity,
            }
        }
        RootValue::Numeric(value) => Assignment {
            variable: variable.to_string(),
            exact: math::number(numeric::format(*value)),
            plain: numeric::format(*value),
            latex: numeric::format_latex(*value),
            approx: Vec::new(),
            complex: !value.is_real(),
            approximate: true,
            numeric: value.is_real().then_some(value.re),
            multiplicity,
        },
    }
}

fn assignment_for_pair(plus: &Surd, minus: &Surd, variable: &str) -> Option<Assignment> {
    if plus.is_rational() && minus.is_rational() {
        let positive = if surd::numeric_value(plus).unwrap_or(0.0) >= 0.0 {
            plus
        } else {
            minus
        };
        let negative = if std::ptr::eq(positive, plus) {
            minus
        } else {
            plus
        };
        if !positive.value().is_zero() && positive.value() == -negative.value() {
            let value = rational::abs(&positive.value());
            let formatted = format_symmetric_rational(&value);
            return Some(Assignment {
                variable: variable.to_string(),
                exact: formatted.node,
                plain: formatted.plain,
                latex: formatted.latex,
                approx: Vec::new(),
                complex: false,
                approximate: false,
                numeric: None,
                multiplicity: None,
            });
        }
        return None;
    }
    let formatted = surd::format_pair(plus, minus)?;
    Some(Assignment {
        variable: variable.to_string(),
        exact: formatted.node,
        plain: formatted.plain,
        latex: formatted.latex,
        approx: surd::approx_pair(plus, minus),
        complex: plus.imag,
        approximate: false,
        numeric: None,
        multiplicity: None,
    })
}

fn format_symmetric_rational(value: &Rat) -> Formatted {
    let node = math::row(vec![math::text("\u{00b1}"), math::rational(value)]);
    Formatted {
        node,
        plain: format!("\u{00b1}{}", rational::plain(value)),
        latex: format!("\\pm {}", rational::latex(value)),
    }
}

fn headline_for(solution: &PolySolution, degree: usize) -> String {
    let complex = solution.roots.iter().any(RootEntry::is_complex);
    let distinct = solution.roots.len();
    let repeated = solution.roots.iter().any(|entry| entry.multiplicity > 1);

    if solution.approximate {
        return if distinct == 1 {
            tr!(
                fa: "یک جواب تقریبی",
                en: "One approximate solution"
            )
            .to_string()
        } else {
            tr!(
                fa: format!("{distinct} جواب تقریبی"),
                en: format!("{distinct} approximate solutions")
            )
        };
    }

    if complex {
        if distinct == 2 && degree == 2 {
            tr!(fa: "دو جواب مختلط", en: "Two complex solutions").to_string()
        } else if distinct == 1 {
            tr!(fa: "یک جواب مختلط", en: "Complex solution").to_string()
        } else {
            tr!(
                fa: "جواب‌ها شامل اعداد مختلط‌اند",
                en: "Solutions include complex numbers"
            )
            .to_string()
        }
    } else if repeated && distinct == 1 {
        tr!(
            fa: "یک جواب حقیقی تکراری",
            en: "One repeated real solution"
        )
        .to_string()
    } else {
        match distinct {
            1 => tr!(fa: "یک جواب حقیقی", en: "One real solution").to_string(),
            2 => {
                if degree == 2 {
                    tr!(fa: "دو جواب حقیقی", en: "Two real solutions").to_string()
                } else {
                    tr!(fa: "دو جواب", en: "Two solutions").to_string()
                }
            }
            n => tr!(
                fa: format!("{n} جواب حقیقی"),
                en: format!("{n} real solutions")
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// Radical equations
// ---------------------------------------------------------------------------

fn solve_radical_equation(
    lhs: Expr,
    rhs: Expr,
    variable: &str,
    normalized: &str,
) -> Result<Outcome, Failure> {
    let difference = Expr::Sub(Box::new(lhs.clone()), Box::new(rhs.clone()));
    let mut terms = Vec::new();
    flatten_sum(&difference, 1, &mut terms);
    let radical_terms: Vec<&(i32, Expr)> = terms
        .iter()
        .filter(|(_, term)| term.contains_sqrt())
        .collect();
    if radical_terms.is_empty() {
        return solve_rational_equation(lhs, rhs, variable, normalized);
    }
    if radical_terms.len() > 1 {
        return Err(Failure::unsupported(
            tr!(
                fa: "این معادله بیش از یک جملهٔ رادیکالی دارد.",
                en: "This equation has more than one radical term."
            ),
            tr!(
                fa: "این نسخه در هر بار یک ریشهٔ دوم را حل می‌کند؛ معادله‌ای مانند sqrt(x + 3) = x - 3 را امتحان کنید.",
                en: "This version handles a single square root at a time. Try an equation such as sqrt(x + 3) = x - 3."
            ),
        ));
    }
    let (radical_sign, radical_term) = radical_terms[0];
    let Some((coefficient, radicand)) = split_radical(radical_term) else {
        return Err(Failure::unsupported(
            tr!(
                fa: "ریشهٔ دوم به‌سادگی جدا نشد.",
                en: "The square root could not be isolated cleanly."
            ),
            tr!(
                fa: "از شکل ساده‌ای مانند sqrt(x + 3) = x - 3 استفاده کنید که ریشهٔ دوم خودش یک جمله است.",
                en: "Use a simple form such as sqrt(x + 3) = x - 3, where the square root is its own term."
            ),
        ));
    };
    if coefficient.is_zero() {
        return Err(Failure::error(
            tr!(
                fa: "ضریب جملهٔ رادیکالی صفر است، پس حذف می‌شود.",
                en: "The square-root term has a zero coefficient, so it cancels out."
            ),
            Some(tr!(
                fa: "جملهٔ ریشهٔ دوم را بردارید و دوباره تلاش کنید.",
                en: "Remove the square root term and try again."
            )),
        ));
    }

    let mut other_terms = Vec::new();
    for (sign, term) in &terms {
        if std::ptr::eq(term, radical_term) && *sign == *radical_sign {
            continue;
        }
        let adjusted = if *sign > 0 {
            term.clone()
        } else {
            term.clone().neg()
        };
        other_terms.push(adjusted);
    }
    let other = Expr::add(other_terms);
    let signed_coefficient = coefficient.clone() * rational::int(i64::from(*radical_sign));
    let isolated_rhs = Expr::Div(
        Box::new(other.neg()),
        Box::new(Expr::Num(signed_coefficient)),
    );
    if isolated_rhs.contains_sqrt() {
        return Err(Failure::unsupported(
            tr!(
                fa: "ریشهٔ دوم بدون باقی‌ماندن رادیکال دیگری جدا نشد.",
                en: "The square root could not be isolated without leaving another radical behind."
            ),
            tr!(
                fa: "معادله‌ای با یک ریشهٔ دوم امتحان کنید؛ مثلاً sqrt(x + 3) = x - 3.",
                en: "Try an equation with a single square root, e.g. sqrt(x + 3) = x - 3."
            ),
        ));
    }

    let radicand_func = to_ratfunc(&radicand, variable)?;
    let rhs_func = to_ratfunc(&isolated_rhs, variable)?;
    let squared_difference = radicand_func.sub(&rhs_func.mul(&rhs_func));
    if squared_difference.den.is_zero() {
        return Err(Failure::error(
            tr!(
                fa: "معادلهٔ حاصل از توان دو، مخرج صفر دارد.",
                en: "The squared equation has a zero denominator."
            ),
            Some(tr!(
                fa: "تقسیم بر صفر را در معادلهٔ اصلی بررسی کنید.",
                en: "Check for division by zero in the original equation."
            )),
        ));
    }

    let mut polynomial_solution = solve_polynomial(&squared_difference.num, variable)?;
    if !polynomial_solution.complete {
        return Err(Failure::unsupported(
            tr!(
                fa: "توان دو به چندجمله‌ای‌ای رسید که دقیق حل نشد.",
                en: "The squared equation produced a polynomial that could not be solved exactly."
            ),
            tr!(
                fa: "این حل‌کننده رادیکال‌هایی را حل می‌کند که به معادلهٔ خطی، درجه دوم یا چندجمله‌ای تجزیه‌پذیر برسند.",
                en: "This solver handles radicals that square to linear, quadratic, or factorable polynomial equations."
            ),
        )
        .with_steps(polynomial_solution.steps));
    }

    let mut steps = vec![
        Step::new(tr!(
            fa: "ریشهٔ دوم را جدا کنید",
            en: "Isolate the square root"
        ))
        .detail(tr!(
            fa: "همهٔ جمله‌های بدون ریشه را به طرف دیگر ببرید و سپس بر ضریب رادیکال تقسیم کنید.",
            en: "Move every term without a square root to the other side, then divide by the radical's coefficient."
        )),
        Step::new(tr!(
            fa: "دو طرف را به توان دو برسانید",
            en: "Square both sides"
        ))
        .detail(tr!(
            fa: "توان دو ریشه را از میان برمی‌دارد، اما می‌تواند جواب خارجی بسازد؛ هر کاندید باید در معادلهٔ اصلی بررسی شود.",
            en: "Squaring removes the root, but it can introduce extraneous solutions. Every candidate must be checked in the original equation."
        )),
    ];
    steps.extend(polynomial_solution.steps);

    let mut accepted: Vec<RootEntry> = Vec::new();
    let mut rejected: Vec<String> = Vec::new();
    let mut warnings = std::mem::take(&mut polynomial_solution.warnings);
    for entry in &polynomial_solution.roots {
        let Some(value) = entry.real_value() else {
            rejected.push(tr!(
                fa: format!("{} (حقیقی نیست)", entry.plain()),
                en: format!("{} (not real)", entry.plain())
            ));
            continue;
        };
        let left_value = evaluate_expr_real(&lhs, value, variable);
        let right_value = evaluate_expr_real(&rhs, value, variable);
        let valid = match (left_value, right_value) {
            (Some(l), Some(r)) => {
                let scale = l.abs().max(r.abs()).max(1.0);
                (l - r).abs() <= 1e-7 * scale
            }
            _ => false,
        };
        if valid {
            accepted.push(entry.clone());
        } else {
            rejected.push(entry.plain());
        }
    }
    accepted.sort_by(compare_roots);
    accepted = merge_roots(accepted);

    if !rejected.is_empty() {
        warnings.push(tr!(
            fa: format!(
                "کاندیدهای خارجی رد شدند: {}. توان دو می‌تواند مقادیری بسازد که در معادلهٔ اصلی صدق نمی‌کنند.",
                rejected.join("، ")
            ),
            en: format!(
                "Rejected extraneous candidate{}: {}. Squaring can create values that do not satisfy the original equation.",
                if rejected.len() == 1 { "" } else { "s" },
                rejected.join(", ")
            )
        ));
        steps.push(
            Step::new(tr!(
                fa: "جواب‌های خارجی را بررسی کنید",
                en: "Check for extraneous solutions"
            ))
            .detail(tr!(
                fa: format!(
                    "{} کنار گذاشته شد چون در معادلهٔ اصلی صدق نمی‌کرد.",
                    rejected.join("، ")
                ),
                en: format!(
                    "Rejected {} because {} did not satisfy the original equation.",
                    rejected.join(", "),
                    if rejected.len() == 1 { "it" } else { "they" }
                )
            )),
        );
    }

    if accepted.is_empty() {
        return Err(Failure::no_solution(tr!(
            fa: "توان دو مقادیری به‌عنوان کاندید ساخت، اما هیچ‌کدام در معادلهٔ اصلی صدق نمی‌کنند.",
            en: "Squaring produced candidate values, but none of them satisfy the original equation."
        ))
        .with_category(tr!(fa: "معادلهٔ رادیکالی", en: "Radical equation"))
        .with_steps(steps)
        .with_warnings(warnings));
    }

    let approximate = accepted.iter().any(|entry| !entry.is_exact());
    let assignments = build_assignments(&accepted, None, variable);
    let headline = if accepted.len() == 1 {
        tr!(fa: "یک جواب حقیقی", en: "One real solution").to_string()
    } else {
        tr!(
            fa: format!("{} جواب حقیقی", accepted.len()),
            en: format!("{} real solutions", accepted.len())
        )
    };
    Ok(Outcome {
        category: tr!(fa: "معادلهٔ رادیکالی", en: "Radical equation").to_string(),
        status: Status::Solved,
        headline,
        message: None,
        hint: None,
        complex: false,
        approximate,
        solutions: vec![SolutionSet { assignments }],
        steps,
        warnings,
        normalized: normalized_text(normalized),
    })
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

fn split_radical(expr: &Expr) -> Option<(Rat, Expr)> {
    match expr {
        Expr::Sqrt(inner) => Some((rational::one(), inner.as_ref().clone())),
        Expr::Neg(inner) => {
            let (coefficient, radicand) = split_radical(inner)?;
            Some((-coefficient, radicand))
        }
        Expr::Mul(factors) => {
            let mut coefficient = rational::one();
            let mut radicand = None;
            for factor in factors {
                if factor.contains_sqrt() {
                    if radicand.is_some() {
                        return None;
                    }
                    let (inner_coefficient, inner_radicand) = split_radical(factor)?;
                    coefficient *= inner_coefficient;
                    radicand = Some(inner_radicand);
                } else {
                    let value = parser::eval_constant(factor).ok()?;
                    coefficient *= value;
                }
            }
            Some((coefficient, radicand?))
        }
        Expr::Div(numerator, denominator) => {
            if denominator.contains_sqrt() || denominator.contains_var() {
                return None;
            }
            let value = parser::eval_constant(denominator).ok()?;
            if value.is_zero() {
                return None;
            }
            let (coefficient, radicand) = split_radical(numerator)?;
            Some((coefficient / value, radicand))
        }
        _ => None,
    }
}

pub(super) fn evaluate_expr_real(expr: &Expr, x: f64, variable: &str) -> Option<f64> {
    match expr {
        Expr::Num(value) => Some(rational::to_f64(value)),
        Expr::Const(c) => Some(c.value()),
        Expr::Func(func, inner) => func.eval(evaluate_expr_real(inner, x, variable)?),
        Expr::Var(name) => {
            if name == variable {
                Some(x)
            } else {
                None
            }
        }
        Expr::Neg(inner) => Some(-evaluate_expr_real(inner, x, variable)?),
        Expr::Add(items) => {
            let mut sum = 0.0;
            for item in items {
                sum += evaluate_expr_real(item, x, variable)?;
            }
            Some(sum)
        }
        Expr::Sub(a, b) => {
            Some(evaluate_expr_real(a, x, variable)? - evaluate_expr_real(b, x, variable)?)
        }
        Expr::Mul(items) => {
            let mut product = 1.0;
            for item in items {
                product *= evaluate_expr_real(item, x, variable)?;
            }
            Some(product)
        }
        Expr::Div(a, b) => {
            let denominator = evaluate_expr_real(b, x, variable)?;
            if denominator == 0.0 {
                return None;
            }
            Some(evaluate_expr_real(a, x, variable)? / denominator)
        }
        Expr::Pow(base, exponent) => {
            let base = evaluate_expr_real(base, x, variable)?;
            let exponent = evaluate_expr_real(exponent, x, variable)?;
            let value = base.powf(exponent);
            if value.is_finite() { Some(value) } else { None }
        }
        Expr::Sqrt(inner) => {
            let value = evaluate_expr_real(inner, x, variable)?;
            if value < 0.0 {
                None
            } else {
                Some(value.sqrt())
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Linear systems
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct LinearForm {
    constant: Rat,
    coefficients: BTreeMap<String, Rat>,
}

impl LinearForm {
    fn constant(value: Rat) -> Self {
        Self {
            constant: value,
            coefficients: BTreeMap::new(),
        }
    }

    fn add(&self, other: &LinearForm) -> Self {
        let mut result = self.clone();
        result.constant += &other.constant;
        for (variable, coefficient) in &other.coefficients {
            *result
                .coefficients
                .entry(variable.clone())
                .or_insert_with(rational::zero) += coefficient;
        }
        result
    }

    fn sub(&self, other: &LinearForm) -> Self {
        self.add(&other.scale(&rational::int(-1)))
    }

    fn scale(&self, factor: &Rat) -> Self {
        let mut result = LinearForm {
            constant: &self.constant * factor,
            coefficients: BTreeMap::new(),
        };
        for (variable, coefficient) in &self.coefficients {
            result
                .coefficients
                .insert(variable.clone(), coefficient * factor);
        }
        result
    }
}

fn linearize(expr: &Expr) -> Result<LinearForm, Failure> {
    match expr {
        Expr::Num(value) => Ok(LinearForm::constant(value.clone())),
        Expr::Const(c) => Err(Failure::unsupported(
            tr!(
                fa: format!("ثابت {} در دستگاه خطی پشتیبانی نمی‌شود.", c.symbol()),
                en: format!("The constant {} is not supported in a linear system.", c.symbol())
            ),
            tr!(
                fa: "دستگاه‌های خطی باید فقط ضریب‌های گویا داشته باشند.",
                en: "Linear systems must have rational coefficients."
            ),
        )),
        Expr::Func(func, _) => Err(Failure::unsupported(
            tr!(
                fa: format!("تابع {} در دستگاه خطی پشتیبانی نمی‌شود.", func.name()),
                en: format!("The function {} is not supported in a linear system.", func.name())
            ),
            tr!(
                fa: "دستگاه‌های این نسخه باید تنها جمله‌های خطی داشته باشند.",
                en: "Systems in this version must contain only linear terms."
            ),
        )),
        Expr::Var(name) => {
            let mut form = LinearForm::default();
            form.coefficients.insert(name.clone(), rational::one());
            Ok(form)
        }
        Expr::Neg(inner) => Ok(linearize(inner)?.scale(&rational::int(-1))),
        Expr::Add(items) => {
            let mut sum = LinearForm::default();
            for item in items {
                sum = sum.add(&linearize(item)?);
            }
            Ok(sum)
        }
        Expr::Sub(a, b) => Ok(linearize(a)?.sub(&linearize(b)?)),
        Expr::Mul(items) => {
            let mut constant = rational::one();
            let mut variable_factor: Option<LinearForm> = None;
            for item in items {
                if item.contains_var() {
                    if variable_factor.is_some() {
                        return Err(nonlinear_failure());
                    }
                    variable_factor = Some(linearize(item)?);
                } else {
                    constant *= parser::eval_constant(item).map_err(parse_failure)?;
                }
            }
            match variable_factor {
                Some(form) => Ok(form.scale(&constant)),
                None => Ok(LinearForm::constant(constant)),
            }
        }
        Expr::Div(a, b) => {
            if b.contains_var() {
                return Err(nonlinear_failure());
            }
            let denominator = parser::eval_constant(b).map_err(parse_failure)?;
            if denominator.is_zero() {
                return Err(Failure::error(
                    tr!(
                        fa: "تقسیم بر صفر این دستگاه را تعریف‌نشده می‌کند.",
                        en: "Division by zero makes this system undefined."
                    ),
                    Some(tr!(
                        fa: "مخرج را طوری تغییر دهید که صفر نباشد.",
                        en: "Change the denominator so it is not zero."
                    )),
                ));
            }
            Ok(linearize(a)?.scale(&(rational::one() / denominator)))
        }
        Expr::Pow(base, exponent) => {
            let exponent = parser::eval_constant(exponent).map_err(|_| nonlinear_failure())?;
            if !exponent.is_integer() {
                return Err(nonlinear_failure());
            }
            let exponent = exponent
                .to_integer()
                .to_string()
                .parse::<i64>()
                .map_err(|_| nonlinear_failure())?;
            if exponent == 0 {
                return Ok(LinearForm::constant(rational::one()));
            }
            if exponent == 1 {
                return linearize(base);
            }
            if !base.contains_var() {
                let value = parser::eval_constant(base).map_err(parse_failure)?;
                if exponent >= 0 {
                    return Ok(LinearForm::constant(rational::pow(&value, exponent as u32)));
                }
                let powered = rational::pow(&value, (-exponent) as u32);
                if powered.is_zero() {
                    return Err(Failure::error(
                        tr!(
                            fa: "تقسیم بر صفر این دستگاه را تعریف‌نشده می‌کند.",
                            en: "Division by zero makes this system undefined."
                        ),
                        Some(tr!(
                            fa: "مخرج را طوری تغییر دهید که صفر نباشد.",
                            en: "Change the denominator so it is not zero."
                        )),
                    ));
                }
                return Ok(LinearForm::constant(rational::one() / powered));
            }
            Err(nonlinear_failure())
        }
        Expr::Sqrt(_) => Err(Failure::unsupported(
            tr!(
                fa: "ریشهٔ دوم در دستگاه معادلات خطی پشتیبانی نمی‌شود.",
                en: "Square roots are not supported in a linear system."
            ),
            tr!(
                fa: "دستگاه‌های این نسخه باید تنها جمله‌های خطی داشته باشند.",
                en: "Systems in this version must contain only linear terms."
            ),
        )),
    }
}

fn nonlinear_failure() -> Failure {
    Failure::unsupported(
        tr!(
            fa: "این دستگاه خطی نیست.",
            en: "This system is not linear."
        ),
        tr!(
            fa: "این نسخه دستگاه‌هایی را حل می‌کند که معادله‌هایشان نسبت به متغیرها خطی‌اند؛ مثلاً x + y = 5; x - y = 1.",
            en: "This version solves systems whose equations are linear in the variables, e.g. x + y = 5; x - y = 1."
        ),
    )
}

fn solve_system(statements: &[String], normalized: &str) -> Result<Outcome, Failure> {
    let mut equations = Vec::new();
    let mut variables: BTreeSet<String> = BTreeSet::new();
    for statement in statements {
        let split = parser::split_equation(statement).map_err(parse_failure)?;
        let Some((left, right)) = split else {
            return Err(Failure::error(
                tr!(
                    fa: "یکی از معادله‌های دستگاه علامت «=» ندارد.",
                    en: "An equation in the system has no '=' sign."
                ),
                Some(tr!(
                    fa: "هر معادله را با طرف چپ و راست بنویسید و آنها را با «؛» یا خط جدید جدا کنید.",
                    en: "Write each equation with a left and right side, separated by ';' or a new line."
                )),
            ));
        };
        let lhs = parser::parse_expression(&left).map_err(parse_failure)?;
        let rhs = parser::parse_expression(&right).map_err(parse_failure)?;
        lhs.collect_variables(&mut variables);
        rhs.collect_variables(&mut variables);
        equations.push((lhs, rhs));
    }
    if variables.is_empty() {
        let mut all_true = true;
        for (lhs, rhs) in &equations {
            let l = parser::eval_constant(lhs).map_err(parse_failure)?;
            let r = parser::eval_constant(rhs).map_err(parse_failure)?;
            if l != r {
                all_true = false;
            }
        }
        return if all_true {
            Err(Failure::infinite(tr!(
                fa: "همهٔ معادله‌ها گزاره‌های ثابت درست هستند، پس دستگاه بی‌شمار جواب دارد.",
                en: "Every equation is a true constant statement, so there are infinitely many solutions."
            ))
            .with_category(tr!(
                fa: "دستگاه معادلات خطی",
                en: "System of linear equations"
            )))
        } else {
            Err(Failure::no_solution(tr!(
                fa: "دست‌کم یک معادلهٔ ثابت نادرست است، پس دستگاه جوابی ندارد.",
                en: "At least one constant equation is false, so the system has no solution."
            ))
            .with_category(tr!(
                fa: "دستگاه معادلات خطی",
                en: "System of linear equations"
            )))
        };
    }

    let variable_list: Vec<String> = variables.iter().cloned().collect();
    let mut rows: Vec<Vec<Rat>> = Vec::new();
    for (lhs, rhs) in &equations {
        if lhs.contains_sqrt() || rhs.contains_sqrt() {
            return Err(Failure::unsupported(
                tr!(
                    fa: "ریشهٔ دوم در دستگاه معادلات پشتیبانی نمی‌شود.",
                    en: "Square roots are not supported in a system."
                ),
                tr!(
                    fa: "دستگاه‌های این نسخه باید خطی و با ضرایب صحیح یا کسری باشند.",
                    en: "Systems in this version must be linear with integer or fractional coefficients."
                ),
            ));
        }
        let left = linearize(lhs)?;
        let right = linearize(rhs)?;
        let mut row = vec![rational::zero(); variable_list.len() + 1];
        for (index, variable) in variable_list.iter().enumerate() {
            let coefficient = left
                .coefficients
                .get(variable)
                .cloned()
                .unwrap_or_else(rational::zero)
                - right
                    .coefficients
                    .get(variable)
                    .cloned()
                    .unwrap_or_else(rational::zero);
            row[index] = coefficient;
        }
        row[variable_list.len()] = right.constant - left.constant;
        rows.push(row);
    }

    let mut steps = Vec::new();
    steps.push(
        Step::new(tr!(
            fa: "دستگاه را به فرم استاندارد بنویسید",
            en: "Write the system in standard form"
        ))
        .detail(
            equations
                .iter()
                .enumerate()
                .map(|(index, (lhs, rhs))| {
                    tr!(
                        fa: format!(
                            "معادلهٔ {}: {} = {}",
                            index + 1,
                            format_expr_plain(lhs),
                            format_expr_plain(rhs)
                        ),
                        en: format!(
                            "Equation {}: {} = {}",
                            index + 1,
                            format_expr_plain(lhs),
                            format_expr_plain(rhs)
                        )
                    )
                })
                .collect::<Vec<_>>()
                .join("; "),
        )
        .math(
            math::row(vec![math::text(tr!(
                fa: format!(
                    "{} معادله، {} متغیر",
                    equations.len(),
                    variable_list.len()
                ),
                en: format!(
                    "{} equations, {} variables",
                    equations.len(),
                    variable_list.len()
                )
            ))]),
            format!(
                "\\text{{{} equations, {} variables}}",
                equations.len(),
                variable_list.len()
            ),
        ),
    );
    steps.push(
        Step::new(tr!(
            fa: "ماتریس افزوده را بسازید",
            en: "Set up the augmented matrix"
        ))
        .detail(format_matrix(&rows, &variable_list)),
    );

    let reduced = reduced_row_echelon(&mut rows);
    let inconsistent = reduced.iter().any(|row| {
        row[..variable_list.len()]
            .iter()
            .all(|value| value.is_zero())
            && !row[variable_list.len()].is_zero()
    });
    if inconsistent {
        steps.push(
            Step::new(tr!(
                fa: "دستگاه ناسازگار است",
                en: "The system is inconsistent"
            ))
            .detail(tr!(
                fa: "یک سطر به 0 = عددی ناصفر کاهش می‌یابد.",
                en: "One row reduces to 0 = a nonzero number."
            ))
            .math(math::text("0 = \u{2260} 0"), "0 = \\text{nonzero}"),
        );
        return Err(Failure::no_solution(tr!(
            fa: "معادله‌ها با هم در تناقض‌اند، پس دستگاه جوابی ندارد.",
            en: "The equations contradict each other, so the system has no solution."
        ))
        .with_category(tr!(
            fa: "دستگاه معادلات خطی",
            en: "System of linear equations"
        ))
        .with_steps(steps));
    }

    let pivots = find_pivots(&reduced, variable_list.len());
    if pivots.len() < variable_list.len() {
        let free: Vec<String> = variable_list
            .iter()
            .enumerate()
            .filter(|(index, _)| !pivots.iter().any(|(column, _)| column == index))
            .map(|(_, variable)| variable.clone())
            .collect();
        let mut particular = vec![rational::zero(); variable_list.len()];
        for (column, row) in &pivots {
            particular[*column] = reduced[*row][variable_list.len()].clone();
        }
        let example = variable_list
            .iter()
            .zip(particular.iter())
            .map(|(variable, value)| format!("{} = {}", variable, rational::plain(value)))
            .collect::<Vec<_>>()
            .join(", ");
        steps.push(
            Step::new(tr!(
                fa: "متغیرهای آزاد را پیدا کنید",
                en: "Find the free variables"
            ))
            .detail(tr!(
                fa: format!(
                    "تعداد مجهول‌ها از معادله‌های مستقل بیشتر است. متغیر آزاد: {}.",
                    free.join("، ")
                ),
                en: format!(
                    "There are more unknowns than independent equations. Free variable(s): {}.",
                    free.join(", ")
                )
            )),
        );
        return Err(Failure::infinite(tr!(
            fa: format!(
                "دستگاه بی‌شمار جواب دارد. متغیر آزاد: {}. یک نمونه: {}. متغیر آزاد را انتخاب کنید و بقیه را حل کنید.",
                free.join("، "),
                example
            ),
            en: format!(
                "The system has infinitely many solutions. Free variable(s): {}. One example is {}. Set the free variable(s) and solve for the rest.",
                free.join(", "),
                example
            )
        ))
        .with_category(tr!(
            fa: "دستگاه معادلات خطی",
            en: "System of linear equations"
        ))
        .with_steps(steps));
    }

    let mut solution = BTreeMap::new();
    for (column, row) in &pivots {
        solution.insert(
            variable_list[*column].clone(),
            reduced[*row][variable_list.len()].clone(),
        );
    }
    steps.push(
        Step::new(tr!(
            fa: "جای‌گذاری معکوس",
            en: "Back-substitute"
        ))
        .detail(
            variable_list
                .iter()
                .map(|variable| {
                    format!(
                        "{} = {}",
                        variable,
                        rational::plain(solution.get(variable).unwrap())
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
    );

    let assignments = variable_list
        .iter()
        .map(|variable| {
            let value = solution.get(variable).unwrap();
            let formatted = surd::format_rational(value);
            Assignment {
                variable: variable.clone(),
                exact: formatted.node,
                plain: formatted.plain,
                latex: formatted.latex,
                approx: Vec::new(),
                complex: false,
                approximate: false,
                numeric: rational::to_f64(value).into(),
                multiplicity: None,
            }
        })
        .collect();

    Ok(Outcome {
        category: tr!(
            fa: "دستگاه معادلات خطی",
            en: "System of linear equations"
        )
        .to_string(),
        status: Status::Solved,
        headline: tr!(fa: "جواب یکتا", en: "Unique solution").to_string(),
        message: None,
        hint: None,
        complex: false,
        approximate: false,
        solutions: vec![SolutionSet { assignments }],
        steps,
        warnings: Vec::new(),
        normalized: normalized_text(normalized),
    })
}

fn reduced_row_echelon(rows: &mut [Vec<Rat>]) -> Vec<Vec<Rat>> {
    let row_count = rows.len();
    if row_count == 0 {
        return Vec::new();
    }
    let column_count = rows[0].len().saturating_sub(1);
    let mut pivot_row = 0usize;
    for column in 0..column_count {
        if pivot_row >= row_count {
            break;
        }
        let found = (pivot_row..row_count).find(|&row| !rows[row][column].is_zero());
        let Some(found) = found else {
            continue;
        };
        rows.swap(pivot_row, found);
        let pivot = rows[pivot_row][column].clone();
        for value in rows[pivot_row].iter_mut() {
            *value /= &pivot;
        }
        for row in 0..row_count {
            if row != pivot_row && !rows[row][column].is_zero() {
                let factor = rows[row][column].clone();
                for col in 0..=column_count {
                    let subtraction = &rows[pivot_row][col] * &factor;
                    rows[row][col] -= subtraction;
                }
            }
        }
        pivot_row += 1;
    }
    rows.to_vec()
}

fn find_pivots(rows: &[Vec<Rat>], variable_count: usize) -> Vec<(usize, usize)> {
    let mut pivots = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        if let Some(column) = (0..variable_count).find(|&column| !row[column].is_zero()) {
            pivots.push((column, row_index));
        }
    }
    pivots.sort_by_key(|(column, _)| *column);
    pivots
}

fn format_matrix(rows: &[Vec<Rat>], variables: &[String]) -> String {
    let header = format!("[{} | b]", variables.join("  "));
    let body = rows
        .iter()
        .map(|row| {
            let coefficients = row[..variables.len()]
                .iter()
                .map(rational::plain)
                .collect::<Vec<_>>()
                .join("  ");
            format!(
                "[{coefficients} | {}]",
                rational::plain(&row[variables.len()])
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!("{header}: {body}")
}

fn format_expr_plain(expr: &Expr) -> String {
    match expr {
        Expr::Num(value) => rational::plain(value),
        Expr::Const(c) => c.symbol().to_string(),
        Expr::Func(func, inner) => format!("{}({})", func.name(), format_expr_plain(inner)),
        Expr::Var(name) => name.clone(),
        Expr::Neg(inner) => format!("-{}", format_expr_plain(inner)),
        Expr::Add(items) => items
            .iter()
            .map(format_expr_plain)
            .collect::<Vec<_>>()
            .join(" + "),
        Expr::Sub(a, b) => format!("{} - {}", format_expr_plain(a), format_expr_plain(b)),
        Expr::Mul(items) => items
            .iter()
            .map(format_expr_plain)
            .collect::<Vec<_>>()
            .join("*"),
        Expr::Div(a, b) => format!("({})/({})", format_expr_plain(a), format_expr_plain(b)),
        Expr::Pow(a, b) => format!("{}^{}", format_expr_plain(a), format_expr_plain(b)),
        Expr::Sqrt(inner) => format!("sqrt({})", format_expr_plain(inner)),
    }
}
