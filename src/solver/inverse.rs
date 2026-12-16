//! Inverse functions: given `f(x)`, find `f⁻¹(x)` together with its domain,
//! range and a worked walkthrough.
//!
//! The module reuses the equation solver's exact rational-function machinery
//! (`engine::to_ratfunc`), the polynomial helpers and the quadratic-surd
//! formatter, so every answer stays exact and is presented in the same
//! bilingual shape as the rest of the application.
//!
//! Supported families
//!
//! * linear and fractional-linear (Möbius) functions,
//! * quadratic polynomials (two branches with the exact domain),
//! * higher-degree affine powers `a(x − h)^n + k`,
//! * reciprocal powers `k + a/(x − h)^n`,
//! * simple radical functions `a·sqrt(dx + c) + b`,
//! * the clean degree-two rational cases (`(x² + 1)/x` and `c/(quadratic)`).

use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{Signed, Zero};

use super::engine::{Failure as EngineFailure, to_ratfunc};
use super::math;
use super::numeric;
use super::parser::{self, Expr};
use super::poly::{self, Poly};
use super::rational::{self, Rat};
use super::surd::{self, Surd};
use super::{Assignment, SolutionSet, SolveResponse, Status, Step};
use crate::mathfmt;
use crate::tr;

const CATEGORY_FA: &str = "تابع وارون";
const CATEGORY_EN: &str = "Inverse function";

fn category() -> String {
    tr!(fa: CATEGORY_FA, en: CATEGORY_EN).to_string()
}

// ---------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------

/// Decide whether `solve` should hand an input to the inverse tool.
///
/// Recognised forms: `inverse(...)`, `inv(...)`, `f(x) = ...`, and
/// `y = expr(x)` where the right-hand side uses a different single variable.
pub fn is_inverse_request(input: &str) -> bool {
    let normalized = parser::normalize_input(input);
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return false;
    }
    if has_inverse_keyword(trimmed) {
        return true;
    }
    if trimmed.contains(';') || trimmed.contains('\n') {
        return false;
    }
    let Ok(Some((left, right))) = parser::split_equation(trimmed) else {
        return false;
    };
    let left_compact: String = left.chars().filter(|c| !c.is_whitespace()).collect();
    if parse_function_head(&left_compact).is_some() {
        return true;
    }
    if left_compact.len() == 1
        && left_compact
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
    {
        let dependent = left_compact.to_ascii_lowercase();
        if let Ok(expr) = parser::parse_expression(&right) {
            let mut variables = BTreeSet::new();
            expr.collect_variables(&mut variables);
            if variables.len() == 1 && !variables.contains(&dependent) {
                return true;
            }
        }
    }
    false
}

/// Parse a function definition for the plotter: returns `(variable, expr)`.
pub fn function_for_plot(input: &str) -> Option<(String, Expr)> {
    let normalized = parser::normalize_input(input);
    let function = parse_function(&normalized).ok()?;
    Some((function.var, function.expr))
}

/// Invert the function written in `input`, answering in the ambient language.
pub fn invert(input: &str) -> SolveResponse {
    let normalized = parser::normalize_input(input);
    match invert_inner(&normalized) {
        Ok(outcome) => SolveResponse {
            ok: true,
            input: input.to_string(),
            category: category(),
            status: Status::Solved,
            headline: outcome.headline,
            message: outcome.message,
            hint: None,
            complex: false,
            approximate: false,
            solutions: vec![SolutionSet {
                assignments: vec![outcome.assignment],
            }],
            steps: outcome.steps,
            warnings: outcome.warnings,
            normalized: normalized_text(&normalized),
        },
        Err(failure) => failure.into_response(input, &normalized),
    }
}

