//! Typographic rendering of the solver's plain-text math.
//!
//! The solver speaks ASCII-ish plain text (`x^2 - 5x + 6 = 0`, `(5 ± √1)/2`).
//! For the equation and answer panels we want real mathematical typography:
//!
//! * variables set in mathematical italic (`x` → `𝑥`),
//! * powers and indices raised/lowered (`x^2` → `𝑥²`, `a_n` → `𝑎ₙ`),
//! * proper operators (`-` → `−`, `*` → `·`, `/` → `⁄`, `<=` → `≤`),
//! * function names and constants (`sqrt` → `√`, `pi` → `π`, `inf` → `∞`).
//!
//! Everything produced here is plain Unicode, so it renders with the bundled
//! STIX Two Math face and stays copy-pasteable.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Formatting is requested for every visible equation, answer and step on
/// every redraw, so repeated strings are cached.
const CACHE_LIMIT: usize = 2048;
static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

/// Convert a plain math string into typographic math text.
///
/// Words longer than one letter are left upright, so prose that sneaks into a
/// math string (`x = 2 is a root`) is not mangled into italics.
pub fn pretty(input: &str) -> String {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let guard = cache.lock().unwrap();
    if let Some(found) = guard.get(input) {
        return found.clone();
    }
    drop(guard);
    let rendered = format_pretty(input);
    let mut guard = cache.lock().unwrap();
    if guard.len() >= CACHE_LIMIT {
        guard.clear();
    }
    guard.insert(input.to_owned(), rendered.clone());
    rendered
}

fn format_pretty(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() + 8);
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        match c {
            '^' => {
                i = push_script(&chars, i + 1, &mut out, Script::Superscript);
            }
            '_' => {
                i = push_script(&chars, i + 1, &mut out, Script::Subscript);
            }
            '<' if chars.get(i + 1) == Some(&'=') => {
                out.push('\u{2264}');
                i += 2;
            }
            '>' if chars.get(i + 1) == Some(&'=') => {
                out.push('\u{2265}');
                i += 2;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                out.push('\u{2260}');
                i += 2;
            }
            '<' if chars.get(i + 1) == Some(&'>') => {
                out.push('\u{2260}');
                i += 2;
            }
            '=' if chars.get(i + 1) == Some(&'>') => {
                out.push('\u{21d2}');
                i += 2;
            }
            '-' if chars.get(i + 1) == Some(&'>') => {
                out.push('\u{2192}');
                i += 2;
            }
            '*' => {
                out.push('\u{00b7}');
                i += 1;
            }
            '/' => {
                out.push('\u{2044}');
                i += 1;
            }
            '-' => {
                out.push('\u{2212}');
                i += 1;
            }
            c if c.is_ascii_alphabetic() => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let previous = start.checked_sub(1).map(|index| chars[index]);
                let next = chars.get(i).copied();
                push_word(&chars[start..i], previous, next, &mut out);
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }

    out
}

#[derive(Clone, Copy)]
enum Script {
    Superscript,
    Subscript,
}

/// Consume the operand of `^` or `_` and append it raised or lowered.
///
/// Returns the index of the next character to read.  When the operand cannot
/// be represented with Unicode script glyphs the original `^`/`_` notation is
/// kept, so no information is ever lost.
fn push_script(chars: &[char], start: usize, out: &mut String, script: Script) -> usize {
    if start >= chars.len() {
        out.push(match script {
            Script::Superscript => '^',
            Script::Subscript => '_',
        });
        return start;
    }

    // `^(2n)` → raise the group, dropping the parentheses when possible.
    if chars[start] == '('
        && let Some(close) = matching_paren(chars, start)
    {
        let inner = &chars[start + 1..close];
        if let Some(rendered) = render_script(inner, script) {
            out.push_str(&rendered);
            return close + 1;
        }
    }

    let mut end = start;
    while end < chars.len() && is_scriptable(chars[end]) {
        end += 1;
    }
    if end == start {
        out.push(match script {
            Script::Superscript => '^',
            Script::Subscript => '_',
        });
        return start;
    }

    match render_script(&chars[start..end], script) {
        Some(rendered) => {
            out.push_str(&rendered);
            end
        }
        None => {
            out.push(match script {
                Script::Superscript => '^',
                Script::Subscript => '_',
            });
            out.extend(&chars[start..end]);
            end
        }
    }
}

fn matching_paren(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, c) in chars[open..].iter().enumerate() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn is_scriptable(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '=' | '\u{2212}')
}

fn render_script(chars: &[char], script: Script) -> Option<String> {
    if chars.is_empty() {
        return None;
    }
    let mut out = String::new();
    for &c in chars {
        let mapped = match script {
            Script::Superscript => superscript(c),
            Script::Subscript => subscript(c),
        };
        out.push(mapped?);
    }
    Some(out)
}

