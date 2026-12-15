//! Exact rational helpers built on top of `num-rational`.
//!
//! Every number that enters the solver is converted to a `BigRational`
//! immediately.  Decimals therefore become exact fractions (0.25 -> 1/4)
//! and the rest of the engine never needs floating point arithmetic.

use std::cmp::Ordering;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub type Rat = BigRational;

pub fn int(n: i64) -> Rat {
    BigRational::from_integer(BigInt::from(n))
}

pub fn from_ints(n: i64, d: i64) -> Rat {
    let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
    BigRational::new(BigInt::from(n), BigInt::from(d))
}

pub fn zero() -> Rat {
    BigRational::zero()
}

pub fn one() -> Rat {
    BigRational::one()
}

pub fn pow(base: &Rat, exponent: u32) -> Rat {
    base.pow(exponent as i32)
}

/// Parse a non-negative decimal such as `12`, `0.5`, `.25` or `12.` into an
/// exact fraction.  A second decimal point must have been rejected already.
pub fn from_decimal_text(text: &str) -> Option<Rat> {
    if text.is_empty() {
        return None;
    }
    let (whole, frac) = match text.split_once('.') {
        Some((w, f)) => (w, f),
        None => (text, ""),
    };
    if whole.is_empty() && frac.is_empty() {
        return None;
    }
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let digits = format!("{}{}", if whole.is_empty() { "0" } else { whole }, frac);
    let numerator = BigInt::parse_bytes(digits.as_bytes(), 10)?;
    let denominator = BigInt::from(10u32).pow(frac.len() as u32);
    Some(BigRational::new(numerator, denominator))
}

pub fn abs(r: &Rat) -> Rat {
    if r.is_negative() {
        -r.clone()
    } else {
        r.clone()
    }
}

pub fn is_integer(r: &Rat) -> bool {
    r.is_integer()
}

pub fn to_f64(r: &Rat) -> f64 {
    match (r.numer().to_f64(), r.denom().to_f64()) {
        (Some(n), Some(d)) if d != 0.0 => n / d,
        _ => {
            // Extremely large rationals: scale both sides down first.
            let n = r.numer().to_f64().unwrap_or(f64::INFINITY);
            let d = r.denom().to_f64().unwrap_or(f64::INFINITY);
            if d.is_finite() && d != 0.0 {
                n / d
            } else {
                0.0
            }
        }
    }
}

/// A comparison that never panics, even for enormous numerators.
pub fn cmp(a: &Rat, b: &Rat) -> Ordering {
    let left = a.numer().clone() * b.denom().clone();
    let right = b.numer().clone() * a.denom().clone();
    left.cmp(&right)
}

/// Integer square root helper for BigInt, used by the radical simplifier.
pub fn isqrt(n: &BigInt) -> Option<BigInt> {
    if n.is_negative() {
        return None;
    }
    let mut low = BigInt::zero();
    let mut high = n.clone() + BigInt::one();
    while low < high {
        let mid = (&low + &high) >> 1;
        if &mid * &mid <= *n {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    let root = low - BigInt::one();
    if &root * &root == *n {
        Some(root)
    } else {
        None
    }
}

pub fn lcm_of_denominators(values: &[&Rat]) -> BigInt {
    let mut l = BigInt::one();
    for value in values {
        l = l.lcm(value.denom());
    }
    l
}

pub fn integer_gcd(values: &[BigInt]) -> BigInt {
    let mut g = BigInt::zero();
    for value in values {
        g = g.gcd(value);
    }
    g
}

/// Plain text rendering: ASCII minus, fractions as `a/b`, integers bare.
pub fn plain(r: &Rat) -> String {
    if is_integer(r) {
        r.numer().to_string()
    } else {
        format!("{}/{}", r.numer(), r.denom())
    }
}

/// Human/monospace rendering: unicode minus, fractions as `a/b`.
pub fn pretty(r: &Rat) -> String {
    if is_integer(r) {
        r.numer().to_string().replace('-', "\u{2212}")
    } else {
        format!("{}/{}", r.numer(), r.denom()).replace('-', "\u{2212}")
    }
}

pub fn latex(r: &Rat) -> String {
    if is_integer(r) {
        r.numer().to_string()
    } else {
        format!("\\frac{{{}}}{{{}}}", r.numer(), r.denom())
    }
}

/// Format a decimal approximation using at most six decimal places.
pub fn approx_f64(value: f64) -> String {
    if !value.is_finite() {
        return "\u{221e}".to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let abs = value.abs();
    if abs >= 1_000_000.0 || abs < 0.0001 {
        let mut s = format!("{:.6e}", value);
        if let Some(pos) = s.find('e') {
            let mantissa = s[..pos].trim_end_matches('0').trim_end_matches('.');
            let exponent = s[pos..].to_string();
            s = format!("{mantissa}{exponent}");
        }
        return normalize_minus(s);
    }
    let mut s = format!("{:.6}", value);
    if s.contains('.') {
        s = s.trim_end_matches('0').to_string();
        if s.ends_with('.') {
            s.push('0');
        }
        // Keep at least four digits after the decimal point for readability.
        if let Some((_, frac)) = s.split_once('.')
            && frac.len() < 4
        {
            let missing = 4 - frac.len();
            s.push_str(&"0".repeat(missing));
        }
    }
    normalize_minus(s)
}

fn normalize_minus(s: String) -> String {
    if let Some(rest) = s.strip_prefix('-') {
        format!("\u{2212}{rest}")
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_are_exact() {
        assert_eq!(from_decimal_text("0.25"), Some(from_ints(1, 4)));
        assert_eq!(from_decimal_text(".5"), Some(from_ints(1, 2)));
        assert_eq!(from_decimal_text("12."), Some(int(12)));
        assert_eq!(from_decimal_text("1.2.3"), None);
    }

    #[test]
    fn integer_square_roots() {
        assert_eq!(isqrt(&BigInt::from(144)), Some(BigInt::from(12)));
        assert_eq!(isqrt(&BigInt::from(145)), None);
    }
}
