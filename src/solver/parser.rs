//! Forgiving equation parser.
//!
//! Accepts `^` and `**`, implicit multiplication (`2x`, `3(x+1)`), unicode
//! `√` and superscripts, arbitrary spaces, mixed-case variables and exact
//! decimal literals.

use std::collections::BTreeSet;

use num_traits::Signed;

use super::rational::{self, Rat};
use crate::tr;

/// Mathematical functions understood by the parser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Cot,
    Asin,
    Acos,
    Atan,
    Log,
    Ln,
    Log2,
    Exp,
    Abs,
}

impl Func {
    pub fn from_name(name: &str) -> Option<Func> {
        Some(match name {
            "sin" => Func::Sin,
            "cos" => Func::Cos,
            "tan" => Func::Tan,
            "cot" => Func::Cot,
            "asin" | "arcsin" => Func::Asin,
            "acos" | "arccos" => Func::Acos,
            "atan" | "arctan" => Func::Atan,
            "log" => Func::Log,
            "ln" => Func::Ln,
            "log2" => Func::Log2,
            "exp" => Func::Exp,
            "abs" => Func::Abs,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Cot => "cot",
            Func::Asin => "asin",
            Func::Acos => "acos",
            Func::Atan => "atan",
            Func::Log => "log",
            Func::Ln => "ln",
            Func::Log2 => "log2",
            Func::Exp => "exp",
            Func::Abs => "abs",
        }
    }

    pub fn is_trig(self) -> bool {
        matches!(
            self,
            Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Asin | Func::Acos | Func::Atan
        )
    }

    pub fn is_log(self) -> bool {
        matches!(self, Func::Log | Func::Ln | Func::Log2)
    }

    /// Real-valued evaluation.  Returns `None` outside the real domain.
    pub fn eval(self, x: f64) -> Option<f64> {
        let value = match self {
            Func::Sin => x.sin(),
            Func::Cos => x.cos(),
            Func::Tan => x.tan(),
            Func::Cot => {
                let t = x.tan();
                if t.abs() < 1e-14 {
                    return None;
                }
                1.0 / t
            }
            Func::Asin => {
                if !(-1.0..=1.0).contains(&x) {
                    return None;
                }
                x.asin()
            }
            Func::Acos => {
                if !(-1.0..=1.0).contains(&x) {
                    return None;
                }
                x.acos()
            }
            Func::Atan => x.atan(),
            Func::Log => {
                if x <= 0.0 {
                    return None;
                }
                x.log10()
            }
            Func::Ln => {
                if x <= 0.0 {
                    return None;
                }
                x.ln()
            }
            Func::Log2 => {
                if x <= 0.0 {
                    return None;
                }
                x.log2()
            }
            Func::Exp => x.exp(),
            Func::Abs => x.abs(),
        };
        value.is_finite().then_some(value)
    }
}

/// Built-in irrational constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Const {
    Pi,
    E,
}

