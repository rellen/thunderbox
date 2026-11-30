//! The text of a bar, in the four forms of ADR 0115.
//!
//! The bar gauge panel and the part `bar` of the grid panel draw their bars
//! with these functions. The two panels therefore draw the same cells for the
//! same number and the same width. ADR 0121 in `docs/contributor/adr` records
//! the rule.

use thunderbox_core::BarHeight;

/// The characters that fill a cell from the left, in eighths of a cell.
///
/// Unicode holds these characters from U+258F to U+2588. The last character
/// fills a whole cell. A bar of 4.6 cells therefore ends in a part of a cell,
/// and two values that lie close together look different.
pub(crate) const EIGHTHS: [char; 8] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];

/// The character that draws the part of the range that a bar does not reach.
///
/// A reader sees the whole range, and not the bar alone. This character also
/// keeps the two parts apart on a terminal that shows no colour.
pub(crate) const TRACK: char = '░';

/// The two characters that draw a thin bar.
///
/// A thin bar stands in the middle of the height of its row. It ends on one
/// half of a cell. Each thin form therefore holds two characters: one for a
/// whole cell, and one for the left half of a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Thin {
    /// The character of a whole cell. The track also uses this character, in
    /// the muted style.
    pub(crate) fill: char,
    /// The character of the left half of a cell. It ends a bar in the first
    /// half of a cell, and that cell holds no track.
    pub(crate) end: char,
}

/// The form `half`: a bar of exactly half the height of a cell.
///
/// `fill` is U+1CD33, BLOCK OCTANT-3456. It sets the two middle rows of the
/// four rows of a cell, in both columns. `end` is U+1FBE6, MIDDLE LEFT ONE
/// QUARTER BLOCK. It sets the same two rows in the left column alone. The
/// table `OCTANTS` of `ratatui-core` holds both at the index of their bit
/// pattern: 60 and 20. Unicode 16 added octants.
pub(crate) const HALF: Thin = Thin {
    fill: '\u{1CD33}',
    end: '\u{1FBE6}',
};

/// The form `third`: a bar of one third of the height of a cell.
///
/// `fill` is U+1FB0B, BLOCK SEXTANT-34. It sets the middle row of the three
/// rows of a cell, in both columns. `end` is U+1FB03, BLOCK SEXTANT-3. It sets
/// that row in the left column alone. Unicode 13 added sextants.
pub(crate) const THIRD: Thin = Thin {
    fill: '\u{1FB0B}',
    end: '\u{1FB03}',
};

/// The form `line`: a heavy horizontal line, thinner than a third of a cell.
///
/// `fill` is U+2501, a heavy horizontal line. `end` is U+2578, the left half of
/// that line. Both belong to the Unicode block U+2500 to U+257F, and every font
/// that holds that block draws them.
pub(crate) const LINE: Thin = Thin {
    fill: '\u{2501}',
    end: '\u{2578}',
};

/// Returns the characters of a thin form, or `None` for the full bar.
///
/// This table is the only place that holds the characters of the thin forms.
/// One function serves all three of them.
pub(crate) fn thin_of(height: BarHeight) -> Option<Thin> {
    match height {
        BarHeight::Full => None,
        BarHeight::Half => Some(HALF),
        BarHeight::Third => Some(THIRD),
        BarHeight::Line => Some(LINE),
    }
}

/// Returns the place of a value inside a range, as a ratio.
///
/// The ratio is a number from 0.0 to 1.0. It is 0.0 at the smallest bound of
/// the range, and 1.0 at the largest bound. A value below the smallest bound
/// gives 0.0, and a value above the largest bound gives 1.0.
///
/// The function returns 0.0 for a value that is not finite, and for a range
/// that has no width. A bar therefore stays empty where the panel knows no
/// place for the value.
///
/// The width of a range of two very large bounds does not fit in a number. The
/// function halves the value and each bound where that happens. The ratio of
/// the three halves is the ratio of the three numbers.
pub(crate) fn ratio_of(value: f64, min: f64, max: f64) -> f64 {
    let scale = if (max - min).is_finite() { 1.0 } else { 2.0 };
    let span = max / scale - min / scale;
    if !value.is_finite() || !span.is_finite() || span <= 0.0 {
        return 0.0;
    }
    let ratio = (value / scale - min / scale) / span;
    if ratio.is_nan() {
        return 0.0;
    }
    ratio.clamp(0.0, 1.0)
}

/// Returns the text of a bar.
///
/// The `ratio` argument states how much of `width` the bar fills. The function
/// draws a full cell for each whole cell of the bar. It then draws one
/// character from [`EIGHTHS`] for the part of a cell that follows. It returns
/// an empty text for a width of zero, and for a ratio that is not finite.
pub(crate) fn bar_text(ratio: f64, width: usize) -> String {
    if width == 0 || !ratio.is_finite() {
        return String::new();
    }
    let eighths = (ratio.clamp(0.0, 1.0) * (width * 8) as f64).round() as usize;
    let full = (eighths / 8).min(width);
    let rest = eighths % 8;
    let mut out = EIGHTHS[7].to_string().repeat(full);
    if rest > 0 && full < width {
        out.push(EIGHTHS[rest - 1]);
    }
    out
}

/// Returns the text of a thin bar.
///
/// The `ratio` argument states how much of `width` the bar fills. The function
/// draws `thin.fill` for each whole cell of the bar. It then draws `thin.end`
/// when the bar ends on the first half of a cell. The ratio rounds to the
/// nearest half cell. A ratio that rounds to no half cell gives an empty text,
/// as it does in [`bar_text`]. The function returns an empty text for a width
/// of zero, and for a ratio that is not finite.
pub(crate) fn thin_bar_text(ratio: f64, width: usize, thin: Thin) -> String {
    if width == 0 || !ratio.is_finite() {
        return String::new();
    }
    let halves = (ratio.clamp(0.0, 1.0) * (width * 2) as f64).round() as usize;
    // The ratio is at most 1.0, so `halves` is at most twice the width.
    let mut out = thin.fill.to_string().repeat(halves / 2);
    if halves % 2 == 1 {
        out.push(thin.end);
    }
    out
}

/// Returns the filled part of a bar and its track, as two texts.
///
/// The `ratio` argument states how much of `width` the bar fills, and `height`
/// states the form of the bar. The full form draws the characters of
/// [`EIGHTHS`] and its track uses [`TRACK`]. Each thin form draws its own
/// characters, and its track repeats the whole character of that form. The
/// two texts together hold `width` characters, with one exception: a ratio
/// that is not finite gives an empty filled part and a full track.
pub(crate) fn bar_and_track(ratio: f64, width: usize, height: BarHeight) -> (String, String) {
    let (filled, track_char) = match thin_of(height) {
        None => (bar_text(ratio, width), TRACK),
        Some(thin) => (thin_bar_text(ratio, width, thin), thin.fill),
    };
    let track = track_char
        .to_string()
        .repeat(width.saturating_sub(filled.chars().count()));
    (filled, track)
}