/// Superscript glyphs available in STIX Two Math.
///
/// The face ships the digits and the spacing-modifier letters (`ʰ ⁱ ʲ ˡ ⁿ ʳ ˢ
/// ʷ ˣ ʸ`) but not the phonetic-extension letters, so anything else falls back
/// to caret notation instead of borrowing a glyph from another font.
fn superscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '\u{2070}',
        '1' => '\u{00b9}',
        '2' => '\u{00b2}',
        '3' => '\u{00b3}',
        '4' => '\u{2074}',
        '5' => '\u{2075}',
        '6' => '\u{2076}',
        '7' => '\u{2077}',
        '8' => '\u{2078}',
        '9' => '\u{2079}',
        '+' => '\u{207a}',
        '-' | '\u{2212}' => '\u{207b}',
        '=' => '\u{207c}',
        '(' => '\u{207d}',
        ')' => '\u{207e}',
        'h' => '\u{02b0}',
        'i' => '\u{2071}',
        'j' => '\u{02b2}',
        'l' => '\u{02e1}',
        'n' => '\u{207f}',
        'r' => '\u{02b3}',
        's' => '\u{02e2}',
        'w' => '\u{02b7}',
        'x' => '\u{02e3}',
        'y' => '\u{02b8}',
        _ => return None,
    })
}

/// Subscript glyphs available in STIX Two Math (digits and operators only).
fn subscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '\u{2080}',
        '1' => '\u{2081}',
        '2' => '\u{2082}',
        '3' => '\u{2083}',
        '4' => '\u{2084}',
        '5' => '\u{2085}',
        '6' => '\u{2086}',
        '7' => '\u{2087}',
        '8' => '\u{2088}',
        '9' => '\u{2089}',
        '+' => '\u{208a}',
        '-' | '\u{2212}' => '\u{208b}',
        '=' => '\u{208c}',
        '(' => '\u{208d}',
        ')' => '\u{208e}',
        _ => return None,
    })
}

/// Append a run of ASCII letters: function names and constants get their
/// symbol, single letters become math italic, everything else stays upright.
///
/// A lone `a` standing between two spaces is treated as the English article,
/// not as a variable, so step prose survives untouched.
fn push_word(word: &[char], previous: Option<char>, next: Option<char>, out: &mut String) {
    let text: String = word.iter().collect();
    let article = matches!(text.as_str(), "a" | "A")
        && previous.is_none_or(char::is_whitespace)
        && next.is_none_or(char::is_whitespace);
    match text.as_str() {
        "sqrt" => out.push('\u{221a}'),
        "pi" => out.push('\u{03c0}'),
        "inf" | "infinity" => out.push('\u{221e}'),
        "Delta" | "delta" => out.push('\u{0394}'),
        "theta" => out.push('\u{03b8}'),
        _ => {
            if word.len() == 1 && !article {
                out.push(math_italic(word[0]));
            } else {
                out.push_str(&text);
            }
        }
    }
}

fn math_italic(c: char) -> char {
    match c {
        'a'..='z' => {
            if c == 'h' {
                '\u{210e}'
            } else {
                char::from_u32(0x1d44e + (c as u32 - 'a' as u32)).unwrap_or(c)
            }
        }
        'A'..='Z' => char::from_u32(0x1d434 + (c as u32 - 'A' as u32)).unwrap_or(c),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn italicises_single_variables() {
        assert_eq!(pretty("2x + 3 = 11"), "2𝑥 + 3 = 11");
        assert_eq!(pretty("x^2 - 5x + 6 = 0"), "𝑥² − 5𝑥 + 6 = 0");
    }

    #[test]
    fn converts_functions_and_operators() {
        assert_eq!(pretty("sqrt(x + 3) = x - 3"), "√(𝑥 + 3) = 𝑥 − 3");
        assert_eq!(pretty("2*3/4"), "2·3⁄4");
        assert_eq!(pretty("pi*r^2"), "π·𝑟²");
    }

    #[test]
    fn leaves_prose_alone() {
        assert_eq!(pretty("x = 2 is a root"), "𝑥 = 2 is a root");
    }

    #[test]
    fn keeps_unmappable_powers_readable() {
        // `q` has no Unicode superscript, so the caret notation is preserved.
        assert_eq!(pretty("x^q"), "𝑥^q");
        // Same for letters the bundled face does not ship.
        assert_eq!(pretty("x^a"), "𝑥^a");
        assert_eq!(pretty("x^n"), "𝑥ⁿ");
    }
}
