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

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const MATH_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/STIXTwoMath-Regular.otf");
const MONO_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const MONO_BOLD_DATA: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");
const PERSIAN_FONT_DATA: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Regular.ttf");
const PERSIAN_BOLD_DATA: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Bold.ttf");

/// Cache key: the text, its size in hundredths of a pixel, the family and weight.
type WidthKey = (String, u32, String, bool);

static FONTS: OnceLock<Mutex<FontSystem>> = OnceLock::new();
static CACHE: OnceLock<Mutex<HashMap<WidthKey, f32>>> = OnceLock::new();

fn font_system() -> &'static Mutex<FontSystem> {
    FONTS.get_or_init(|| {
        let mut system = FontSystem::new();
        for data in [
            MATH_FONT_DATA,
            MONO_FONT_DATA,
            MONO_BOLD_DATA,
            PERSIAN_FONT_DATA,
            PERSIAN_BOLD_DATA,
        ] {
            system.db_mut().load_font_data(data.to_vec());
        }
        Mutex::new(system)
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

fn width_styled(value: &str, size: f32, family: &str, bold: bool) -> f32 {
    let key = (
        value.to_owned(),
        (size * 100.0).round() as u32,
        family.to_owned(),
        bold,
    );
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    if let Some(found) = cache.lock().unwrap().get(&key) {
        return *found;
    }

    let mut system = font_system().lock().unwrap();
    // iced's `LineHeight::Relative(1.3)`; only the line width is used here.
    let mut buffer = Buffer::new(&mut system, Metrics::new(size, size * 1.3));
    buffer.set_size(&mut system, Some(1_000_000.0), None);
    let mut attrs = Attrs::new().family(Family::Name(family));
    if bold {
        attrs = attrs.weight(Weight::BOLD);
    }
    buffer.set_text(&mut system, value, attrs, Shaping::Advanced);

    let measured = buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0_f32, f32::max);

    drop(system);
    cache.lock().unwrap().insert(key, measured);
    measured
}
