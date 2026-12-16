//! Exact equation solver.
//!
//! The public entry point is [`solve`].  It parses forgiving input, solves the
//! equation or system exactly (falling back to high-precision numerics when a
//! factor has no closed form), and returns a display-friendly response for the
//! native desktop interface.
//!
//! Every user-facing sentence is bilingual; pass a [`Lang`] to [`solve`] and the
//! whole response — headline, steps, warnings and hints — comes back in that
//! language.

pub mod engine;
pub mod inverse;
pub mod math;
pub mod numeric;
pub mod parser;
pub mod poly;
pub mod rational;
pub mod surd;
pub mod transcendental;

use crate::i18n::{self, Lang};
use math::MathNode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Solved,
    NoSolution,
    Infinite,
    Unsupported,
    Error,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Solved => "solved",
            Status::NoSolution => "no_solution",
            Status::Infinite => "infinite",
            Status::Unsupported => "unsupported",
            Status::Error => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Step {
    pub title: String,
    pub detail: Option<String>,
    pub math: Option<MathNode>,
    pub latex: Option<String>,
}

impl Step {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            math: None,
            latex: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn math(mut self, math: MathNode, latex: impl Into<String>) -> Self {
        self.math = Some(math);
        self.latex = Some(latex.into());
        self
    }
}

#[derive(Clone, Debug)]
pub struct Assignment {
    pub variable: String,
    pub exact: MathNode,
    pub plain: String,
    pub latex: String,
    pub approx: Vec<String>,
    pub complex: bool,
    /// True when the value could only be found numerically.
    pub approximate: bool,
    /// The real numeric value, when the assignment is a single real number.
    /// Used by the graph to centre the viewport on the actual solutions.
    pub numeric: Option<f64>,
    pub multiplicity: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct SolutionSet {
    pub assignments: Vec<Assignment>,
}

#[derive(Clone, Debug)]
pub struct SolveResponse {
    pub ok: bool,
    pub input: String,
    pub category: String,
    pub status: Status,
    pub headline: String,
    pub message: Option<String>,
    pub hint: Option<String>,
    pub complex: bool,
    /// True when at least one solution is a numeric approximation.
    pub approximate: bool,
    pub solutions: Vec<SolutionSet>,
    pub steps: Vec<Step>,
    pub warnings: Vec<String>,
    pub normalized: Option<String>,
}

impl SolveResponse {
    pub fn headline(&self) -> &str {
        &self.headline
    }

    pub fn assignments(&self) -> impl Iterator<Item = &Assignment> {
        self.solutions.iter().flat_map(|set| set.assignments.iter())
    }
}

/// Solve an equation, a system of linear equations, or evaluate a constant
/// expression, answering in `lang`.  This function never panics on user input.
pub fn solve(input: &str, lang: Lang) -> SolveResponse {
    i18n::with_lang(lang, || engine::solve(input))
}

/// Invert the function written in `input`, answering in `lang`.
///
/// Unlike [`solve`], the input is always treated as a function to invert, so a
/// bare expression such as `2x + 3` is accepted as well as `f(x) = 2x + 3`,
/// `y = 2x + 3` and `inverse(2x + 3)`.
pub fn invert(input: &str, lang: Lang) -> SolveResponse {
    i18n::with_lang(lang, || inverse::invert(input))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trivial_response_shape() {
        let response = solve("2x + 3 = 11", Lang::En);
        assert_eq!(response.status, Status::Solved);
        assert!(!response.solutions.is_empty());
    }

    #[test]
    fn persian_answers_are_translated() {
        let response = solve("x^2 - 5x + 6 = 0", Lang::Fa);
        assert_eq!(response.status, Status::Solved);
        assert_eq!(response.category, "معادلهٔ درجه دوم");
        assert!(
            response
                .steps
                .iter()
                .any(|step| step.title.contains("دلتا"))
        );
    }
}