impl Const {
    pub fn value(self) -> f64 {
        match self {
            Const::Pi => std::f64::consts::PI,
            Const::E => std::f64::consts::E,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Const::Pi => "pi",
            Const::E => "e",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(Rat),
    Const(Const),
    Var(String),
    Neg(Box<Expr>),
    Add(Vec<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Vec<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Pow(Box<Expr>, Box<Expr>),
    Sqrt(Box<Expr>),
    Func(Func, Box<Expr>),
}

impl Expr {
    pub fn num(n: i64) -> Self {
        Expr::Num(rational::int(n))
    }

    pub fn num_rat(n: Rat) -> Self {
        Expr::Num(n)
    }

    pub fn var(name: impl Into<String>) -> Self {
        Expr::Var(name.into())
    }

    pub fn add(terms: Vec<Expr>) -> Self {
        match terms.len() {
            0 => Expr::num(0),
            1 => terms.into_iter().next().unwrap(),
            _ => Expr::Add(terms),
        }
    }

    pub fn mul(factors: Vec<Expr>) -> Self {
        match factors.len() {
            0 => Expr::num(1),
            1 => factors.into_iter().next().unwrap(),
            _ => Expr::Mul(factors),
        }
    }

    pub fn pow(base: Expr, exponent: Expr) -> Self {
        Expr::Pow(Box::new(base), Box::new(exponent))
    }

    pub fn neg(self) -> Self {
        Expr::Neg(Box::new(self))
    }

    pub fn sub(a: Expr, b: Expr) -> Self {
        Expr::Sub(Box::new(a), Box::new(b))
    }

    pub fn div(a: Expr, b: Expr) -> Self {
        Expr::Div(Box::new(a), Box::new(b))
    }

    pub fn sqrt(self) -> Self {
        Expr::Sqrt(Box::new(self))
    }

    pub fn contains_sqrt(&self) -> bool {
        match self {
            Expr::Sqrt(_) => true,
            Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => false,
            Expr::Neg(inner) | Expr::Func(_, inner) => inner.contains_sqrt(),
            Expr::Add(items) | Expr::Mul(items) => items.iter().any(Expr::contains_sqrt),
            Expr::Sub(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
                a.contains_sqrt() || b.contains_sqrt()
            }
        }
    }

    pub fn contains_var(&self) -> bool {
        match self {
            Expr::Num(_) | Expr::Const(_) => false,
            Expr::Var(_) => true,
            Expr::Sqrt(inner) | Expr::Neg(inner) | Expr::Func(_, inner) => inner.contains_var(),
            Expr::Add(items) | Expr::Mul(items) => items.iter().any(Expr::contains_var),
            Expr::Sub(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
                a.contains_var() || b.contains_var()
            }
        }
    }

    /// True when the expression uses a logarithm, exponential, trigonometric
    /// function or an irrational constant.
    pub fn contains_transcendental(&self) -> bool {
        match self {
            Expr::Num(_) | Expr::Var(_) => false,
            Expr::Const(_) | Expr::Func(_, _) => true,
            Expr::Sqrt(inner) | Expr::Neg(inner) => inner.contains_transcendental(),
            Expr::Add(items) | Expr::Mul(items) => items.iter().any(Expr::contains_transcendental),
            Expr::Sub(a, b) | Expr::Div(a, b) => {
                a.contains_transcendental() || b.contains_transcendental()
            }
            Expr::Pow(a, b) => {
                a.contains_transcendental() || b.contains_transcendental() || b.contains_var()
            }
        }
    }

    /// True when the expression contains one of the given function kinds.
    pub fn contains_func(&self, kinds: &[Func]) -> bool {
        match self {
            Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => false,
            Expr::Func(kind, inner) => kinds.contains(kind) || inner.contains_func(kinds),
            Expr::Sqrt(inner) | Expr::Neg(inner) => inner.contains_func(kinds),
            Expr::Add(items) | Expr::Mul(items) => {
                items.iter().any(|item| item.contains_func(kinds))
            }
            Expr::Sub(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
                a.contains_func(kinds) || b.contains_func(kinds)
            }
        }
    }

    pub fn collect_variables(&self, out: &mut BTreeSet<String>) {
        match self {
            Expr::Num(_) | Expr::Const(_) => {}
            Expr::Var(name) => {
                out.insert(name.clone());
            }
            Expr::Sqrt(inner) | Expr::Neg(inner) | Expr::Func(_, inner) => {
                inner.collect_variables(out)
            }
            Expr::Add(items) | Expr::Mul(items) => {
                for item in items {
                    item.collect_variables(out);
                }
            }
            Expr::Sub(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
                a.collect_variables(out);
                b.collect_variables(out);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ParseError {
    pub message: String,
    pub hint: Option<String>,
}

impl ParseError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            hint: None,
        }
    }

    fn with_hint(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            hint: Some(hint.into()),
        }
    }
}

#[derive(Clone, Debug)]
enum Tok {
    Num(Rat),
    Const(Const),
    Var(String),
    Sqrt,
    Function(Func),
    UnsupportedFunction(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Eq,
    Eof,
}

impl Tok {
    fn describe(&self) -> String {
        match self {
            Tok::Num(n) => tr!(
                fa: format!("عدد {}", rational::plain(n)),
                en: format!("number {}", rational::plain(n))
            ),
            Tok::Var(v) => tr!(fa: format!("متغیر {v}"), en: format!("variable {v}")),
            Tok::Const(Const::Pi) => "π".to_string(),
            Tok::Const(Const::E) => "e".to_string(),
            Tok::Sqrt => tr!(fa: "ریشهٔ دوم", en: "square root").to_string(),
            Tok::Function(func) => tr!(
                fa: format!("تابع {}", func.name()),
                en: format!("function {}", func.name())
            ),
            Tok::UnsupportedFunction(name) => tr!(
                fa: format!("تابع {name}"),
                en: format!("function {name}")
            ),
            Tok::Plus => "'+'".to_string(),
            Tok::Minus => "'-'".to_string(),
            Tok::Star => "'*'".to_string(),
            Tok::Slash => "'/'".to_string(),
            Tok::Caret => "'^'".to_string(),
            Tok::LParen => "'('".to_string(),
            Tok::RParen => "')'".to_string(),
            Tok::Eq => "'='".to_string(),
            Tok::Eof => tr!(fa: "پایان عبارت", en: "the end of the expression").to_string(),
        }
    }
}

/// Convert friendly unicode input into the ASCII form the lexer understands.
pub fn normalize_input(raw: &str) -> String {
    if raw.is_ascii() && !raw.contains("**") {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut in_superscript = false;
    for ch in raw.chars() {
        let superscript = match ch {
            '⁰' => Some('0'),
            '¹' => Some('1'),
            '²' => Some('2'),
            '³' => Some('3'),
            '⁴' => Some('4'),
            '⁵' => Some('5'),
            '⁶' => Some('6'),
            '⁷' => Some('7'),
            '⁸' => Some('8'),
            '⁹' => Some('9'),
            _ => None,
        };
        if let Some(digit) = superscript {
            if !in_superscript {
                out.push('^');
                in_superscript = true;
            }
            out.push(digit);
            continue;
        }
        in_superscript = false;
        match ch {
            '√' => out.push_str("sqrt"),
            '×' | '·' => out.push('*'),
            '÷' => out.push('/'),
            '−' | '–' | '—' => out.push('-'),
            '＝' => out.push('='),
            '（' | '[' => out.push('('),
            '）' | ']' => out.push(')'),
            '；' => out.push(';'),
            _ => out.push(ch),
        }
    }
    out.replace("**", "^")
}

/// Split input into statements at top-level semicolons or newlines.
pub fn split_statements(input: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    for ch in input.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth -= 1;
                current.push(ch);
            }
            ';' | '\n' if depth <= 0 => {
                if !current.trim().is_empty() {
                    statements.push(current.trim().to_string());
                }
                current.clear();
                depth = 0;
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        statements.push(current.trim().to_string());
    }
    statements
}

/// Split `lhs = rhs` at top level.  `Ok(None)` means there was no equals sign.
pub fn split_equation(statement: &str) -> Result<Option<(String, String)>, ParseError> {
    let mut depth = 0i32;
    let mut found: Option<usize> = None;
    for (idx, ch) in statement.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            '=' if depth == 0 => {
                if found.is_some() {
                    return Err(ParseError::with_hint(
                        tr!(
                            fa: "در یک معادله بیش از یک «=» وجود دارد.",
                            en: "There is more than one '=' in a single equation."
                        ),
                        tr!(
                            fa: "در هر معادله دقیقاً یک «=» به کار ببرید. برای دستگاه، معادله‌ها را با «؛» یا خط جدید جدا کنید؛ مثلاً x + y = 5; x - y = 1.",
                            en: "Use exactly one '=' per equation. To solve a system, separate equations with ';' or a new line, e.g. x + y = 5; x - y = 1."
                        ),
                    ));
                }
                found = Some(idx);
            }
            _ => {}
        }
    }
    match found {
        Some(idx) => {
            let left = statement[..idx].trim().to_string();
            let right = statement[idx + 1..].trim().to_string();
            if left.is_empty() {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: "طرف چپ معادله خالی است.",
                        en: "The left side of the equation is missing."
                    ),
                    tr!(
                        fa: "پیش از «=» یک عبارت بنویسید؛ مثلاً 2x + 3 = 11.",
                        en: "Write an expression before '=', e.g. 2x + 3 = 11."
                    ),
                ));
            }
            if right.is_empty() {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: "طرف راست معادله خالی است.",
                        en: "The right side of the equation is missing."
                    ),
                    tr!(
                        fa: "پس از «=» یک عبارت بنویسید؛ مثلاً 2x + 3 = 11.",
                        en: "Write an expression after '=', e.g. 2x + 3 = 11."
                    ),
                ));
            }
            Ok(Some((left, right)))
        }
        None => Ok(None),
    }
}