fn normalized_text(normalized: &str) -> Option<String> {
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

// ---------------------------------------------------------------------------
// Failures
// ---------------------------------------------------------------------------

struct InvFailure {
    status: Status,
    headline: String,
    message: String,
    hint: Option<String>,
    steps: Vec<Step>,
    warnings: Vec<String>,
}

impl InvFailure {
    fn error(message: impl Into<String>, hint: Option<&str>) -> Self {
        Self {
            status: Status::Error,
            headline: tr!(
                fa: "ورودی تابع درست نیست",
                en: "That function input is not valid"
            )
            .to_string(),
            message: message.into(),
            hint: hint.map(str::to_string),
            steps: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn not_invertible(message: impl Into<String>) -> Self {
        Self {
            status: Status::NoSolution,
            headline: tr!(
                fa: "این تابع وارون‌پذیر نیست",
                en: "This function has no inverse"
            )
            .to_string(),
            message: message.into(),
            hint: Some(
                tr!(
                    fa: "تابع باید یک‌به‌یک باشد تا وارون داشته باشد؛ تابع ثابت یا تابعی که چند مقدار x به یک y می‌رسند وارون ندارد.",
                    en: "A function must be one-to-one to have an inverse; constant functions and functions that send several x values to the same y have none."
                )
                .to_string(),
            ),
            steps: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn unsupported(message: impl Into<String>, hint: Option<String>) -> Self {
        Self {
            status: Status::Unsupported,
            headline: tr!(
                fa: "وارون این تابع با فرمول ساده به دست نیامد",
                en: "No simple closed form for this inverse"
            )
            .to_string(),
            message: message.into(),
            hint: Some(hint.unwrap_or_else(default_support_hint)),
            steps: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn into_response(self, input: &str, normalized: &str) -> SolveResponse {
        SolveResponse {
            ok: self.status != Status::Error,
            input: input.to_string(),
            category: category(),
            status: self.status,
            headline: self.headline,
            message: Some(self.message),
            hint: self.hint,
            complex: false,
            approximate: false,
            solutions: Vec::new(),
            steps: self.steps,
            warnings: self.warnings,
            normalized: normalized_text(normalized),
        }
    }
}

fn default_support_hint() -> String {
    tr!(
        fa: "این نسخه تابع‌های خطی، درجهٔ دوم، کسری (موبیوس)، توانی a(x-h)^n+k، وارون توانی a/(x-h)^n+k و رادیکالی ساده را وارون می‌کند.",
        en: "This version inverts linear, quadratic, fractional (Möbius), power functions a(x-h)^n+k, reciprocal powers a/(x-h)^n+k, and simple radicals."
    )
    .to_string()
}

// ---------------------------------------------------------------------------
// Parsing the function input
// ---------------------------------------------------------------------------

struct Function {
    /// Name used for the inverse label, e.g. `f` gives `f^-1(x)`.
    name: String,
    /// The independent variable of the given function.
    var: String,
    expr: Expr,
    /// Right-hand side text, used in the first worked step.
    rhs_text: String,
    /// Removable discontinuities removed by cancelling a common factor.
    holes: Vec<Hole>,
}

/// A point where the original expression is undefined but the cancelled
/// expression is finite; its `y` value is missing from the range.
struct Hole {
    x_text: String,
    y_text: String,
}

struct InverseOutcome {
    headline: String,
    message: Option<String>,
    assignment: Assignment,
    steps: Vec<Step>,
    warnings: Vec<String>,
}

fn has_inverse_keyword(text: &str) -> bool {
    let trimmed = text.trim();
    for keyword in ["inverse", "inv"] {
        if trimmed.len() >= keyword.len()
            && trimmed.is_char_boundary(keyword.len())
            && trimmed[..keyword.len()].eq_ignore_ascii_case(keyword)
        {
            let rest = &trimmed[keyword.len()..];
            match rest.chars().next() {
                None => return true,
                Some(next) if next == '(' || next.is_whitespace() => return true,
                _ => {}
            }
        }
    }
    false
}

/// If `text` is `inverse(...)`, `inv(...)`, `inverse ...` or `inv ...`, return
/// the wrapped text.
fn strip_wrapper(text: &str) -> Option<String> {
    let trimmed = text.trim();
    for keyword in ["inverse", "inv"] {
        if trimmed.len() >= keyword.len()
            && trimmed.is_char_boundary(keyword.len())
            && trimmed[..keyword.len()].eq_ignore_ascii_case(keyword)
        {
            let rest = trimmed[keyword.len()..].trim_start();
            if rest.is_empty() {
                return Some(String::new());
            }
            if let Some(inner) = strip_outer_parens(rest) {
                return Some(inner);
            }
            // `inverse 2x + 3` — only when the keyword was followed by a space.
            let raw_rest = &trimmed[keyword.len()..];
            if raw_rest.starts_with(char::is_whitespace) {
                return Some(rest.to_string());
            }
        }
    }
    None
}

/// Strip one pair of parentheses that wraps the whole text.
fn strip_outer_parens(text: &str) -> Option<String> {
    let mut chars = text.char_indices();
    let (_, first) = chars.next()?;
    if first != '(' {
        return None;
    }
    let mut depth = 0i32;
    let mut close = None;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    if close + 1 == text.len() {
        Some(text[1..close].trim().to_string())
    } else {
        None
    }
}

/// Recognise `f(x)`, `g(t)`, ... and return `(name, parameter)`.
fn parse_function_head(head: &str) -> Option<(String, String)> {
    let compact: String = head.chars().filter(|c| !c.is_whitespace()).collect();
    let chars: Vec<char> = compact.chars().collect();
    if chars.len() == 4
        && chars[0].is_ascii_alphabetic()
        && chars[1] == '('
        && chars[2].is_ascii_alphabetic()
        && chars[3] == ')'
    {
        Some((
            chars[0].to_ascii_lowercase().to_string(),
            chars[2].to_ascii_lowercase().to_string(),
        ))
    } else {
        None
    }
}

fn parse_failure(error: parser::ParseError) -> InvFailure {
    InvFailure::error(error.message, error.hint.as_deref())
}

fn parse_function(normalized: &str) -> Result<Function, InvFailure> {
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Err(InvFailure::error(
            tr!(
                fa: "برای وارون کردن، یک تابع بنویسید؛ مثلاً f(x) = 2x + 3.",
                en: "Type a function to invert, for example f(x) = 2x + 3."
            ),
            Some(tr!(
                fa: "می‌توانید f(x) = ...، y = ... یا خود عبارت را وارد کنید.",
                en: "You can write f(x) = ..., y = ..., or just the expression."
            )),
        ));
    }
    if let Some(inner) = strip_wrapper(trimmed) {
        return parse_function(&inner);
    }

    match parser::split_equation(trimmed).map_err(parse_failure)? {
        Some((left, right)) => parse_definition(&left, &right),
        None => parse_bare(trimmed),
    }
}

fn parse_definition(left: &str, right: &str) -> Result<Function, InvFailure> {
    let right_trimmed = right.trim();
    if right_trimmed.is_empty() {
        return Err(InvFailure::error(
            tr!(
                fa: "طرف راست تابع خالی است.",
                en: "The right-hand side of the function is empty."
            ),
            Some(tr!(
                fa: "چیزی مانند f(x) = 2x + 3 بنویسید.",
                en: "Write something like f(x) = 2x + 3."
            )),
        ));
    }
    let expr = parser::parse_expression(right_trimmed).map_err(parse_failure)?;
    let mut variables = BTreeSet::new();
    expr.collect_variables(&mut variables);

    if let Some((name, param)) = parse_function_head(left) {
        if let Some(other) = variables.iter().find(|name| **name != param) {
            return Err(InvFailure::error(
                tr!(
                    fa: format!(
                        "تابع {name}({param}) نباید متغیر «{other}» داشته باشد.",
                        name = name,
                        param = param,
                        other = other
                    ),
                    en: format!(
                        "The function {name}({param}) must not contain the variable '{other}'.",
                        name = name,
                        param = param,
                        other = other
                    )
                ),
                Some(tr!(
                    fa: "در تعریف تابع فقط از همان متغیر داخل پرانتز استفاده کنید.",
                    en: "Use only the parameter written in the parentheses inside the function body."
                )),
            ));
        }
        return Ok(Function {
            name,
            var: param,
            expr,
            rhs_text: right_trimmed.to_string(),
            holes: Vec::new(),
        });
    }

    let left_compact: String = left.chars().filter(|c| !c.is_whitespace()).collect();
    if left_compact.len() == 1
        && left_compact
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
    {
        let dependent = left_compact.to_ascii_lowercase();
        if variables.contains(&dependent) {
            return Err(InvFailure::error(
                tr!(
                    fa: format!(
                        "طرف راست نباید شامل «{dependent}» باشد؛ آن متغیر همان خروجی تابع است."
                    ),
                    en: format!(
                        "The right-hand side must not contain '{dependent}'; that is the output variable."
                    )
                ),
                Some(tr!(
                    fa: "تابع را برحسب متغیر دیگری بنویسید؛ مثلاً y = 2x + 3.",
                    en: "Write the function in terms of another variable, for example y = 2x + 3."
                )),
            ));
        }
        if variables.len() > 1 {
            return Err(InvFailure::error(
                tr!(
                    fa: format!(
                        "تابع باید فقط به یک متغیر وابسته باشد؛ متغیرهای یافت‌شده: {}.",
                        variables.iter().cloned().collect::<Vec<_>>().join("، ")
                    ),
                    en: format!(
                        "A function must depend on a single variable; found: {}.",
                        variables.iter().cloned().collect::<Vec<_>>().join(", ")
                    )
                ),
                Some(tr!(
                    fa: "برای وارون کردن، تابعی مانند y = 2x + 3 یا f(x) = x^2 - 1 بنویسید.",
                    en: "To invert, write a function such as y = 2x + 3 or f(x) = x^2 - 1."
                )),
            ));
        }
        let var = variables
            .iter()
            .next()
            .cloned()
            .unwrap_or_else(|| "x".to_string());
        return Ok(Function {
            name: "f".to_string(),
            var,
            expr,
            rhs_text: right_trimmed.to_string(),
            holes: Vec::new(),
        });
    }

    Err(InvFailure::error(
        tr!(
            fa: "برای وارون کردن، تابع را به شکل f(x) = ... یا y = ... بنویسید.",
            en: "To invert a function, write it as f(x) = ... or y = ...."
        ),
        Some(tr!(
            fa: "مثلاً f(x) = 2x + 3 یا y = x^2 - 5x + 6.",
            en: "For example f(x) = 2x + 3 or y = x^2 - 5x + 6."
        )),
    ))
}

fn parse_bare(trimmed: &str) -> Result<Function, InvFailure> {
    let expr = parser::parse_expression(trimmed).map_err(parse_failure)?;
    let mut variables = BTreeSet::new();
    expr.collect_variables(&mut variables);
    if variables.len() > 1 {
        return Err(InvFailure::error(
            tr!(
                fa: format!(
                    "تابع باید فقط به یک متغیر وابسته باشد؛ متغیرهای یافت‌شده: {}.",
                    variables.iter().cloned().collect::<Vec<_>>().join("، ")
                ),
                en: format!(
                    "A function must depend on a single variable; found: {}.",
                    variables.iter().cloned().collect::<Vec<_>>().join(", ")
                )
            ),
            Some(tr!(
                fa: "مثلاً f(x) = 2x + 3 را امتحان کنید.",
                en: "Try something like f(x) = 2x + 3."
            )),
        ));
    }
    let var = variables
        .iter()
        .next()
        .cloned()
        .unwrap_or_else(|| "x".to_string());
    Ok(Function {
        name: "f".to_string(),
        var,
        expr,
        rhs_text: trimmed.to_string(),
        holes: Vec::new(),
    })
}

// ---------------------------------------------------------------------------
// Inversion core
// ---------------------------------------------------------------------------

fn invert_inner(normalized: &str) -> Result<InverseOutcome, InvFailure> {
    let mut func = parse_function(normalized)?;

    let mut variables = BTreeSet::new();
    func.expr.collect_variables(&mut variables);
    if variables.is_empty() {
        return Err(InvFailure::not_invertible(tr!(
            fa: "این تابع ثابت است و مقدار خروجی‌اش همیشه یکی است؛ بنابراین یک‌به‌یک نیست و وارون ندارد.",
            en: "This is a constant function: it always returns the same value, so it is not one-to-one and has no inverse."
        )));
    }

    if let Some(outcome) = try_sqrt_affine(&func) {
        return Ok(outcome);
    }

    let rf = match to_ratfunc(&func.expr, &func.var) {
        Ok(rf) => rf,
        Err(failure) => return Err(map_engine_failure(failure)),
    };
    if rf.den.is_zero() {
        return Err(InvFailure::error(
            tr!(
                fa: "مخرج این عبارت صفر است و تابع تعریف‌نشده می‌شود.",
                en: "The denominator of this expression is zero, so the function is undefined."
            ),
            Some(tr!(
                fa: "مخرج را طوری تغییر دهید که صفر نباشد.",
                en: "Change the denominator so it is not zero."
            )),
        ));
    }

    let holes = find_holes(&rf.num, &rf.den);
    let (num, den) = cancel_common(rf.num, rf.den);
    func.holes = holes;

    if den.is_constant() {
        let divisor = den.coeff(0);
        let polynomial = if divisor == rational::one() {
            num
        } else {
            num.scale(&(rational::one() / divisor))
        };
        return match polynomial.degree() {
            None | Some(0) => Err(InvFailure::not_invertible(tr!(
                fa: "این تابع ثابت است و مقدار خروجی‌اش همیشه یکی است؛ بنابراین یک‌به‌یک نیست و وارون ندارد.",
                en: "This is a constant function: it always returns the same value, so it is not one-to-one and has no inverse."
            ))),
            Some(1) => Ok(invert_linear(&polynomial, &func)),
            Some(2) => Ok(invert_quadratic_poly(&polynomial, &func)),
            Some(degree) => {
                if let Some(outcome) = try_affine_power(&polynomial, degree, &func) {
                    Ok(outcome)
                } else {
                    Err(InvFailure::unsupported(
                        tr!(
                            fa: format!(
                                "این چندجمله‌ای درجهٔ {degree} است و به شکل a(x-h)^n + k نیست؛ برای درجهٔ سه و بالاتر معمولاً وارون فرمول جبری ساده ندارد."
                            ),
                            en: format!(
                                "This is a degree-{degree} polynomial that is not of the form a(x-h)^n + k; inverses of degree three and higher usually have no simple algebraic formula."
                            )
                        ),
                        None,
                    ))
                }
            }
        };
    }

    // Non-constant denominator: rational function.
    if let Some(outcome) = try_reciprocal_power(&num, &den, &func) {
        return Ok(outcome);
    }

    let degree_num = num.degree().unwrap_or(0);
    let degree_den = den.degree().unwrap_or(0);
    let max_degree = degree_num.max(degree_den);
    match max_degree {
        0 => Err(InvFailure::not_invertible(tr!(
            fa: "این تابع ثابت است و مقدار خروجی‌اش همیشه یکی است؛ بنابراین یک‌به‌یک نیست و وارون ندارد.",
            en: "This is a constant function: it always returns the same value, so it is not one-to-one and has no inverse."
        ))),
        1 => Ok(invert_mobius(&num, &den, &func)),
        2 => {
            if degree_den <= 1 || degree_num == 0 {
                Ok(invert_quadratic_rational(&num, &den, &func))
            } else {
                Err(InvFailure::unsupported(
                    tr!(
                        fa: "وارون این تابع کسریِ درجهٔ دوم دو شاخه دارد و در یک نقطهٔ ویژه فرمول درجهٔ دوم پاسخ‌گو نیست؛ این نسخه آن را با فرمول بسته ارائه نمی‌کند.",
                        en: "The inverse of this degree-two rational function has two branches plus an exceptional point, so the quadratic formula alone does not cover it; this version does not present it in closed form."
                    ),
                    Some(tr!(
                        fa: "تابع‌هایی مانند (2x+1)/(x-3)، x^2-5x+6، (x^2+1)/x یا 1/(x^2+1) پشتیبانی می‌شوند.",
                        en: "Supported forms include (2x+1)/(x-3), x^2-5x+6, (x^2+1)/x, and 1/(x^2+1)."
                    )
                    .to_string()),
                ))
            }
        }
        _ => Err(InvFailure::unsupported(
            tr!(
                fa: format!(
                    "این تابع کسری درجهٔ {max_degree} دارد؛ وارون آن با روش‌های این نسخه فرمول بستهٔ ساده ندارد."
                ),
                en: format!(
                    "This rational function has degree {max_degree}; its inverse has no simple closed form with the methods in this version."
                )
            ),
            None,
        )),
    }
}

fn map_engine_failure(failure: EngineFailure) -> InvFailure {
    if failure.status == Status::Error {
        InvFailure::error(failure.message, failure.hint.as_deref())
    } else {
        InvFailure::unsupported(failure.message, Some(default_support_hint()))
    }
}

fn cancel_common(num: Poly, den: Poly) -> (Poly, Poly) {
    if num.is_zero() || den.is_zero() {
        return (num, den);
    }
    let divisor = poly_gcd(&num, &den);
    if divisor.degree().unwrap_or(0) >= 1
        && let (Some((nq, _)), Some((dq, _))) = (num.div_rem(&divisor), den.div_rem(&divisor))
    {
        return (nq, dq);
    }
    (num, den)
}

fn poly_gcd(a: &Poly, b: &Poly) -> Poly {
    let mut left = a.clone();
    let mut right = b.clone();
    while !right.is_zero() {
        let remainder = left.div_rem(&right).map(|(_, r)| r).unwrap_or_default();
        left = right;
        right = remainder;
    }
    if let Some(leading) = left.leading().cloned()
        && !leading.is_zero()
    {
        left = left.scale(&(rational::one() / leading));
    }
    left
}

fn eval_poly_f64(polynomial: &Poly, x: f64) -> f64 {
    let mut value = 0.0;
    for coefficient in polynomial.coeffs.iter().rev() {
        value = value * x + rational::to_f64(coefficient);
    }
    value
}

fn real_root_values(polynomial: &Poly) -> Vec<(f64, String)> {
    match polynomial.degree() {
        None | Some(0) => Vec::new(),
        Some(1) => {
            let root = -polynomial.coeff(0) / polynomial.coeff(1);
            vec![(rational::to_f64(&root), rational::pretty(&root))]
        }
        Some(2) => quadratic_real_roots(
            &polynomial.coeff(2),
            &polynomial.coeff(1),
            &polynomial.coeff(0),
        ),
        Some(_) => {
            let coefficients = numeric::coefficients_from_rationals(&polynomial.coeffs);
            let mut roots: Vec<(f64, String)> = numeric::roots(&coefficients)
                .into_iter()
                .filter(|value| value.is_real())
                .map(|value| {
                    let text = numeric::snap_rational(value.re)
                        .filter(|candidate| polynomial.eval(candidate).is_zero())
                        .map(|candidate| rational::pretty(&candidate))
                        .unwrap_or_else(|| rational::approx_f64(value.re));
                    (value.re, text)
                })
                .collect();
            roots.sort_by(|left, right| left.0.total_cmp(&right.0));
            roots
        }
    }
}

/// Roots of the original denominator that disappeared after cancelling a
/// common factor: the original function is undefined there, so those inputs
/// (and the corresponding outputs) are missing from the domain and range.
fn find_holes(original_num: &Poly, original_den: &Poly) -> Vec<Hole> {
    if original_den.is_constant() || original_den.is_zero() {
        return Vec::new();
    }
    let reduced = cancel_common(original_num.clone(), original_den.clone());
    let mut holes = Vec::new();
    for (root_value, root_text) in real_root_values(original_den) {
        let denominator_at_root = eval_poly_f64(&reduced.1, root_value);
        if denominator_at_root.abs() < 1e-9 {
            continue; // a genuine pole, still visible in the reduced function
        }
        let numerator_at_root = eval_poly_f64(&reduced.0, root_value);
        let y_value = numerator_at_root / denominator_at_root;
        let y_text = numeric::snap_rational(y_value)
            .map(|value| rational::pretty(&value))
            .unwrap_or_else(|| rational::approx_f64(y_value));
        holes.push(Hole {
            x_text: root_text,
            y_text,
        });
    }
    holes
}

fn append_exclusions(base: &str, exclusions: &[String]) -> String {
    if exclusions.is_empty() {
        return base.to_string();
    }
    if base == all_reals() {
        return all_reals_except(exclusions);
    }
    tr!(
        fa: format!("{base} و {}", exclusions.join("، ")),
        en: format!("{base} and {}", exclusions.join(", "))
    )
}

fn adjust_domain_range(func: &Function, domain: String, range: String) -> (String, String) {
    if func.holes.is_empty() {
        return (domain, range);
    }
    let domain_exclusions: Vec<String> = func
        .holes
        .iter()
        .map(|hole| format!("x ≠ {}", hole.y_text))
        .collect();
    let range_exclusions: Vec<String> = func
        .holes
        .iter()
        .map(|hole| format!("x ≠ {}", hole.x_text))
        .collect();
    (
        append_exclusions(&domain, &domain_exclusions),
        append_exclusions(&range, &range_exclusions),
    )
}

// ---------------------------------------------------------------------------
// Step builders shared by every family
// ---------------------------------------------------------------------------

fn single_headline() -> String {
    tr!(fa: "یک شاخه", en: "Single branch").to_string()
}

fn two_branch_headline() -> String {
    tr!(fa: "دو شاخه", en: "Two branches").to_string()
}

fn write_function_step(func: &Function) -> Step {
    let plain = format!("y = {}", func.rhs_text);
    Step::new(tr!(
        fa: "تابع را به شکل y = f(x) بنویسید",
        en: "Write the function as y = f(x)"
    ))
    .detail(tr!(
        fa: "طرفین را با y برابر قرار دهید و متغیر را مجهول بگیرید.",
        en: "Set y equal to the function and treat the variable as the unknown."
    ))
    .math(
        math::text(mathfmt::pretty(&plain)),
        format!("y = {}", func.rhs_text),
    )
}

fn swap_step(func: &Function, inverse_plain: &str) -> Step {
    let lhs = format!("{}^-1(x)", func.name);
    let plain = format!("{lhs} = {inverse_plain}");
    Step::new(tr!(
        fa: "x و y را جابه‌جا کنید",
        en: "Swap x and y"
    ))
    .detail(tr!(
        fa: "با عوض کردن نقش دو متغیر، فرمول وارون به دست می‌آید.",
        en: "Exchanging the two variables turns the rule for x into the inverse function."
    ))
    .math(
        math::text(mathfmt::pretty(&plain)),
        format!("{lhs} = {inverse_plain}"),
    )
}

fn summary_message(domain: &str, range: &str, branch: Option<&str>) -> String {
    let base = format!(
        "{} {} · {} {}",
        tr!(
            fa: "دامنهٔ تابع وارون:",
            en: "Domain of the inverse:"
        ),
        domain,
        tr!(fa: "برد تابع وارون:", en: "Range of the inverse:"),
        range
    );
    match branch {
        Some(branch) => format!("{branch} {base}"),
        None => base,
    }
}

fn domain_range_step(func: &Function, domain: &str, range: &str, branch: Option<&str>) -> Step {
    let mut detail = format!(
        "{} {} · {} {}",
        tr!(
            fa: "دامنهٔ تابع وارون برابر برد تابع اصلی است:",
            en: "The domain of the inverse is the range of the original:"
        ),
        domain,
        tr!(
            fa: "برد تابع وارون برابر دامنهٔ تابع اصلی است:",
            en: "the range of the inverse is the domain of the original:"
        ),
        range
    );
    if let Some(branch) = branch {
        detail = format!("{branch} {detail}");
    }
    if !func.holes.is_empty() {
        let holes_fa: Vec<String> = func
            .holes
            .iter()
            .map(|hole| format!("x = {}", hole.x_text))
            .collect();
        let holes_en: Vec<String> = func
            .holes
            .iter()
            .map(|hole| format!("x = {}", hole.x_text))
            .collect();
        let note = tr!(
            fa: format!(
                "توجه: تابع اصلی در {} تعریف نشده است (حفرهٔ قابل رفع)؛ این مقادیر از دامنه و برد کنار گذاشته می‌شوند.",
                holes_fa.join("، ")
            ),
            en: format!(
                "Note: the original function is undefined at {} (a removable hole); those values are excluded from the domain and range.",
                holes_en.join(", ")
            )
        );
        detail = format!("{detail} {note}");
    }
    Step::new(tr!(
        fa: "دامنه، برد و شاخه‌ها را بررسی کنید",
        en: "Check the domain, range and branches"
    ))
    .detail(detail)
}

fn make_assignment(func: &Function, plain: &str) -> Assignment {
    Assignment {
        variable: format!("{}^-1(x)", func.name),
        exact: math::text(mathfmt::pretty(plain)),
        plain: plain.to_string(),
        latex: plain.to_string(),
        approx: Vec::new(),
        complex: false,
        approximate: false,
        numeric: None,
        multiplicity: None,
    }
}

fn finish(
    func: &Function,
    plain: &str,
    two_branches: bool,
    domain: &str,
    range: &str,
    branch: Option<String>,
    steps: Vec<Step>,
) -> InverseOutcome {
    InverseOutcome {
        headline: if two_branches {
            two_branch_headline()
        } else {
            single_headline()
        },
        message: Some(summary_message(domain, range, branch.as_deref())),
        assignment: make_assignment(func, plain),
        steps,
        warnings: Vec::new(),
    }
}

fn all_reals() -> String {
    tr!(
        fa: "همهٔ اعداد حقیقی",
        en: "all real numbers"
    )
    .to_string()
}

fn all_reals_except(values: &[String]) -> String {
    if values.is_empty() {
        all_reals()
    } else {
        tr!(
            fa: format!(
                "همهٔ اعداد حقیقی به‌جز {}",
                values.join("، ")
            ),
            en: format!("all real numbers except {}", values.join(", "))
        )
    }
}

fn two_branch_note() -> String {
    tr!(
        fa: "این وارون دو شاخه دارد (علامت‌های + و −).",
        en: "This inverse has two branches (the + and − signs)."
    )
    .to_string()
}

// ---------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------

fn single_term(poly: &Poly) -> bool {
    poly.coeffs.iter().filter(|c| !c.is_zero()).count() <= 1
}

/// Canonical plain-text rendering of `num(var) / den(var)`:
/// clears coefficient denominators, divides by the integer gcd and keeps the
/// denominator's leading coefficient positive.
fn format_rational_function(num: Poly, den: Poly, var: &str) -> String {
    if den.is_zero() {
        return "undefined".to_string();
    }
    if num.is_zero() {
        return "0".to_string();
    }

    let refs: Vec<&Rat> = num.coeffs.iter().chain(den.coeffs.iter()).collect();
    let lcm = rational::lcm_of_denominators(&refs);
    let factor = Rat::new(lcm, BigInt::from(1));
    let mut num = num.scale(&factor);
    let mut den = den.scale(&factor);

    let mut integers: Vec<BigInt> = Vec::new();
    for coefficient in num.coeffs.iter().chain(den.coeffs.iter()) {
        if !coefficient.is_zero() {
            integers.push(coefficient.numer().abs());
        }
    }
    let gcd = rational::integer_gcd(&integers);
    if !gcd.is_zero() && gcd != BigInt::from(1) {
        let inverse = Rat::new(BigInt::from(1), gcd);
        num = num.scale(&inverse);
        den = den.scale(&inverse);
    }

    if den.leading().is_some_and(|leading| leading.is_negative()) {
        num = num.neg();
        den = den.neg();
    }

    let num_plain = poly::polynomial_plain(&num, var);
    let den_plain = poly::polynomial_plain(&den, var);

    if den.is_constant() {
        let divisor = den.coeff(0);
        if divisor == rational::one() {
            return num_plain;
        }
        let divisor_plain = rational::plain(&divisor);
        if single_term(&num) {
            return format!("{num_plain}/{divisor_plain}");
        }
        return format!("({num_plain})/{divisor_plain}");
    }

    let num_fmt = if single_term(&num) {
        num_plain
    } else {
        format!("({num_plain})")
    };
    let den_fmt = if single_term(&den) {
        den_plain
    } else {
        format!("({den_plain})")
    };
    format!("{num_fmt}/{den_fmt}")
}

fn format_root(index: u32, inner: &str) -> String {
    match index {
        2 => format!("sqrt({inner})"),
        3 => format!("\u{221b}({inner})"),
        4 => format!("\u{221c}({inner})"),
        other => {
            let simple = inner.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if simple {
                format!("{inner}^(1/{other})")
            } else {
                format!("({inner})^(1/{other})")
            }
        }
    }
}

fn scale_term(coefficient: &Rat, body: &str) -> String {
    if coefficient.is_zero() {
        return "0".to_string();
    }
    if coefficient.is_negative() {
        return format!("-{}", scale_term(&(-coefficient.clone()), body));
    }
    if *coefficient == rational::one() {
        return body.to_string();
    }
    if rational::is_integer(coefficient) {
        return format!("{}{body}", coefficient.numer());
    }
    if coefficient.numer() == &BigInt::from(1) {
        return format!("{body}/{}", coefficient.denom());
    }
    format!("({}/{}){body}", coefficient.numer(), coefficient.denom())
}

fn combine_center(center: &Rat, term: &str, sign: &str) -> String {
    if center.is_zero() {
        if sign == "\u{00b1}" {
            format!("\u{00b1}{term}")
        } else {
            term.to_string()
        }
    } else {
        format!("{} {sign} {term}", rational::plain(center))
    }
}

fn rational_sqrt(value: &Rat) -> Option<Rat> {
    if value.is_negative() {
        return None;
    }
    let numerator = rational::isqrt(value.numer())?;
    let denominator = rational::isqrt(value.denom())?;
    Some(Rat::new(numerator, denominator))
}

/// Largest rational `s ≥ 1` such that `s²` divides every coefficient of
/// `poly`, or `None` when no square factor can be pulled out.
fn common_square_root(poly: &Poly) -> Option<Rat> {
    let mut numerators: Vec<BigInt> = Vec::new();
    let mut lcm = BigInt::from(1);
    for coefficient in &poly.coeffs {
        if coefficient.is_zero() {
            continue;
        }
        numerators.push(coefficient.numer().abs());
        let denominator = coefficient.denom().clone();
        let gcd = lcm.gcd(&denominator);
        lcm = &lcm / &gcd * &denominator;
    }
    if numerators.is_empty() {
        return None;
    }
    let gcd = rational::integer_gcd(&numerators);
    let common = Rat::new(gcd, lcm);
    let (square_root, _radicand) = surd::sqrt_rational(&common);
    if square_root > rational::one() {
        Some(square_root)
    } else {
        None
    }
}

/// Format `(n(x) ± sqrt(Δ(x))) / d(x)` for a quadratic inverse, extracting a
/// common rational square from Δ when that keeps the answer tidy.
fn format_quadratic_inverse(mut n: Poly, mut d: Poly, mut delta: Poly, var: &str) -> String {
    if d.leading().is_some_and(|leading| leading.is_negative()) {
        n = n.neg();
        d = d.neg();
    }
    if let Some(square_root) = common_square_root(&delta) {
        let square = &square_root * &square_root;
        delta = delta.scale(&(rational::one() / &square));
        n = n.scale(&(rational::one() / &square_root));
        d = d.scale(&(rational::one() / &square_root));
    }
    let radical = format!("sqrt({})", poly::polynomial_plain(&delta, var));
    let numerator = if n.is_zero() {
        format!("\u{00b1}{radical}")
    } else {
        format!("{} \u{00b1} {radical}", poly::polynomial_plain(&n, var))
    };
    if d.is_constant() {
        let value = d.coeff(0);
        if value == rational::one() {
            return numerator;
        }
        let value_plain = rational::plain(&value);
        if rational::is_integer(&value) {
            return format!("({numerator})/{value_plain}");
        }
        return format!("({numerator})/({value_plain})");
    }
    if single_term(&d) {
        format!("({numerator})/{}", poly::polynomial_plain(&d, var))
    } else {
        format!("({numerator})/({})", poly::polynomial_plain(&d, var))
    }
}

// ---------------------------------------------------------------------------
// Domain helpers
// ---------------------------------------------------------------------------

/// Real roots of `a x² + b x + c` as `(numeric, pretty)` pairs, ascending.
fn quadratic_real_roots(a: &Rat, b: &Rat, c: &Rat) -> Vec<(f64, String)> {
    let discriminant = b * b - rational::int(4) * a * c;
    if discriminant.is_negative() {
        return Vec::new();
    }
    if discriminant.is_zero() {
        let root = -b / (rational::int(2) * a);
        return vec![(rational::to_f64(&root), rational::pretty(&root))];
    }
    let (coefficient, radicand) = surd::sqrt_rational(&discriminant);
    let center = -b.clone() / (rational::int(2) * a);
    let spread = coefficient / (rational::int(2) * a);
    let plus = Surd::from_parts(
        center.clone(),
        spread.clone(),
        rational::one(),
        radicand.clone(),
        false,
    );
    let minus = Surd::from_parts(center, -spread, rational::one(), radicand, false);
    let mut roots = vec![
        (
            surd::numeric_value(&minus).unwrap_or(0.0),
            surd::format_single(&minus).plain,
        ),
        (
            surd::numeric_value(&plus).unwrap_or(0.0),
            surd::format_single(&plus).plain,
        ),
    ];
    roots.sort_by(|left, right| left.0.total_cmp(&right.0));
    roots
}

/// Real roots of a polynomial of degree at most two.
fn real_roots(poly: &Poly) -> Vec<String> {
    match poly.degree() {
        None | Some(0) => Vec::new(),
        Some(1) => {
            let root = -poly.coeff(0) / poly.coeff(1);
            vec![rational::pretty(&root)]
        }
        Some(2) => quadratic_real_roots(&poly.coeff(2), &poly.coeff(1), &poly.coeff(0))
            .into_iter()
            .map(|(_, text)| text)
            .collect(),
        Some(_) => Vec::new(),
    }
}

/// Describe the region where `poly(x) ≥ 0` for a polynomial of degree ≤ 2,
/// optionally removing one excluded point `x = excluded`.
fn nonnegative_region(poly: &Poly, var: &str, excluded: Option<&Rat>) -> String {
    let with_exclusion = |region: String, excluded: Option<&Rat>| -> String {
        match excluded {
            Some(value) => tr!(
                fa: format!("{region} و {var} ≠ {}", rational::pretty(value)),
                en: format!("{region} and {var} ≠ {}", rational::pretty(value))
            ),
            None => region,
        }
    };
    let same = |left: &Rat, right: f64| (rational::to_f64(left) - right).abs() < 1e-9;
    match poly.degree() {
        None | Some(0) => {
            if poly.coeff(0).is_negative() {
                tr!(fa: "مجموعهٔ تهی", en: "the empty set").to_string()
            } else if let Some(value) = excluded {
                format!("{var} ≠ {}", rational::pretty(value))
            } else {
                all_reals()
            }
        }
        Some(1) => {
            let slope = poly.coeff(1);
            let root = -poly.coeff(0) / &slope;
            let root_f = rational::to_f64(&root);
            let excluded_is_root = excluded.is_some_and(|value| same(value, root_f));
            if slope.is_positive() {
                if excluded_is_root {
                    format!("{var} > {}", rational::pretty(&root))
                } else {
                    with_exclusion(format!("{var} ≥ {}", rational::pretty(&root)), excluded)
                }
            } else if excluded_is_root {
                format!("{var} < {}", rational::pretty(&root))
            } else {
                with_exclusion(format!("{var} ≤ {}", rational::pretty(&root)), excluded)
            }
        }
        Some(2) => {
            let a = poly.coeff(2);
            let b = poly.coeff(1);
            let c = poly.coeff(0);
            let discriminant = &b * &b - rational::int(4) * &a * &c;
            if discriminant.is_negative() {
                if a.is_positive() {
                    match excluded {
                        Some(value) => format!("{var} ≠ {}", rational::pretty(value)),
                        None => all_reals(),
                    }
                } else {
                    tr!(fa: "مجموعهٔ تهی", en: "the empty set").to_string()
                }
            } else {
                let roots = quadratic_real_roots(&a, &b, &c);
                if discriminant.is_zero() {
                    if a.is_positive() {
                        match excluded {
                            Some(value) => format!("{var} ≠ {}", rational::pretty(value)),
                            None => all_reals(),
                        }
                    } else {
                        format!("{var} = {}", roots[0].1)
                    }
                } else {
                    let low = &roots[0];
                    let high = &roots[1];
                    let excludes_low = excluded.is_some_and(|value| same(value, low.0));
                    let excludes_high = excluded.is_some_and(|value| same(value, high.0));
                    if a.is_positive() {
                        let left =
                            format!("{var} {} {}", if excludes_low { "<" } else { "≤" }, low.1);
                        let right =
                            format!("{var} {} {}", if excludes_high { ">" } else { "≥" }, high.1);
                        let combined = format!("{left} {} {right}", tr!(fa: "یا", en: "or"));
                        if excludes_low || excludes_high {
                            combined
                        } else {
                            with_exclusion(combined, excluded)
                        }
                    } else {
                        let left_op = if excludes_low { "<" } else { "≤" };
                        let right_op = if excludes_high { "<" } else { "≤" };
                        let middle = format!("{} {left_op} {var} {right_op} {}", low.1, high.1);
                        if excludes_low || excludes_high {
                            middle
                        } else {
                            with_exclusion(middle, excluded)
                        }
                    }
                }
            }
        }
        Some(_) => all_reals(),
    }
}

fn describe_roots(poly: &Poly, var: &str) -> String {
    let roots = real_roots(poly);
    let values: Vec<String> = roots
        .into_iter()
        .map(|root| format!("{var} = {root}"))
        .collect();
    all_reals_except(&values)
}

// ---------------------------------------------------------------------------
// Linear: f(x) = a x + b
// ---------------------------------------------------------------------------

fn invert_linear(polynomial: &Poly, func: &Function) -> InverseOutcome {
    let a = polynomial.coeff(1);
    let b = polynomial.coeff(0);

    // x = (y - b) / a
    let num = Poly::from_coeffs(vec![-b.clone(), rational::one()]);
    let den = Poly::constant(a.clone());
    let plain_y = format_rational_function(num.clone(), den.clone(), "y");
    let plain = format_rational_function(num, den, "x");

    let mut steps = vec![write_function_step(func)];
    steps.push(
        Step::new(tr!(
            fa: "معادله را برای x حل کنید",
            en: "Solve the equation for x"
        ))
        .detail(tr!(
            fa: "جملهٔ ثابت را به طرف دیگر ببرید و دو طرف را بر ضریب x تقسیم کنید.",
            en: "Move the constant term to the other side, then divide both sides by the coefficient of x."
        ))
        .math(
            math::text(mathfmt::pretty(&format!("x = {plain_y}"))),
            format!("x = {plain_y}"),
        ),
    );
    steps.push(swap_step(func, &plain));

    let (domain, range) = adjust_domain_range(func, all_reals(), all_reals());
    steps.push(domain_range_step(func, &domain, &range, None));

    finish(func, &plain, false, &domain, &range, None, steps)
}

// ---------------------------------------------------------------------------
// Fractional-linear (Möbius): f(x) = (p1 x + p0) / (q1 x + q0)
// ---------------------------------------------------------------------------

fn invert_mobius(num: &Poly, den: &Poly, func: &Function) -> InverseOutcome {
    let p0 = num.coeff(0);
    let p1 = num.coeff(1);
    let q0 = den.coeff(0);
    let q1 = den.coeff(1);

    // x = (p0 - q0 y) / (q1 y - p1)
    let inverse_num = Poly::from_coeffs(vec![p0.clone(), -q0.clone()]);
    let inverse_den = Poly::from_coeffs(vec![-p1.clone(), q1.clone()]);
    let plain_y = format_rational_function(inverse_num.clone(), inverse_den.clone(), "y");
    let plain = format_rational_function(inverse_num, inverse_den, "x");

    let mut steps = vec![write_function_step(func)];
    steps.push(
        Step::new(tr!(
            fa: "دو طرف را در مخرج ضرب کنید",
            en: "Multiply both sides by the denominator"
        ))
        .detail(tr!(
            fa: format!(
                "دو طرف را در مخرج ضرب کنید: y({}) = {}. سپس جمله‌های دارای x را در یک طرف جمع کنید.",
                poly::polynomial_plain(den, &func.var),
                poly::polynomial_plain(num, &func.var)
            ),
            en: format!(
                "Multiply both sides by the denominator: y({}) = {}. Then collect the x terms on one side.",
                poly::polynomial_plain(den, &func.var),
                poly::polynomial_plain(num, &func.var)
            )
        ))
        .math(
            math::text(mathfmt::pretty(&format!("x = {plain_y}"))),
            format!("x = {plain_y}"),
        ),
    );
    steps.push(swap_step(func, &plain));

    let domain = format!("x ≠ {}", rational::pretty(&(&p1 / &q1)));
    let range = format!("x ≠ {}", rational::pretty(&(-&q0 / &q1)));
    let (domain, range) = adjust_domain_range(func, domain, range);
    steps.push(domain_range_step(func, &domain, &range, None));

    finish(func, &plain, false, &domain, &range, None, steps)
}

// ---------------------------------------------------------------------------
// Quadratic polynomial: f(x) = a x² + b x + c  (two branches)
// ---------------------------------------------------------------------------

fn invert_quadratic_poly(polynomial: &Poly, func: &Function) -> InverseOutcome {
    let a = polynomial.coeff(2);
    let b = polynomial.coeff(1);
    let c = polynomial.coeff(0);
    let var = &func.var;

    let n_poly = Poly::from_coeffs(vec![-b.clone()]);
    let d_poly = Poly::constant(rational::int(2) * &a);
    // Δ(x) = 4a x + (b² - 4ac)
    let delta = Poly::from_coeffs(vec![
        &b * &b - rational::int(4) * &a * &c,
        rational::int(4) * &a,
    ]);
    let plain = format_quadratic_inverse(n_poly, d_poly, delta.clone(), "x");

    // Range of f = domain of f⁻¹: y ≥ c - b²/(4a) when a > 0, else y ≤ ...
    let bound = &c - (&b * &b) / (rational::int(4) * &a);
    let domain = if a.is_positive() {
        format!("x ≥ {}", rational::pretty(&bound))
    } else {
        format!("x ≤ {}", rational::pretty(&bound))
    };
    let (domain, range) = adjust_domain_range(func, domain, all_reals());
    let vertex = -&b / (rational::int(2) * &a);
    let branch = tr!(
        fa: format!(
            "این وارون دو شاخه دارد (علامت‌های + و −) که در رأس سهمی (x = {}) به هم می‌رسند؛ شاخهٔ + مقادیر x ≥ {} و شاخهٔ − مقادیر x ≤ {} را می‌دهد.",
            rational::pretty(&vertex),
            rational::pretty(&vertex),
            rational::pretty(&vertex)
        ),
        en: format!(
            "This inverse has two branches (the + and − signs) that meet at the vertex (x = {}); the + branch gives x ≥ {} and the − branch gives x ≤ {}.",
            rational::pretty(&vertex),
            rational::pretty(&vertex),
            rational::pretty(&vertex)
        )
    );

    let delta_y = poly::polynomial_plain(&delta, "y");
    let mut steps = vec![write_function_step(func)];
    steps.push(
        Step::new(tr!(
            fa: "معادله را به فرم استاندارد بنویسید",
            en: "Write the equation in standard form"
        ))
        .detail(tr!(
            fa: "y را به طرف دیگر ببرید تا یک معادلهٔ درجه دوم برحسب x به دست آید.",
            en: "Move y to the other side to get a quadratic equation in x."
        ))
        .math(
            math::text(mathfmt::pretty(&format!(
                "{} = y",
                poly::polynomial_plain(polynomial, var)
            ))),
            format!("{} = y", poly::polynomial_latex(polynomial, var)),
        ),
    );
    steps.push(
        Step::new(tr!(
            fa: "دلتا و فرمول درجه دوم را به کار ببرید",
            en: "Use the discriminant and the quadratic formula"
        ))
        .detail(tr!(
            fa: format!(
                "Δ = ({b})² − 4({a})(({c}) − y) = {delta_y}. شرط Δ ≥ 0 دامنهٔ وارون را مشخص می‌کند.",
                b = rational::plain(&b),
                a = rational::plain(&a),
                c = rational::plain(&c),
                delta_y = delta_y
            ),
            en: format!(
                "Δ = ({b})² - 4({a})(({c}) - y) = {delta_y}. The condition Δ ≥ 0 determines the domain of the inverse.",
                b = rational::plain(&b),
                a = rational::plain(&a),
                c = rational::plain(&c),
                delta_y = delta_y
            )
        ))
        .math(
            math::text(mathfmt::pretty(&format!(
                "{var} = (-({b}) ± sqrt({delta_y})) / (2({a}))",
                var = var,
                b = rational::plain(&b),
                a = rational::plain(&a),
                delta_y = delta_y
            ))),
            format!(
                "{var} = \\frac{{-({}) \\pm \\sqrt{{{}}}}}{{2({})}}",
                rational::latex(&b),
                poly::polynomial_latex(&delta, "y"),
                rational::latex(&a)
            ),
        ),
    );
    steps.push(swap_step(func, &plain));
    steps.push(domain_range_step(func, &domain, &range, Some(&branch)));

    finish(func, &plain, true, &domain, &range, Some(branch), steps)
}

// ---------------------------------------------------------------------------
// Degree-two rational functions with a clean quadratic formula
// ---------------------------------------------------------------------------

fn invert_quadratic_rational(num: &Poly, den: &Poly, func: &Function) -> InverseOutcome {
    let p0 = num.coeff(0);
    let p1 = num.coeff(1);
    let p2 = num.coeff(2);
    let q0 = den.coeff(0);
    let q1 = den.coeff(1);
    let q2 = den.coeff(2);

    // P(x) - y Q(x) = 0  →  c2(y) x² + c1(y) x + c0(y) = 0,  c_i(y) = p_i - q_i y.
    let n_poly = Poly::from_coeffs(vec![-p1.clone(), q1.clone()]);
    let d_poly = Poly::from_coeffs(vec![
        rational::int(2) * &p2,
        -rational::int(2) * &q2.clone(),
    ]);
    let delta_c = &p1 * &p1 - rational::int(4) * &p2 * &p0;
    let delta_b = -rational::int(2) * &p1 * &q1 + rational::int(4) * (&p2 * &q0 + &q2 * &p0);
    let delta_a = &q1 * &q1 - rational::int(4) * &q2 * &q0;
    let delta = Poly::from_coeffs(vec![delta_c, delta_b, delta_a]);

    let plain_y = format_quadratic_inverse(n_poly.clone(), d_poly.clone(), delta.clone(), "y");
    let plain = format_quadratic_inverse(n_poly.clone(), d_poly.clone(), delta.clone(), "x");

    let excluded = if q2.is_zero() { None } else { Some(&p2 / &q2) };
    let domain = nonnegative_region(&delta, "x", excluded.as_ref());
    let range = describe_roots(den, "x");
    let (domain, range) = adjust_domain_range(func, domain, range);
    let branch = two_branch_note();
    let delta_y = poly::polynomial_plain(&delta, "y");

    let coefficient_2 =
        poly::polynomial_plain(&Poly::from_coeffs(vec![p2.clone(), -q2.clone()]), "y");
    let coefficient_1 =
        poly::polynomial_plain(&Poly::from_coeffs(vec![p1.clone(), -q1.clone()]), "y");
    let coefficient_0 =
        poly::polynomial_plain(&Poly::from_coeffs(vec![p0.clone(), -q0.clone()]), "y");
    let mut steps = vec![write_function_step(func)];
    steps.push(
        Step::new(tr!(
            fa: "معادله را مرتب کنید",
            en: "Rearrange the equation"
        ))
        .detail(tr!(
            fa: format!(
                "دو طرف را در مخرج ضرب کنید و برحسب x مرتب کنید: ({coefficient_2})x² + ({coefficient_1})x + ({coefficient_0}) = 0. سپس دلتا را برحسب y حساب کنید: Δ(y) = {delta_y}."
            ),
            en: format!(
                "Multiply both sides by the denominator and collect in x: ({coefficient_2})x² + ({coefficient_1})x + ({coefficient_0}) = 0. Then compute the discriminant in y: Δ(y) = {delta_y}."
            )
        ))
        .math(
            math::text(mathfmt::pretty(&format!("Δ(y) = {delta_y}"))),
            format!("\\Delta(y) = {}", poly::polynomial_latex(&delta, "y")),
        ),
    );
    steps.push(
        Step::new(tr!(
            fa: "فرمول درجه دوم را به کار ببرید",
            en: "Apply the quadratic formula"
        ))
        .detail(tr!(
            fa: format!(
                "ریشه‌های معادلهٔ درجه دوم برحسب y به دست می‌آیند: x = ({} ± sqrt({})) / ({}). شرط Δ(x) ≥ 0 و صفر نبودن مخرج، دامنهٔ وارون را تعیین می‌کند.",
                poly::polynomial_plain(&n_poly, "y"),
                delta_y,
                poly::polynomial_plain(&d_poly, "y")
            ),
            en: format!(
                "The quadratic formula in terms of y gives x = ({} ± sqrt({})) / ({}). The condition Δ(x) ≥ 0 together with a nonzero denominator determines the domain of the inverse.",
                poly::polynomial_plain(&n_poly, "y"),
                delta_y,
                poly::polynomial_plain(&d_poly, "y")
            )
        ))
        .math(
            math::text(mathfmt::pretty(&format!("x = {plain_y}"))),
            format!("x = {plain_y}"),
        ),
    );
    steps.push(swap_step(func, &plain));
    steps.push(domain_range_step(func, &domain, &range, Some(&branch)));

    finish(func, &plain, true, &domain, &range, Some(branch), steps)
}

// ---------------------------------------------------------------------------
// Reciprocal powers: f(x) = k + a / (x - h)^n
// ---------------------------------------------------------------------------

fn try_reciprocal_power(num: &Poly, den: &Poly, func: &Function) -> Option<InverseOutcome> {
    let degree = den.degree()?;
    if degree < 2 {
        return None;
    }
    let leading = den.leading()?.clone();
    let inverse_leading = rational::one() / &leading;
    let den_monic = den.scale(&inverse_leading);
    let num_monic = num.scale(&inverse_leading);

    // den_monic = (x - h)^n  →  coefficient of x^(n-1) is -n h.
    let h = -den_monic.coeff(degree - 1) / rational::int(degree as i64);
    let power = Poly::from_coeffs(vec![-h.clone(), rational::one()]).pow(degree as u32);
    if power != den_monic {
        return None;
    }

    let num_degree = num_monic.degree().unwrap_or(0);
    let (k, residual) = if num_degree == degree {
        let k = num_monic.leading()?.clone();
        (k.clone(), num_monic.sub(&power.scale(&k)))
    } else if num_degree < degree {
        (rational::zero(), num_monic.clone())
    } else {
        return None;
    };
    if residual.degree().unwrap_or(0) != 0 {
        return None;
    }
    let a = residual.coeff(0);
    if a.is_zero() {
        return None;
    }

    // y = k + a / (x - h)^n  →  x = h ± root_n(a / (y - k)).
    let inner_poly = |var: &str| {
        format_rational_function(
            Poly::constant(a.clone()),
            Poly::from_coeffs(vec![-k.clone(), rational::one()]),
            var,
        )
    };
    let inner_y = inner_poly("y");
    let inner_x = inner_poly("x");
    let even = degree % 2 == 0;
    let sign = if even { "\u{00b1}" } else { "+" };
    let plain_y = combine_center(&h, &format_root(degree as u32, &inner_y), sign);
    let plain = combine_center(&h, &format_root(degree as u32, &inner_x), sign);

    let domain = if even {
        if a.is_positive() {
            format!("x > {}", rational::pretty(&k))
        } else {
            format!("x < {}", rational::pretty(&k))
        }
    } else {
        format!("x ≠ {}", rational::pretty(&k))
    };
    let range = format!("x ≠ {}", rational::pretty(&h));
    let (domain, range) = adjust_domain_range(func, domain, range);
    let branch = if even { Some(two_branch_note()) } else { None };

    let mut steps = vec![write_function_step(func)];
    steps.push(
        Step::new(tr!(
            fa: "کسر را جدا کنید",
            en: "Isolate the fraction"
        ))
        .detail(tr!(
            fa: "k را به طرف دیگر ببرید و دو طرف را معکوس کنید تا توان تنها بماند.",
            en: "Move k to the other side and take reciprocals so the power stands alone."
        ))
        .math(
            math::text(mathfmt::pretty(&format!(
                "({} - ({}))^{} = {}",
                func.var,
                rational::plain(&h),
                degree,
                inner_y
            ))),
            format!("(x - ({}))^{} = {}", rational::latex(&h), degree, inner_y),
        ),
    );
    steps.push(
        Step::new(root_step_title(degree as u32))
            .detail(tr!(
                fa: format!(
                    "از دو طرف {} بگیرید تا {} برحسب y به دست آید.",
                    root_noun_fa(degree as u32),
                    func.var
                ),
                en: format!(
                    "Take the {} of both sides to obtain {} in terms of y.",
                    root_noun_en(degree as u32),
                    func.var
                )
            ))
            .math(
                math::text(mathfmt::pretty(&format!("{} = {plain_y}", func.var))),
                format!("{} = {plain_y}", func.var),
            ),
    );
    steps.push(swap_step(func, &plain));
    steps.push(domain_range_step(func, &domain, &range, branch.as_deref()));

    Some(finish(func, &plain, even, &domain, &range, branch, steps))
}

// ---------------------------------------------------------------------------
// Affine powers of degree three or more: f(x) = a (x - h)^n + k
// ---------------------------------------------------------------------------

fn try_affine_power(polynomial: &Poly, degree: usize, func: &Function) -> Option<InverseOutcome> {
    let a = polynomial.leading()?.clone();
    let h = -polynomial.coeff(degree - 1) / (rational::int(degree as i64) * &a);
    let shifted = Poly::from_coeffs(vec![-h.clone(), rational::one()]).pow(degree as u32);
    let scaled = shifted.scale(&a);
    let residual = polynomial.sub(&scaled);
    if residual.degree().unwrap_or(0) != 0 {
        return None;
    }
    let k = residual.coeff(0);

    // x = h ± root_n((y - k) / a)
    let build = |var: &str| -> String {
        let inner_poly = Poly::from_coeffs(vec![-k.clone(), rational::one()]);
        let inner = format_rational_function(inner_poly, Poly::constant(a.clone()), var);
        let even = degree.is_multiple_of(2);
        if even && degree == 2 {
            // Not reached for degree ≥ 3; kept for completeness.
            if let Some(square_root) = rational_sqrt(&a) {
                let coefficient = rational::one() / square_root;
                let body = format_root(
                    2,
                    &format_rational_function(
                        Poly::from_coeffs(vec![-k.clone(), rational::one()]),
                        Poly::constant(rational::one()),
                        var,
                    ),
                );
                return combine_center(&h, &scale_term(&coefficient, &body), "\u{00b1}");
            }
        }
        let body = format_root(degree as u32, &inner);
        let sign = if even { "\u{00b1}" } else { "+" };
        combine_center(&h, &body, sign)
    };
    let plain_y = build("y");
    let plain = build("x");

    let even = degree.is_multiple_of(2);
    let domain = if even {
        if a.is_positive() {
            format!("x ≥ {}", rational::pretty(&k))
        } else {
            format!("x ≤ {}", rational::pretty(&k))
        }
    } else {
        all_reals()
    };
    let (domain, range) = adjust_domain_range(func, domain, all_reals());
    let branch = if even { Some(two_branch_note()) } else { None };

    let inner_y = format_rational_function(
        Poly::from_coeffs(vec![-k.clone(), rational::one()]),
        Poly::constant(a.clone()),
        "y",
    );
    let mut steps = vec![write_function_step(func)];
    steps.push(
        Step::new(tr!(
            fa: "توان را جدا کنید",
            en: "Isolate the power"
        ))
        .detail(tr!(
            fa: format!(
                "k را به طرف دیگر ببرید و بر {} تقسیم کنید تا توان تنها بماند.",
                rational::pretty(&a)
            ),
            en: format!(
                "Move k to the other side and divide by {} so the power stands alone.",
                rational::pretty(&a)
            )
        ))
        .math(
            math::text(mathfmt::pretty(&format!(
                "({} - ({}))^{} = {}",
                func.var,
                rational::plain(&h),
                degree,
                inner_y
            ))),
            format!("(x - ({}))^{} = {}", rational::latex(&h), degree, inner_y),
        ),
    );
    steps.push(
        Step::new(root_step_title(degree as u32))
            .detail(tr!(
                fa: format!(
                    "از دو طرف {} بگیرید تا {} برحسب y به دست آید.",
                    root_noun_fa(degree as u32),
                    func.var
                ),
                en: format!(
                    "Take the {} of both sides to obtain {} in terms of y.",
                    root_noun_en(degree as u32),
                    func.var
                )
            ))
            .math(
                math::text(mathfmt::pretty(&format!("{} = {plain_y}", func.var))),
                format!("{} = {plain_y}", func.var),
            ),
    );
    steps.push(swap_step(func, &plain));
    steps.push(domain_range_step(func, &domain, &range, branch.as_deref()));

    Some(finish(func, &plain, even, &domain, &range, branch, steps))
}

fn root_step_title(index: u32) -> String {
    tr!(
        fa: format!("از دو طرف {} بگیرید", root_noun_fa(index)),
        en: format!("Take the {} of both sides", root_noun_en(index))
    )
}

fn root_noun_fa(index: u32) -> &'static str {
    match index {
        2 => "ریشهٔ دوم",
        3 => "ریشهٔ سوم",
        4 => "ریشهٔ چهارم",
        _ => "ریشه",
    }
}

fn root_noun_en(index: u32) -> &'static str {
    match index {
        2 => "square root",
        3 => "cube root",
        4 => "fourth root",
        _ => "n-th root",
    }
}

// ---------------------------------------------------------------------------
// Simple radical functions: f(x) = a·sqrt(d x + c) + b
// ---------------------------------------------------------------------------

fn contains_radical(expr: &Expr) -> bool {
    expr.contains_sqrt()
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

fn try_sqrt_affine(func: &Function) -> Option<InverseOutcome> {
    let var = &func.var;
    let mut terms = Vec::new();
    flatten_sum(&func.expr, 1, &mut terms);
    let radical_positions: Vec<usize> = terms
        .iter()
        .enumerate()
        .filter(|(_, (_, term))| contains_radical(term))
        .map(|(index, _)| index)
        .collect();
    if radical_positions.len() != 1 {
        return None;
    }
    let position = radical_positions[0];
    let (sign, radical_term) = &terms[position];
    let (coefficient, radicand) = split_radical(radical_term)?;
    let a = coefficient * rational::int(i64::from(*sign));
    if a.is_zero() {
        return None;
    }

    let mut b = rational::zero();
    for (index, (other_sign, other)) in terms.iter().enumerate() {
        if index == position {
            continue;
        }
        if other.contains_var() || other.contains_sqrt() {
            return None;
        }
        let value = parser::eval_constant(other).ok()?;
        b += rational::int(i64::from(*other_sign)) * value;
    }

    // The radicand must be a non-constant linear expression d·x + c.
    let rf = to_ratfunc(&radicand, var).ok()?;
    if !rf.den.is_constant() {
        return None;
    }
    let den_value = rf.den.coeff(0);
    if den_value.is_zero() {
        return None;
    }
    let linear = rf.num.scale(&(rational::one() / den_value));
    if linear.degree() != Some(1) {
        return None;
    }
    let d = linear.coeff(1);
    let c = linear.coeff(0);

    // x = (((y - b) / a)² - c) / d
    let a2 = &a * &a;
    let coeff_2 = rational::one() / &a2 / &d;
    let coeff_1 = (-rational::int(2) * &b) / &a2 / &d;
    let coeff_0 = ((&b * &b) / &a2 - &c) / &d;
    let polynomial_y = Poly::from_coeffs(vec![coeff_0, coeff_1, coeff_2]);
    let plain_y =
        format_rational_function(polynomial_y.clone(), Poly::constant(rational::one()), "y");
    let plain = format_rational_function(polynomial_y, Poly::constant(rational::one()), "x");

    let domain = if a.is_positive() {
        format!("x ≥ {}", rational::pretty(&b))
    } else {
        format!("x ≤ {}", rational::pretty(&b))
    };
    let radicand_bound = -&c / &d;
    let range = if d.is_positive() {
        format!("x ≥ {}", rational::pretty(&radicand_bound))
    } else {
        format!("x ≤ {}", rational::pretty(&radicand_bound))
    };
    let (domain, range) = adjust_domain_range(func, domain, range);

    let radicand_plain = poly::polynomial_plain(&linear, var);
    let mut steps = vec![write_function_step(func)];
    steps.push(
        Step::new(tr!(
            fa: "ریشهٔ دوم را جدا کنید",
            en: "Isolate the square root"
        ))
        .detail(if a == rational::one() {
            tr!(
                fa: format!(
                    "جمله‌های بدون ریشه را به طرف دیگر ببرید. شرط y ≥ {} باید برقرار باشد.",
                    rational::pretty(&b)
                ),
                en: format!(
                    "Move the terms without a root to the other side. The condition y ≥ {} must hold.",
                    rational::pretty(&b)
                )
            )
        } else {
            tr!(
                fa: format!(
                    "جمله‌های بدون ریشه را به طرف دیگر ببرید و بر {} تقسیم کنید. شرط (y − ({})) / ({}) ≥ 0 باید برقرار باشد.",
                    rational::pretty(&a),
                    rational::pretty(&b),
                    rational::pretty(&a)
                ),
                en: format!(
                    "Move the terms without a root to the other side and divide by {}. The condition (y - ({})) / ({}) ≥ 0 must hold.",
                    rational::pretty(&a),
                    rational::pretty(&b),
                    rational::pretty(&a)
                )
            )
        })
        .math(
            math::text(mathfmt::pretty(&format!(
                "sqrt({radicand_plain}) = (y - ({})) / ({})",
                rational::plain(&b),
                rational::plain(&a)
            ))),
            format!("\\sqrt{{{}}} = \\frac{{y - ({})}}{{{}}}", radicand_plain, rational::latex(&b), rational::latex(&a)),
        ),
    );
    steps.push(
        Step::new(tr!(
            fa: "دو طرف را به توان دو برسانید",
            en: "Square both sides"
        ))
        .detail(tr!(
            fa: "توان دو ریشه را برمی‌دارد؛ شرط بالا تضمین می‌کند جواب اضافی وارد نشود.",
            en: "Squaring removes the root; the condition above keeps extraneous values out."
        ))
        .math(
            math::text(mathfmt::pretty(&format!(
                "{radicand_plain} = ((y - ({})) / ({}))^2",
                rational::plain(&b),
                rational::plain(&a)
            ))),
            format!(
                "{} = \\left(\\frac{{y - ({})}}{{{}}}\\right)^2",
                radicand_plain,
                rational::latex(&b),
                rational::latex(&a)
            ),
        ),
    );
    steps.push(
        Step::new(tr!(
            fa: "معادله را برای x حل کنید",
            en: "Solve for x"
        ))
        .detail({
            let mut parts_fa: Vec<String> = Vec::new();
            let mut parts_en: Vec<String> = Vec::new();
            if d != rational::one() {
                parts_fa.push(format!("دو طرف را بر {} تقسیم کنید", rational::pretty(&d)));
                parts_en.push(format!("divide both sides by {}", rational::pretty(&d)));
            }
            if !c.is_zero() {
                parts_fa.push(format!("{} را به طرف دیگر ببرید", rational::pretty(&c)));
                parts_en.push(format!("move {} to the other side", rational::pretty(&c)));
            }
            if parts_fa.is_empty() {
                tr!(
                    fa: "عبارت مستقیماً برحسب y به دست می‌آید.".to_string(),
                    en: "The expression for x follows directly in terms of y.".to_string()
                )
            } else {
                tr!(
                    fa: format!("{} تا x تنها بماند.", parts_fa.join(" و ")),
                    en: format!("{} so that x stands alone.", parts_en.join(" and "))
                )
            }
        })
        .math(
            math::text(mathfmt::pretty(&format!("{} = {plain_y}", func.var))),
            format!("{} = {plain_y}", func.var),
        ),
    );
    steps.push(swap_step(func, &plain));
    steps.push(domain_range_step(func, &domain, &range, None));

    Some(finish(func, &plain, false, &domain, &range, None, steps))
}
