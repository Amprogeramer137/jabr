//! Exact text widths for the interface.
//!
//! With `Shaping::Advanced`, `cosmic-text` places a right-to-left glyph run
//! relative to the width it was shaped with.  `iced` shapes a paragraph with
//! the maximum width the parent offers but gives the widget its intrinsic
//! width; for Persian that draws the run `available - intrinsic` pixels away
//! from its own node, so labels leave their buttons.
//!
//! Giving a text a definite `Length::Fixed` width makes both widths identical.
//! The widths below are measured with the same shaper, the same font bytes and
//! the same metrics iced uses, so they match iced's own measurement exactly.
//!
//! Only the bundled fonts actually used by measured labels are loaded here;
//! scanning the operating system's fonts (which `FontSystem::new` does) would
//! cost both startup time and memory on every platform.  Measurements are
//! cached under a compact numeric key so repeated frames do not allocate or
//! re-shape unchanged labels.

use cosmic_text::fontdb::{Database, Source};
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const MATH_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/STIXTwoMath-Regular.otf");
const PERSIAN_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Regular.ttf");
const PERSIAN_BOLD_DATA: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Bold.ttf");

/// Keep the cache bounded when a long session measures many distinct strings.
const CACHE_LIMIT: usize = 4096;

struct WidthCache {
    system: FontSystem,
    widths: HashMap<u64, f32>,
}

static STATE: OnceLock<Mutex<WidthCache>> = OnceLock::new();

fn state() -> &'static Mutex<WidthCache> {
    STATE.get_or_init(|| {
        let mut db = Database::new();
        // The bytes are already compiled into the binary; share that slice
        // instead of making another heap copy of every font.
        for data in [MATH_FONT_DATA, PERSIAN_FONT_DATA, PERSIAN_BOLD_DATA] {
            let _ = db.load_font_source(Source::Binary(Arc::new(data)));
        }
        Mutex::new(WidthCache {
            system: FontSystem::new_with_locale_and_db("en-US".to_owned(), db),
            widths: HashMap::with_capacity(128),
        })
    })
}

/// Width of `value` in `family` at `size` pixels, shaped exactly as iced does.
pub fn width(value: &str, size: f32, family: &str) -> f32 {
    width_styled(value, size, family, false)
}

/// Width of a bold run, as used by headings and section labels.
pub fn width_bold(value: &str, size: f32, family: &str) -> f32 {
    width_styled(value, size, family, true)
}

/// FNV-1a over the measurement parameters; zero-allocation cache key.
fn cache_key(value: &str, size: f32, family: &str, bold: bool) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(family.as_bytes());
    mix(&[0]);
    mix(value.as_bytes());
    mix(&[0]);
    mix(&((size * 100.0).round() as u32).to_le_bytes());
    mix(&[u8::from(bold)]);
    hash
}

fn width_styled(value: &str, size: f32, family: &str, bold: bool) -> f32 {
    let key = cache_key(value, size, family, bold);
    let mut guard = state().lock().unwrap();

    if let Some(found) = guard.widths.get(&key) {
        return *found;
    }

    let measured = {
        let system = &mut guard.system;
        // iced's `LineHeight::Relative(1.3)`; only the line width is used here.
        let mut buffer = Buffer::new(system, Metrics::new(size, size * 1.3));
        buffer.set_size(system, Some(1_000_000.0), None);
        let mut attrs = Attrs::new().family(Family::Name(family));
        if bold {
            attrs = attrs.weight(Weight::BOLD);
        }
        buffer.set_text(system, value, attrs, Shaping::Advanced);

        buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0_f32, f32::max)
    };

    if guard.widths.len() >= CACHE_LIMIT {
        guard.widths.clear();
    }
    guard.widths.insert(key, measured);
    measured
}