pub fn parse_expression(input: &str) -> Result<Expr, ParseError> {
    let normalized = normalize_input(input);
    if normalized.trim().is_empty() {
        return Err(ParseError::with_hint(
            tr!(fa: "عبارت خالی است.", en: "The expression is empty."),
            tr!(
                fa: "معادله‌ای مانند x^2 - 5x + 6 = 0 بنویسید.",
                en: "Type an equation such as x^2 - 5x + 6 = 0."
            ),
        ));
    }
    let tokens = lex(&normalized)?;
    let mut parser = Parser { tokens, pos: 0 };
    let expr = parser.parse_add()?;
    match parser.peek() {
        Tok::Eof => Ok(expr),
        Tok::RParen => Err(ParseError::with_hint(
            tr!(
                fa: "یک پرانتز بستهٔ اضافی «)» وجود دارد.",
                en: "There is an extra closing parenthesis ')'."
            ),
            tr!(
                fa: "پرانتز اضافی را بردارید یا پیش‌تر یک «(» متناظر اضافه کنید.",
                en: "Remove the extra ')', or add a matching '(' earlier in the expression."
            ),
        )),
        Tok::Eq => Err(ParseError::with_hint(
            tr!(
                fa: "علامت «=» داخل یک عبارت آمده است.",
                en: "An '=' sign appeared inside an expression."
            ),
            tr!(
                fa: "در هر معادله یک «=» میان دو طرف به کار ببرید.",
                en: "Use exactly one '=' per equation, between the left and right sides."
            ),
        )),
        other => Err(ParseError::new(tr!(
            fa: format!("در اینجا انتظار {} را نداشتم.", other.describe()),
            en: format!("I did not expect {} here.", other.describe())
        ))),
    }
}

