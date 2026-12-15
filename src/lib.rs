//! Jabr — an exact equation solver and inverse-function tool.
//!
//! The crate is split into four layers:
//!
//! * [`solver`] — parsing, exact polynomial/rational/surd algebra, numeric
//!   fallback, the step-by-step engine and the function inverter;
//! * [`plot`] — sampling curves for equations, systems, functions and their
//!   inverses;
//! * [`i18n`], [`mathfmt`] and [`metrics`] — bilingual text, typographic math
//!   and exact glyph measurement for the RTL interface;
//! * [`gui`] — the Iced desktop interface (state, widgets, chart and theme).

// The solver's error values carry complete bilingual explanations (headline,
// message and hint), so they are returned by value instead of being boxed.
#![allow(clippy::result_large_err)]
// Internal algebra helpers intentionally use arithmetic names (`add`, `sub`,
// `div`, ...) without implementing the standard operator traits.
#![allow(clippy::should_implement_trait)]

pub mod gui;
pub mod i18n;
pub mod mathfmt;
pub mod metrics;
pub mod plot;
pub mod solver;