fn lex(input: &str) -> Result<Vec<Tok>, ParseError> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let start = i;
            let mut seen_dot = false;
            while i < chars.len() {
                match chars[i] {
                    c if c.is_ascii_digit() => i += 1,
                    '.' if !seen_dot => {
                        seen_dot = true;
                        i += 1;
                    }
                    '.' => {
                        return Err(ParseError::with_hint(
                            tr!(
                                fa: "یک عدد بیش از یک ممیز دارد.",
                                en: "A number contains more than one decimal point."
                            ),
                            tr!(
                                fa: "اعشار را مانند 0.5 یا 2.75 بنویسید، نه 1.2.3.",
                                en: "Write decimals like 0.5 or 2.75, not 1.2.3."
                            ),
                        ));
                    }
                    _ => break,
                }
            }
            let text: String = chars[start..i].iter().collect();
            if text == "." {
                return Err(ParseError::with_hint(
                    tr!(fa: "یک ممیز تنها پیدا شد.", en: "I found a lone decimal point."),
                    tr!(fa: "عددی مانند 0.5 بنویسید.", en: "Write a number such as 0.5."),
                ));
            }
            let value = rational::from_decimal_text(&text).ok_or_else(|| {
                ParseError::new(tr!(
                    fa: format!("عدد {text} خوانده نشد."),
                    en: format!("I could not read the number {text}.")
                ))
            })?;
            tokens.push(Tok::Num(value));
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let mut word: String = chars[start..i]
                .iter()
                .map(|c| c.to_ascii_lowercase())
                .collect();
            // Function names may end in a digit, e.g. log2(x).
            if word == "log" && i < chars.len() && chars[i] == '2' {
                word.push('2');
                i += 1;
            }
            if word == "sqrt" {
                tokens.push(Tok::Sqrt);
            } else if word == "pi" {
                tokens.push(Tok::Const(Const::Pi));
            } else if word == "e" {
                tokens.push(Tok::Const(Const::E));
            } else if let Some(func) = Func::from_name(&word) {
                tokens.push(Tok::Function(func));
            } else if matches!(
                word.as_str(),
                "sec"
                    | "csc"
                    | "cbrt"
                    | "sinh"
                    | "cosh"
                    | "tanh"
                    | "floor"
                    | "ceil"
                    | "round"
                    | "min"
                    | "max"
                    | "tau"
                    | "sign"
            ) {
                tokens.push(Tok::UnsupportedFunction(word));
            } else {
                // Forgive concatenated single-letter variables: xy = x*y.
                for c in word.chars() {
                    tokens.push(Tok::Var(c.to_string()));
                }
            }
            continue;
        }
        match ch {
            '+' => {
                tokens.push(Tok::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Tok::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Tok::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Tok::Slash);
                i += 1;
            }
            '^' => {
                tokens.push(Tok::Caret);
                i += 1;
            }
            '(' => {
                tokens.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Tok::RParen);
                i += 1;
            }
            '=' => {
                tokens.push(Tok::Eq);
                i += 1;
            }
            ',' => {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: "در معادله‌ها از ویرگول استفاده نمی‌شود.",
                        en: "Commas are not used in equations."
                    ),
                    tr!(
                        fa: "برای دستگاه معادلات، معادله‌ها را با «؛» یا خط جدید جدا کنید.",
                        en: "To solve a system of equations, separate equations with ';' or a new line."
                    ),
                ));
            }
            other => {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: format!(
                            "نویسهٔ «{}» در جایگاه {} شناخته نشد.",
                            other,
                            i + 1
                        ),
                        en: format!(
                            "I do not recognize the character '{}' at position {}.",
                            other,
                            i + 1
                        )
                    ),
                    tr!(
                        fa: "از عدد، متغیر، + - * / ^، پرانتز یا sqrt(...) استفاده کنید. می‌توانید √ و توان‌هایی مانند x² را هم بنویسید.",
                        en: "Use numbers, variables, + - * / ^, parentheses, or sqrt(...). You can also type √ and superscripts such as x²."
                    ),
                ));
            }
        }
    }
    tokens.push(Tok::Eof);
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.pos]
    }

    fn next(&mut self) -> Tok {
        if self.pos >= self.tokens.len() {
            return Tok::Eof;
        }
        let token = std::mem::replace(&mut self.tokens[self.pos], Tok::Eof);
        if !matches!(token, Tok::Eof) {
            self.pos += 1;
        }
        token
    }

    fn parse_add(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_mul()?;
        loop {
            match self.peek() {
                Tok::Plus => {
                    self.next();
                    let right = self.parse_mul()?;
                    left = match left {
                        Expr::Add(mut terms) => {
                            terms.push(right);
                            Expr::Add(terms)
                        }
                        other => Expr::Add(vec![other, right]),
                    };
                }
                Tok::Minus => {
                    self.next();
                    let right = self.parse_mul()?;
                    left = Expr::Sub(Box::new(left), Box::new(right));
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Tok::Star => {
                    self.next();
                    let right = self.parse_unary()?;
                    left = merge_product(left, right, false);
                }
                Tok::Slash => {
                    self.next();
                    let right = self.parse_unary()?;
                    left = Expr::Div(Box::new(left), Box::new(right));
                }
                Tok::Num(_)
                | Tok::Const(_)
                | Tok::Var(_)
                | Tok::Sqrt
                | Tok::LParen
                | Tok::Function(_) => {
                    let right = self.parse_unary()?;
                    left = merge_product(left, right, true);
                }
                Tok::UnsupportedFunction(name) => {
                    let name = name.clone();
                    return Err(ParseError::new(tr!(
                        fa: format!(
                            "تابع «{name}» در این نسخه پشتیبانی نمی‌شود."
                        ),
                        en: format!(
                            "The function '{name}' is not supported in this version."
                        )
                    )));
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        match self.peek() {
            Tok::Plus => {
                self.next();
                self.parse_unary()
            }
            Tok::Minus => {
                self.next();
                Ok(Expr::Neg(Box::new(self.parse_unary()?)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Expr, ParseError> {
        let base = self.parse_primary()?;
        if matches!(self.peek(), Tok::Caret) {
            self.next();
            if matches!(self.peek(), Tok::Eof) {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: "توان «^» نما ندارد.",
                        en: "The power '^' is missing an exponent."
                    ),
                    tr!(
                        fa: "پس از «^» نما را بنویسید؛ مثلاً x^2.",
                        en: "Add an exponent after '^', e.g. x^2."
                    ),
                ));
            }
            let exponent = self.parse_unary()?;
            Ok(Expr::Pow(Box::new(base), Box::new(exponent)))
        } else {
            Ok(base)
        }
    }

    fn parse_function(&mut self, func: Func) -> Result<Expr, ParseError> {
        // Support the textbook notation sin^2(x) as (sin(x))^2.
        let power = if matches!(self.peek(), Tok::Caret) {
            self.next();
            let exponent = self.parse_unary()?;
            Some(exponent)
        } else {
            None
        };
        let argument = if matches!(self.peek(), Tok::LParen) {
            self.next();
            if matches!(self.peek(), Tok::RParen) {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: format!("تابع {} آرگومان ندارد.", func.name()),
                        en: format!("The function {} has no argument.", func.name())
                    ),
                    tr!(
                        fa: format!("چیزی مانند {}(x) بنویسید.", func.name()),
                        en: format!("Write something like {}(x).", func.name())
                    ),
                ));
            }
            let inner = self.parse_add()?;
            if matches!(self.peek(), Tok::RParen) {
                self.next();
                inner
            } else {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: format!("پرانتز بستهٔ تابع {} جا افتاده است.", func.name()),
                        en: format!("The closing parenthesis of {} is missing.", func.name())
                    ),
                    tr!(
                        fa: format!("پس از آرگومان {} یک «)» اضافه کنید.", func.name()),
                        en: format!("Add ')' after the argument of {}.", func.name())
                    ),
                ));
            }
        } else if matches!(self.peek(), Tok::Eof | Tok::RParen) {
            return Err(ParseError::with_hint(
                tr!(
                    fa: format!("تابع {} آرگومان ندارد.", func.name()),
                    en: format!("The function {} is missing its argument.", func.name())
                ),
                tr!(
                    fa: format!("{}(x) بنویسید.", func.name()),
                    en: format!("Write {}(x).", func.name())
                ),
            ));
        } else {
            // Allow a bare factor such as `sin x` or `ln 2`.
            self.parse_unary()?
        };
        let call = Expr::Func(func, Box::new(argument));
        match power {
            Some(exponent) => Ok(Expr::pow(call, exponent)),
            None => Ok(call),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        match self.next() {
            Tok::Num(value) => Ok(Expr::Num(value)),
            Tok::Const(value) => Ok(Expr::Const(value)),
            Tok::Var(name) => Ok(Expr::Var(name)),
            Tok::LParen => {
                if matches!(self.peek(), Tok::RParen) {
                    return Err(ParseError::with_hint(
                        tr!(
                            fa: "پرانتز خالی «()» پیدا شد.",
                            en: "I found empty parentheses '()'."
                        ),
                        tr!(
                            fa: "داخل پرانتز یک عبارت بگذارید؛ مثلاً (x + 1).",
                            en: "Put an expression inside the parentheses, e.g. (x + 1)."
                        ),
                    ));
                }
                let inner = self.parse_add()?;
                if matches!(self.peek(), Tok::RParen) {
                    self.next();
                    Ok(inner)
                } else {
                    Err(ParseError::with_hint(
                        tr!(
                            fa: "پرانتز بستهٔ «)» جا افتاده است.",
                            en: "A closing parenthesis ')' is missing."
                        ),
                        tr!(
                            fa: "برای بستن پرانتز باز، «)» را اضافه کنید.",
                            en: "Add ')' to close the open parenthesis."
                        ),
                    ))
                }
            }
            Tok::Sqrt => {
                let argument = if matches!(self.peek(), Tok::LParen) {
                    self.next();
                    if matches!(self.peek(), Tok::RParen) {
                        return Err(ParseError::with_hint(
                            tr!(
                                fa: "ریشهٔ دوم عبارتی درون خود ندارد.",
                                en: "The square root has no expression inside it."
                            ),
                            tr!(
                                fa: "چیزی مانند sqrt(x + 3) بنویسید.",
                                en: "Write something like sqrt(x + 3)."
                            ),
                        ));
                    }
                    let inner = self.parse_add()?;
                    if matches!(self.peek(), Tok::RParen) {
                        self.next();
                        inner
                    } else {
                        return Err(ParseError::with_hint(
                            tr!(
                                fa: "پرانتز بستهٔ ریشهٔ دوم جا افتاده است.",
                                en: "The square root's closing parenthesis is missing."
                            ),
                            tr!(
                                fa: "پس از عبارت داخل sqrt(...) یک «)» اضافه کنید.",
                                en: "Add ')' after the expression inside sqrt(...)."
                            ),
                        ));
                    }
                } else {
                    if matches!(self.peek(), Tok::Eof | Tok::RParen) {
                        return Err(ParseError::with_hint(
                            tr!(
                                fa: "ریشهٔ دوم آرگومان ندارد.",
                                en: "The square root is missing its argument."
                            ),
                            tr!(
                                fa: "sqrt(x + 3) یا √(x + 3) بنویسید.",
                                en: "Write sqrt(x + 3) or √(x + 3)."
                            ),
                        ));
                    }
                    self.parse_unary()?
                };
                Ok(Expr::Sqrt(Box::new(argument)))
            }
            Tok::Function(func) => self.parse_function(func),
            Tok::UnsupportedFunction(name) => Err(ParseError::with_hint(
                tr!(
                    fa: format!("تابع «{name}» در این نسخه پشتیبانی نمی‌شود."),
                    en: format!("The function '{name}' is not supported in this version.")
                ),
                tr!(
                    fa: "تابع‌های پشتیبانی‌شده: sin، cos، tan، cot، asin، acos، atan، log، ln، log2، exp، abs و sqrt.",
                    en: "Supported functions: sin, cos, tan, cot, asin, acos, atan, log, ln, log2, exp, abs and sqrt."
                ),
            )),
            Tok::RParen => Err(ParseError::with_hint(
                tr!(
                    fa: "یک پرانتز بستهٔ اضافی «)» پیدا شد.",
                    en: "I found an extra closing parenthesis ')'."
                ),
                tr!(
                    fa: "پرانتز اضافی را بردارید یا پیش‌تر یک «(» متناظر اضافه کنید.",
                    en: "Remove the extra ')', or add a matching '(' earlier."
                ),
            )),
            Tok::Eq => Err(ParseError::with_hint(
                tr!(
                    fa: "علامت «=» داخل یک عبارت آمده است.",
                    en: "An '=' sign appeared inside an expression."
                ),
                tr!(
                    fa: "در هر معادله یک «=» میان دو طرف به کار ببرید.",
                    en: "Use exactly one '=' per equation, between the left and right sides."
                ),
            )),
            Tok::Caret => Err(ParseError::with_hint(
                tr!(
                    fa: "توان «^» پایه ندارد.",
                    en: "A power '^' is missing its base."
                ),
                tr!(fa: "چیزی مانند x^2 بنویسید.", en: "Write something like x^2."),
            )),
            Tok::Star | Tok::Slash | Tok::Plus | Tok::Minus => Err(ParseError::with_hint(
                tr!(
                    fa: "یک عملگر مقدار کنار خود ندارد.",
                    en: "An operator is missing a value next to it."
                ),
                tr!(
                    fa: "عبارت را برای عدد یا متغیر جاافتاده بررسی کنید؛ مثلاً x^2 - 5x + 6.",
                    en: "Check the expression for a missing number or variable, e.g. x^2 - 5x + 6."
                ),
            )),
            Tok::Eof => Err(ParseError::with_hint(
                tr!(
                    fa: "عبارت زودتر از موعد تمام می‌شود.",
                    en: "The expression ends too early."
                ),
                tr!(
                    fa: "مقدار جاافتاده را اضافه کنید؛ مثلاً «x^2 -» را به «x^2 - 5x + 6» تبدیل کنید.",
                    en: "Add the missing value, e.g. finish 'x^2 -' as 'x^2 - 5x + 6'."
                ),
            )),
        }
    }
}

fn merge_product(left: Expr, right: Expr, implicit: bool) -> Expr {
    let _ = implicit;
    match left {
        Expr::Mul(mut factors) => {
            if let Expr::Mul(more) = right {
                factors.extend(more);
            } else {
                factors.push(right);
            }
            Expr::Mul(factors)
        }
        other => Expr::Mul(vec![other, right]),
    }
}

/// Evaluate an expression that has no variables, exactly.
pub fn eval_constant(expr: &Expr) -> Result<Rat, ParseError> {
    match expr {
        Expr::Num(value) => Ok(value.clone()),
        Expr::Const(c) => Err(ParseError::with_hint(
            tr!(
                fa: format!("ثابت {} عدد گویا نیست.", c.symbol()),
                en: format!("The constant {} is not a rational number.", c.symbol())
            ),
            tr!(
                fa: "عبارت‌های شامل π یا e به‌صورت عددی تقریب زده می‌شوند.",
                en: "Expressions containing π or e are evaluated numerically."
            ),
        )),
        Expr::Var(_) => Err(ParseError::new(tr!(
            fa: "عبارت شامل متغیر است.",
            en: "The expression contains a variable."
        ))),
        Expr::Func(func, _) => Err(ParseError::with_hint(
            tr!(
                fa: format!("تابع {} در این بخش پشتیبانی نمی‌شود.", func.name()),
                en: format!("The function {} is not supported here.", func.name())
            ),
            tr!(
                fa: "از این تابع در یک معادله استفاده کنید؛ مثلاً sin(x) = 1/2 یا log(x) = 2.",
                en: "Use this function inside an equation, e.g. sin(x) = 1/2 or log(x) = 2."
            ),
        )),
        Expr::Neg(inner) => Ok(-eval_constant(inner)?),
        Expr::Add(items) => {
            let mut sum = rational::zero();
            for item in items {
                sum += eval_constant(item)?;
            }
            Ok(sum)
        }
        Expr::Sub(a, b) => Ok(eval_constant(a)? - eval_constant(b)?),
        Expr::Mul(items) => {
            let mut product = rational::one();
            for item in items {
                product *= eval_constant(item)?;
            }
            Ok(product)
        }
        Expr::Div(a, b) => {
            let denominator = eval_constant(b)?;
            if denominator == rational::zero() {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: "تقسیم بر صفر این عبارت را تعریف‌نشده می‌کند.",
                        en: "Division by zero makes this expression undefined."
                    ),
                    tr!(
                        fa: "مخرج را طوری تغییر دهید که صفر نباشد.",
                        en: "Change the denominator so it is not zero."
                    ),
                ));
            }
            Ok(eval_constant(a)? / denominator)
        }
        Expr::Pow(base, exponent) => {
            let base = eval_constant(base)?;
            let exponent = eval_constant(exponent)?;
            if !exponent.is_integer() {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: "در اینجا فقط توان‌های صحیح پشتیبانی می‌شوند.",
                        en: "Only whole-number powers are supported here."
                    ),
                    tr!(
                        fa: "از توان‌های صحیح مانند x^2 استفاده کنید یا ریشهٔ دوم را با sqrt(...) بنویسید.",
                        en: "Use integer powers such as x^2, or write a square root with sqrt(...)."
                    ),
                ));
            }
            let exponent = exponent
                .to_integer()
                .to_string()
                .parse::<i64>()
                .map_err(|_| {
                    ParseError::new(tr!(
                        fa: "نما بیش از حد بزرگ است.",
                        en: "The exponent is too large."
                    ))
                })?;
            if exponent.abs() > 100 {
                return Err(ParseError::new(tr!(
                    fa: "نما برای محاسبهٔ دقیق بیش از حد بزرگ است.",
                    en: "The exponent is too large to compute exactly."
                )));
            }
            if exponent >= 0 {
                Ok(rational::pow(&base, exponent as u32))
            } else {
                if base == rational::zero() {
                    return Err(ParseError::with_hint(
                        tr!(
                            fa: "صفر را نمی‌توان به توان منفی رساند.",
                            en: "Zero cannot be raised to a negative power."
                        ),
                        tr!(
                            fa: "عبارت را طوری تغییر دهید که پایه صفر نباشد.",
                            en: "Change the expression so the base is not zero."
                        ),
                    ));
                }
                Ok(rational::one() / rational::pow(&base, (-exponent) as u32))
            }
        }
        Expr::Sqrt(inner) => {
            let value = eval_constant(inner)?;
            if value.is_negative() {
                return Err(ParseError::with_hint(
                    tr!(
                        fa: "ریشهٔ دوم یک عدد منفی، عددی حقیقی نیست.",
                        en: "The square root of a negative number is not a real number."
                    ),
                    tr!(
                        fa: "اگر معادله حل می‌کنید، دلتای منفی به‌طور خودکار جواب‌های مختلط می‌دهد.",
                        en: "If you are solving an equation, negative discriminants produce complex solutions automatically."
                    ),
                ));
            }
            let numerator = rational::isqrt(value.numer()).ok_or_else(|| {
                ParseError::with_hint(
                    tr!(
                        fa: "این ریشهٔ دوم گنگ است و مقدار اعشاری دقیق و متناهی ندارد.",
                        en: "This square root is irrational, so it has no exact finite decimal value."
                    ),
                    tr!(
                        fa: "برای حل معادله‌ای که آن را در بر دارد، کل معادله را بنویسید؛ مثلاً x^2 = 2.",
                        en: "To solve an equation involving it, type the whole equation, e.g. x^2 = 2."
                    ),
                )
            })?;
            let denominator = rational::isqrt(value.denom()).ok_or_else(|| {
                ParseError::with_hint(
                    tr!(
                        fa: "این ریشهٔ دوم گنگ است و مقدار اعشاری دقیق و متناهی ندارد.",
                        en: "This square root is irrational, so it has no exact finite decimal value."
                    ),
                    tr!(
                        fa: "برای حل معادله‌ای که آن را در بر دارد، کل معادله را بنویسید؛ مثلاً x^2 = 2.",
                        en: "To solve an equation involving it, type the whole equation, e.g. x^2 = 2."
                    ),
                )
            })?;
            Ok(Rat::new(numerator, denominator))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_unicode() {
        assert_eq!(normalize_input("x² + √9"), "x^2 + sqrt9");
        assert_eq!(normalize_input("2**3"), "2^3");
    }

    #[test]
    fn parses_implicit_multiplication() {
        let expr = parse_expression("2x + 3(x + 1)").unwrap();
        assert!(matches!(expr, Expr::Add(_)));
    }

    #[test]
    fn splits_systems() {
        let statements = split_statements("x + y = 5; x - y = 1\n3x = 9");
        assert_eq!(statements.len(), 3);
    }
}
