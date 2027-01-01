//! Text for a number, and text for a moment in time.

use thunderbox_core::{BITS_IN_A_BYTE, Scale, TimeWindow, Timestamp};

use crate::ClockZone;

/// A count of milliseconds in one second.
const SECOND_MS: f64 = 1_000.0;

/// A count of milliseconds in one minute.
const MINUTE_MS: f64 = 60_000.0;

/// A count of milliseconds in one hour.
const HOUR_MS: f64 = 3_600_000.0;

/// A count of milliseconds in one day.
const DAY_MS: f64 = 86_400_000.0;

/// The width in cells of the widest text of the unit `duration`, for a value
/// of one sign.
///
/// The text `999:59:59` fills the width, and the text `99999999h` fills it
/// too. A value part of a grid and a label of an axis plan this width before
/// the data arrives. The column `cputime` of each data source states the same
/// width. ADR 0189 in `docs/contributor/adr` records the rule.
pub(crate) const DURATION_WIDTH: u16 = 9;

/// A count of seconds in one hour.
const HOUR_SECONDS: f64 = 3_600.0;

/// The count of hours from which the unit `duration` writes the whole hours
/// and the letter `h`. A smaller count takes the form `H:MM:SS`.
const DURATION_HOURS_FORM: f64 = 1_000.0;

/// The largest count of hours that the unit `duration` writes. A larger count
/// would not fit [`DURATION_WIDTH`], so the unit writes this count in its
/// place.
const DURATION_MAX_HOURS: f64 = 99_999_999.0;

/// The text that a panel shows in place of a number that it cannot show.
///
/// CLAUDE.md section 1.5 keeps this string. The em dash here is a symbol, and
/// it is not punctuation.
pub const MISSING: &str = "—";

/// The rules that write one number.
///
/// A panel resolves these five fields from the panel and from the column, and
/// then it calls [`NumberFormat::text`]. [`crate::PanelOptions::format_for`] holds that
/// rule of resolution. The default value writes a count of bytes on the IEC
/// scale, in the long form.
///
/// A count of bytes is the unit `bytes` or the unit `bytes/s`. Only a count of
/// bytes reads `scale`, `short`, and `bits`. A number with no unit keeps the SI
/// scale.
/// A unit that no rule knows also keeps it, because a count of things has no
/// scale of 1024.
///
/// # Examples
///
/// ```
/// use thunderbox_core::Scale;
/// use thunderbox_widgets::NumberFormat;
/// let format = NumberFormat {
///     unit: Some("bytes/s"),
///     short: true,
///     ..NumberFormat::default()
/// };
/// assert_eq!(format.text(12.3 * 1024.0 * 1024.0), "12.3Mi/s");
/// let si = NumberFormat {
///     scale: Scale::Si,
///     ..format
/// };
/// assert_eq!(si.text(12_300_000.0), "12.3M/s");
/// let bits = NumberFormat {
///     bits: true,
///     short: false,
///     ..si
/// };
/// assert_eq!(bits.text(12_500_000.0), "100Mbit/s");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NumberFormat<'a> {
    /// The name of the unit. The values `percent`, `bytes`, `bytes/s`,
    /// `seconds`, `celsius`, and `duration` have a rule of their own.
    pub unit: Option<&'a str>,
    /// The number of decimal places. The format selects a number of places
    /// itself when this field is `None`.
    pub decimals: Option<u8>,
    /// The scale that writes a count of bytes.
    pub scale: Scale,
    /// States whether a count of bytes leaves out the letter `B`.
    pub short: bool,
    /// States whether a count of bytes shows in bits. The format multiplies
    /// the number by [`BITS_IN_A_BYTE`] before it writes the number. The long
    /// form then writes `bit` in place of `B`, and the short form writes `b`.
    pub bits: bool,
}

impl NumberFormat<'_> {
    /// Returns the text of a number.
    ///
    /// A terminal has few columns. The method therefore keeps the text short. It
    /// returns `1.2Gi` in place of `1288490188`, for a count of bytes in the
    /// short form. It returns [`MISSING`] for a value that is not finite.
    ///
    /// The method selects a number of places itself when `decimals` is `None`.
    /// It also removes a zero at the end of the text in that case.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_widgets::NumberFormat;
    /// let format = NumberFormat {
    ///     unit: Some("bytes"),
    ///     ..NumberFormat::default()
    /// };
    /// assert_eq!(format.text(1_536.0), "1.5KiB");
    /// assert_eq!(format.text(f64::NAN), thunderbox_widgets::MISSING);
    /// ```
    pub fn text(&self, v: f64) -> String {
        let (number, unit) = self.parts(v);
        format!("{number}{unit}")
    }

    /// Returns the number and the unit of a value, as two texts.
    ///
    /// The join of the two texts is exactly the text that
    /// [`NumberFormat::text`] returns. The number holds the sign, the digits,
    /// and the decimal point. The unit holds every other character:
    ///
    /// - the letter of the scale;
    /// - the unit of a count of bytes;
    /// - the suffix of a rate;
    /// - the sign `%` and the symbol `°C`;
    /// - the letter `h` of a long duration.
    ///
    /// A number that has no unit has an empty unit text. The colons of a
    /// duration in the form `H:MM:SS` belong to the number.
    ///
    /// A value that is not finite returns [`MISSING`] and an empty unit text.
    /// The symbol [`MISSING`] states that no number exists, so it is not a unit.
    ///
    /// A panel calls this method when it draws the number and the unit in two
    /// styles. ADR 0129 in `docs/contributor/adr` records that rule.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_widgets::NumberFormat;
    /// let format = NumberFormat {
    ///     unit: Some("celsius"),
    ///     ..NumberFormat::default()
    /// };
    /// assert_eq!(format.parts(53.0), ("53".to_string(), "°C".to_string()));
    /// ```
    pub fn parts(&self, v: f64) -> (String, String) {
        if !v.is_finite() {
            return (MISSING.into(), String::new());
        }
        match self.unit {
            Some("percent") => (places(v, self.decimals, 0), "%".into()),
            Some("bytes") => self.bytes(v, ""),
            Some("bytes/s") => self.bytes(v, "/s"),
            Some("seconds") => (places(v, self.decimals, 2), "s".into()),
            Some("celsius") => (places(v, self.decimals, 0), "°C".into()),
            Some("duration") => duration_parts(v),
            _ => {
                let (number, letter) = with_letter(v, self.decimals, Scale::Si);
                (number, letter.into())
            }
        }
    }

    /// Returns the width in cells of the widest label that an axis of values
    /// holds in this format.
    ///
    /// A chart gives its column of value labels one width. The width depends
    /// on the format alone, so the plot keeps its width when a label
    /// changes. The width is the widest text that the rules of
    /// [`NumberFormat::text`] write for a value of one sign:
    ///
    /// - `percent` takes 4 cells, as `100%` does.
    /// - `celsius` takes 5 cells, as `100°C` does.
    /// - `seconds` takes 6 cells, as `59.99s` does.
    /// - `duration` takes 9 cells, as `999:59:59` and `99999999h` do. It
    ///   ignores `decimals`.
    /// - A number with no unit takes 6 cells, as `999.9K` does.
    /// - A count of bytes takes the number, the letter of the scale, the unit,
    ///   and the suffix. The text `999.9Mi/s` takes 9 cells.
    ///
    /// A format that states `decimals` takes 3 whole digits and the stated
    /// places, with the decimal point. A text can still be wider, for example
    /// `1000%` or a negative number. A chart then keeps the width of its
    /// column, and the label shows the symbol [`MISSING`] in place of its
    /// number. A chart reads this width when it knows no range of its axis
    /// before the data arrives (ADR 0161 in `docs/contributor/adr`).
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_widgets::NumberFormat;
    /// let percent = NumberFormat {
    ///     unit: Some("percent"),
    ///     ..NumberFormat::default()
    /// };
    /// assert_eq!(percent.widest_label(), 4);
    /// let rate = NumberFormat {
    ///     unit: Some("bytes/s"),
    ///     short: true,
    ///     ..NumberFormat::default()
    /// };
    /// assert_eq!(rate.widest_label(), 9);
    /// ```
    pub fn widest_label(&self) -> u16 {
        // The text of an automatic number holds 3 whole digits, the decimal
        // point, and 1 place. A percent and a temperature hold whole numbers.
        let automatic = |places: u16| if places == 0 { 3 } else { 3 + 1 + places };
        let number = |automatic_places: u16| match self.decimals {
            Some(places) => automatic(u16::from(places)),
            None => automatic(automatic_places),
        };
        match self.unit {
            Some("percent") => number(0) + 1,
            Some("celsius") => number(0) + 2,
            // A duration writes no decimal place, so its width depends on the
            // unit alone.
            Some("duration") => DURATION_WIDTH,
            // An automatic number of seconds holds 2 whole digits, the decimal
            // point, and 2 places.
            Some("seconds") => {
                self.decimals
                    .map_or(5, |places| automatic(u16::from(places)))
                    + 1
            }
            Some(kind @ ("bytes" | "bytes/s")) => {
                let letter = match self.scale {
                    Scale::Iec => 2,
                    Scale::Si => 1,
                };
                let unit = match (self.bits, self.short) {
                    (false, false) => 1,
                    (false, true) => 0,
                    (true, false) => 3,
                    (true, true) => 1,
                };
                let suffix = if kind == "bytes/s" { 2 } else { 0 };
                number(1) + letter + unit + suffix
            }
            _ => number(1) + 1,
        }
    }

    /// Returns the factor of the format and the size of each letter that the
    /// format can write.
    ///
    /// The format multiplies a value by the factor before it writes the value.
    ///
    /// A count of bytes that the format shows in bits gives the factor
    /// [`BITS_IN_A_BYTE`]. Each other format gives the factor 1. The sizes
    /// start at the letter of no size, which is 1, and they follow the scale
    /// of [`NumberFormat::parts`]. A unit that writes no letter, such as
    /// `percent`, gives the one size 1. The unit `duration` gives the sizes 1
    /// and 3600, because its long form counts whole hours.
    ///
    /// The plan of a range reads these facts to find the widest text between
    /// two numbers (ADR 0166 in `docs/contributor/adr`). This method and
    /// [`NumberFormat::parts`] state the same rule of the unit.
    pub(crate) fn letters(&self) -> (f64, Vec<f64>) {
        let sizes = |scale: Scale| -> Vec<f64> {
            let mut size = 1.0;
            (0..SI_LETTERS.len())
                .map(|_| {
                    let this = size;
                    size *= scale.step();
                    this
                })
                .collect()
        };
        match self.unit {
            Some("percent" | "seconds" | "celsius") => (1.0, vec![1.0]),
            Some("duration") => (1.0, vec![1.0, HOUR_SECONDS]),
            Some("bytes" | "bytes/s") => {
                let factor = if self.bits { BITS_IN_A_BYTE } else { 1.0 };
                (factor, sizes(self.scale))
            }
            _ => (1.0, sizes(Scale::Si)),
        }
    }

    /// Returns the size of one unit of the number that the text of `v`
    /// writes, and the count of the decimal places of that text.
    ///
    /// The size is in the unit of the data. A count of bytes that the text
    /// writes as `520Ki` gives the size 1024. A count of bytes in bits gives
    /// one eighth of that size, because the text writes the bits. The count
    /// of the places is the count that [`NumberFormat::text`] writes for `v`.
    /// A duration writes whole seconds below 1000 hours and whole hours from
    /// 1000 hours, with no decimal place.
    /// The function `two_digits_up` of `axis.rs` rounds the end of an axis
    /// with this method, by the rule of ADR 0167 in `docs/contributor/adr`.
    pub(crate) fn label_unit(&self, v: f64) -> (f64, i32) {
        let places = |automatic: usize| self.decimals.map_or(automatic as i32, i32::from);
        let lettered = |v: f64, scale: Scale| {
            let (n, i) = scaled_down(v, self.decimals, scale);
            (scale.step().powi(i as i32), places(automatic_places(n, i)))
        };
        match self.unit {
            Some("percent" | "celsius") => (1.0, places(0)),
            Some("seconds") => (1.0, places(2)),
            Some("duration") if v.abs() >= DURATION_HOURS_FORM * HOUR_SECONDS => (HOUR_SECONDS, 0),
            Some("duration") => (1.0, 0),
            Some("bytes" | "bytes/s") => {
                let factor = if self.bits { BITS_IN_A_BYTE } else { 1.0 };
                let (size, places) = lettered(v * factor, self.scale);
                (size / factor, places)
            }
            _ => lettered(v, Scale::Si),
        }
    }

    /// Returns `false` for a format whose text does not depend on the field
    /// `decimals`.
    ///
    /// The unit `duration` writes whole seconds or whole hours, so it is the
    /// one such format. A table panel then builds no shorter form of its
    /// number, because each such form would equal the whole text (ADR 0189 in
    /// `docs/contributor/adr`).
    pub(crate) fn reads_decimals(&self) -> bool {
        self.unit != Some("duration")
    }

    /// Returns the number and the unit of a count of bytes, in bytes or in
    /// bits.
    ///
    /// The `suffix` argument is the text at the end of the unit. A rate of
    /// bytes passes `/s`, and a count of bytes passes the empty text. A count
    /// of bits above the largest finite number returns [`MISSING`].
    fn bytes(&self, v: f64, suffix: &str) -> (String, String) {
        let v = if self.bits { v * BITS_IN_A_BYTE } else { v };
        if !v.is_finite() {
            return (MISSING.into(), String::new());
        }
        let (number, letter) = with_letter(v, self.decimals, self.scale);
        let unit = match (self.bits, self.short) {
            (false, false) => "B",
            (false, true) => "",
            (true, false) => "bit",
            (true, true) => "b",
        };
        (number, format!("{letter}{unit}{suffix}"))
    }
}

/// Returns the number and the unit of a duration, from a count of seconds.
///
/// The function applies these rules (ADR 0189 in `docs/contributor/adr`):
///
/// - It drops the part of a second, so 59.9 gives `0:00:59`.
/// - Below 1000 hours the number has the form `H:MM:SS`, as in `0:03:07` and
///   `12:41:09`. The minutes and the seconds have two digits, and the hours
///   have no zero before the first digit. The unit text is empty.
/// - From 1000 hours the number is the whole hours, and the unit text is the
///   letter `h`, as in `1234h`.
/// - A count above 99 999 999 hours gives `99999999h`.
/// - A negative value takes a minus sign before the text of its size, as in
///   `-0:03:07`. A value that drops to 0 seconds takes no sign.
///
/// The caller passes a finite value.
fn duration_parts(v: f64) -> (String, String) {
    let seconds = v.abs().trunc();
    let sign = if v < 0.0 && seconds > 0.0 { "-" } else { "" };
    let hours = (seconds / HOUR_SECONDS).trunc();
    if hours >= DURATION_HOURS_FORM {
        let hours = hours.min(DURATION_MAX_HOURS) as u64;
        return (format!("{sign}{hours}"), "h".into());
    }
    // The count is below 3 600 000 seconds here, so it fits a u64.
    let seconds = seconds as u64;
    (
        format!(
            "{sign}{}:{:02}:{:02}",
            seconds / 3_600,
            seconds / 60 % 60,
            seconds % 60
        ),
        String::new(),
    )
}

/// Returns the text of a number, in the form that the unit needs.
///
/// A terminal has few columns. The function therefore keeps the text short. It
/// returns `1.2GiB` in place of `1288490188`. It returns [`MISSING`] for a value
/// that is not finite.
///
/// The `decimals` argument states the number of decimal places. The function
/// selects a number of places itself when the argument is `None`. It also
/// removes a zero at the end of the text in that case.
///
/// The function writes a count of bytes on the IEC scale, in the long form.
/// [`NumberFormat`] holds the other scale and the short form.
///
/// # Examples
///
/// ```
/// use thunderbox_widgets::format_value;
/// assert_eq!(format_value(1_536.0, Some("bytes"), None), "1.5KiB");
/// assert_eq!(format_value(42.7, Some("percent"), Some(1)), "42.7%");
/// ```
pub fn format_value(v: f64, unit: Option<&str>, decimals: Option<u8>) -> String {
    NumberFormat {
        unit,
        decimals,
        ..NumberFormat::default()
    }
    .text(v)
}

/// Returns the text of a moment in time, as a time of day.
///
/// The function reads the clock of Coordinated Universal Time (UTC).
/// [`ClockZone::time`] writes the same form on a local clock, and a table
/// panel uses that method.
///
/// # Examples
///
/// ```
/// use thunderbox_widgets::format_time;
/// assert_eq!(format_time(0), "00:00:00");
/// assert_eq!(format_time(3_661_000), "01:01:01");
/// ```
pub fn format_time(t: Timestamp) -> String {
    let seconds = t.div_euclid(1000).rem_euclid(86_400);
    let (h, m, s) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    format!("{h:02}:{m:02}:{s:02}")
}

/// Returns the month and the day of a count of days since 1970-01-01.
///
/// The function reads the calendar of the Gregorian rule, which holds the leap
/// years. A count below 0 names a day before the epoch.
fn month_and_day(days: i64) -> (i64, i64) {
    let z = days + 719_468;
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    (month, day)
}

/// Returns the text of a moment in time, for a label of an axis of time.
///
/// The `span_ms` argument holds the width of the axis in milliseconds. The
/// function writes `HH:MM:SS` when that width is less than one day. It writes
/// `MM-DD HH:MM` when that width is one day or more, because a time of day
/// alone then names two moments. The function reads the clock of Coordinated
/// Universal Time. [`ClockZone::label`] writes the same forms on a local clock.
///
/// # Examples
///
/// ```
/// use thunderbox_widgets::format_clock;
/// assert_eq!(format_clock(3_661_000, 60_000), "01:01:01");
/// assert_eq!(format_clock(3_661_000, 172_800_000), "01-01 01:01");
/// ```
pub fn format_clock(t: Timestamp, span_ms: i64) -> String {
    if span_ms < 86_400_000 {
        return format_time(t);
    }
    let (month, day) = month_and_day(t.div_euclid(86_400_000));
    let seconds = t.div_euclid(1000).rem_euclid(86_400);
    format!(
        "{month:02}-{day:02} {:02}:{:02}",
        seconds / 3600,
        (seconds / 60) % 60
    )
}

/// The units that [`format_from_now`] writes, from the shortest to the
/// longest.
///
/// Each row holds the count of milliseconds in one unit, and the letter that
/// names it. The list stops at the day, as `duration_text` does. The axis of a
/// panel and the status row of a program then name one unit for one width.
const UNITS: [(f64, &str); 5] = [
    (1.0, "ms"),
    (SECOND_MS, "s"),
    (MINUTE_MS, "m"),
    (HOUR_MS, "h"),
    (DAY_MS, "d"),
];

/// The count that a label must not reach. A label of four digits is too wide
/// for a narrow panel, so the function takes a longer unit instead.
const TOO_MANY: f64 = 1_000.0;

/// Returns the text of a distance from the present moment.
///
/// A negative `offset_ms` is a moment in the past, and the text then starts
/// with a minus sign. A positive value is a moment in the future, and the text
/// starts with a plus sign. A value of 0 returns the text `now`.
///
/// The `step_ms` argument is the distance between two labels of an axis. The
/// function takes the largest unit that is not longer than that distance, so
/// that two labels of one axis differ. A chart of one hour that ended one hour
/// ago would otherwise read `-2h` twice.
///
/// The function then corrects that unit against the value:
///
/// - it takes a shorter unit while the value rounds to zero. The text `-0m`
///   would otherwise state both a distance and no distance;
/// - it takes a longer unit while the value needs four digits. The text
///   `-61000ms` would otherwise fill a narrow panel.
///
/// A unit that is longer than the distance between two labels keeps one or two
/// decimal places, so the two labels still differ. Every other text holds a
/// whole number of units.
///
/// # Examples
///
/// ```
/// use thunderbox_widgets::format_from_now;
/// assert_eq!(format_from_now(0, 30_000), "now");
/// assert_eq!(format_from_now(-60_000, 30_000), "-60s");
/// assert_eq!(format_from_now(300_000, 300_000), "+5m");
/// assert_eq!(format_from_now(-1_000, 60_000), "-1s");
/// ```
pub fn format_from_now(offset_ms: i64, step_ms: i64) -> String {
    if offset_ms == 0 {
        return "now".to_string();
    }
    let sign = if offset_ms < 0 { '-' } else { '+' };
    let size = offset_ms.unsigned_abs() as f64;
    // Two labels stand at least one millisecond apart, because a moment holds
    // a whole number of milliseconds.
    let step = step_ms.unsigned_abs().max(1) as f64;
    let mut unit = UNITS
        .iter()
        .rposition(|(length, _)| *length <= step)
        .unwrap_or(0);
    while unit > 0 && (size / UNITS[unit].0).round() == 0.0 {
        unit -= 1;
    }
    while unit + 1 < UNITS.len() && (size / UNITS[unit].0).round() >= TOO_MANY {
        unit += 1;
    }
    let (length, name) = UNITS[unit];
    // A unit that is longer than the distance between two labels needs a
    // decimal place. Two labels of one axis would otherwise round to one text.
    let mut decimals = 0;
    let mut resolution = length;
    while decimals < 2 && resolution > step {
        decimals += 1;
        resolution /= 10.0;
    }
    format!("{sign}{:.*}{name}", decimals, size / length)
}

/// Returns the sentence that describes a window.
///
/// A window is the pair of moments that a time range names, and the moment
/// that named them. The sentence names the width of the window, and it names
/// the distance from the present moment back to the end of the window. A
/// program writes this sentence while the window stands still in the past.
///
/// # Examples
///
/// ```
/// use thunderbox_core::TimeWindow;
/// use thunderbox_widgets::format_window;
/// let window = TimeWindow { from: 0, to: 300_000, now: 3_900_000 };
/// assert_eq!(
///     format_window(window),
///     "The panels show 5 minutes that ended 1 hour ago."
/// );
/// ```
pub fn format_window(window: TimeWindow) -> String {
    let width = duration_text(window.span_ms());
    let behind = window.now.saturating_sub(window.to);
    if behind <= 0 {
        return format!("The panels show the last {width}.");
    }
    format!(
        "The panels show {width} that ended {} ago.",
        duration_text(behind)
    )
}

/// Returns the sentence that describes a window that stands still.
///
/// A person held the window at two fixed moments. The sentence names both
/// moments in Coordinated Universal Time. It also names two keys. The key `f`
/// makes the window follow the clock behind. The key `0` returns to the range
/// of the dashboard. The sentence does not change while the window stands
/// still, because it holds no distance from the present moment.
/// [`ClockZone::held_window`] writes the sentence on a local clock.
///
/// # Examples
///
/// ```
/// use thunderbox_core::TimeWindow;
/// use thunderbox_widgets::format_held_window;
/// let window = TimeWindow { from: 50_400_000, to: 50_520_000, now: 60_000_000 };
/// assert_eq!(
///     format_held_window(window),
///     "The panels hold 14:00:00 to 14:02:00 UTC. Press f to follow the clock behind, or 0 to return."
/// );
/// ```
pub fn format_held_window(window: TimeWindow) -> String {
    ClockZone::Utc.held_window(window)
}

/// Returns the short form of the sentence of [`format_held_window`].
///
/// A program draws this text only when the complete sentence does not fit.
/// `CLAUDE.md` states that rule in the section `The rule for a short label
/// inside a panel`. The text names no clock, and it holds times of
/// Coordinated Universal Time. [`ClockZone::held_window_short`] writes the
/// short form of a local clock, which names its offset.
pub fn format_held_window_short(window: TimeWindow) -> String {
    ClockZone::Utc.held_window_short(window)
}

/// Returns the text of a length of time, in words.
///
/// The function selects the unit from the length itself, and it writes the
/// name of that unit in full. The text `5 minutes` is an example.
fn duration_text(ms: i64) -> String {
    let size = ms.max(0) as f64;
    if size < MINUTE_MS {
        return units((size / SECOND_MS).round() as i64, "second");
    }
    if size < HOUR_MS {
        return units((size / MINUTE_MS).round() as i64, "minute");
    }
    if size < DAY_MS {
        return units((size / HOUR_MS).round() as i64, "hour");
    }
    units((size / DAY_MS).round() as i64, "day")
}

/// Returns a count and the name of a unit.
///
/// The function adds the letter `s` to the name for every count except 1. It
/// raises a count of 0 to 1, because a length of time that a person reads is
/// never nothing.
fn units(count: i64, name: &str) -> String {
    let count = count.max(1);
    if count == 1 {
        format!("1 {name}")
    } else {
        format!("{count} {name}s")
    }
}

/// The letters of the SI scale, from the letter of no size. Each letter
/// stands for 1000 times the letter before it.
const SI_LETTERS: [&str; 6] = ["", "K", "M", "G", "T", "P"];

/// The letters of the IEC scale, from the letter of no size. Each letter
/// stands for 1024 times the letter before it.
const IEC_LETTERS: [&str; 6] = ["", "Ki", "Mi", "Gi", "Ti", "Pi"];

/// Returns the text of a number and the letter of its scale.
///
/// The function takes the next letter when the number reaches 1000, on both
/// scales. The whole part of the text therefore holds three digits at most. A
/// number of 1010 `Ki` thus takes the letter `Mi`, and it reads `1`.
///
/// The function rounds the number before it keeps a letter. The value 999.9
/// rounds to 1000 with no decimal place, so the function takes the next letter
/// and writes `1K`. The letter `P` is the one exception, because no larger
/// letter exists.
fn with_letter(v: f64, decimals: Option<u8>, scale: Scale) -> (String, &'static str) {
    let letters = match scale {
        Scale::Si => SI_LETTERS,
        Scale::Iec => IEC_LETTERS,
    };
    let sign = if v < 0.0 { "-" } else { "" };
    let (n, i) = scaled_down(v, decimals, scale);
    (format!("{sign}{}", scaled(n, i, decimals)), letters[i])
}

/// The position of the last letter of each scale in the lists of
/// `with_letter`. The letter `P` and the letter `Pi` hold that position.
const LAST_LETTER: usize = 5;

/// Returns the number that the text of `v` writes before the letter of the
/// scale, and the position of that letter.
///
/// The position is the index of the letter in the lists of `with_letter`.
///
/// The number holds no sign. The function takes the next letter when the
/// number reaches 1000. It also takes the next letter when the rounded text
/// of the number reaches 1000.
fn scaled_down(v: f64, decimals: Option<u8>, scale: Scale) -> (f64, usize) {
    let step = scale.step();
    let mut n = v.abs();
    let mut i = 0;
    while n >= 1000.0 && i < LAST_LETTER {
        n /= step;
        i += 1;
    }
    // The rounded number can reach 1000. The function then takes the next
    // letter, and the number needs fewer digits.
    if whole_digits(&scaled(n, i, decimals)) > 3 && i < LAST_LETTER {
        n /= step;
        i += 1;
    }
    (n, i)
}

/// Returns the text of a number that the caller divided by its scale.
///
/// The `step` argument is the position of the letter in the list of
/// `with_letter`. The function selects no decimal place by itself for a number
/// with no letter, or for a number of 100 or more.
fn scaled(n: f64, step: usize, decimals: Option<u8>) -> String {
    places(n, decimals, automatic_places(n, step))
}

/// Returns the count of the decimal places that `scaled` selects by itself:
/// 0 for a number with no letter or for a number of 100 or more, and 1 for
/// each other number.
fn automatic_places(n: f64, step: usize) -> usize {
    if step == 0 || n >= 100.0 { 0 } else { 1 }
}

/// Returns the number of digits before the decimal point of a text.
///
/// The text holds no sign, because `with_letter` formats the absolute value.
fn whole_digits(text: &str) -> usize {
    text.find('.').unwrap_or(text.len())
}

/// Returns the text of a number with a number of decimal places.
///
/// The function keeps every place that `decimals` asks for. It uses
/// `automatic` places when `decimals` is `None`, and it then removes a zero at
/// the end of the text.
fn places(v: f64, decimals: Option<u8>, automatic: usize) -> String {
    match decimals {
        Some(d) => format!("{v:.*}", usize::from(d)),
        None => {
            let s = format!("{v:.automatic$}");
            if s.contains('.') {
                s.trim_end_matches('0').trim_end_matches('.').to_string()
            } else {
                s
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_value_returns_a_whole_number_for_a_percent() {
        assert_eq!(format_value(42.7, Some("percent"), None), "43%");
        assert_eq!(format_value(0.0, Some("percent"), None), "0%");
    }

    #[test]
    fn format_value_writes_a_temperature_as_a_number_and_the_degree_sign_and_c() {
        assert_eq!(format_value(49.0, Some("celsius"), None), "49°C");
        assert_eq!(format_value(48.6, Some("celsius"), None), "49°C");
        assert_eq!(format_value(-4.0, Some("celsius"), None), "-4°C");
        assert_eq!(format_value(48.6, Some("celsius"), Some(1)), "48.6°C");
        assert_eq!(format_value(f64::NAN, Some("celsius"), None), MISSING);
    }

    #[test]
    fn format_value_adds_a_letter_for_the_scale_of_a_byte_count() {
        assert_eq!(format_value(999.0, Some("bytes"), None), "999B");
        assert_eq!(format_value(1_536.0, Some("bytes"), None), "1.5KiB");
        assert_eq!(format_value(2_097_152.0, Some("bytes"), None), "2MiB");
        assert_eq!(format_value(3_221_225_472.0, Some("bytes"), None), "3GiB");
    }

    #[test]
    fn format_value_removes_the_decimal_from_a_large_number() {
        assert_eq!(format_value(150_000.0, None, None), "150K");
    }

    #[test]
    fn format_value_keeps_the_sign_of_a_negative_number() {
        assert_eq!(format_value(-1_500.0, None, None), "-1.5K");
        assert_eq!(format_value(-1_536.0, Some("bytes"), None), "-1.5KiB");
    }

    #[test]
    fn format_value_writes_a_count_of_bytes_in_bytes() {
        assert_eq!(format_value(64.0, Some("bytes"), None), "64B");
        assert_eq!(format_value(64.0, Some("bytes/s"), None), "64B/s");
    }

    #[test]
    fn format_value_returns_a_symbol_for_a_value_that_is_not_finite() {
        assert_eq!(format_value(f64::NAN, None, None), MISSING);
        assert_eq!(format_value(f64::INFINITY, Some("bytes"), None), MISSING);
    }

    /// `Dashboard::validate` returns an error for a panel that states such a
    /// unit. A data source can still state any unit in its column
    /// configuration, and no check of a dashboard reads that unit. This test
    /// holds the format that such a unit then takes.
    #[test]
    fn a_unit_of_a_data_source_that_no_rule_knows_takes_the_format_of_no_unit() {
        assert_eq!(format_value(1_500.0, Some("furlongs"), None), "1.5K");
    }

    #[test]
    fn the_unit_duration_writes_the_hours_the_minutes_and_the_seconds() {
        let text = |seconds: f64| format_value(seconds, Some("duration"), None);
        assert_eq!(text(0.0), "0:00:00");
        assert_eq!(text(60.0), "0:01:00");
        assert_eq!(text(187.0), "0:03:07");
        assert_eq!(text(3_600.0), "1:00:00");
        assert_eq!(text(45_669.0), "12:41:09");
        assert_eq!(text(3_599_999.0), "999:59:59");
    }

    #[test]
    fn the_unit_duration_drops_the_part_of_a_second() {
        let text = |seconds: f64| format_value(seconds, Some("duration"), None);
        assert_eq!(text(0.999), "0:00:00");
        assert_eq!(text(1.0), "0:00:01");
        assert_eq!(text(59.999), "0:00:59");
        assert_eq!(text(3_599_999.9), "999:59:59");
    }

    #[test]
    fn the_unit_duration_of_1000_hours_or_more_writes_the_hours_and_the_letter_h() {
        let format = format_of(Some("duration"));
        assert_eq!(format.text(3_600_000.0), "1000h");
        assert_eq!(format.text(4_445_000.0), "1234h");
        assert_eq!(format.parts(4_445_000.0), pair("1234", "h"));
        assert_eq!(format.parts(187.0), pair("0:03:07", ""));
    }

    #[test]
    fn a_very_large_duration_stops_at_the_largest_count_of_hours() {
        let format = format_of(Some("duration"));
        assert_eq!(format.text(99_999_999.0 * 3_600.0), "99999999h");
        assert_eq!(format.text(100_000_000.0 * 3_600.0), "99999999h");
        assert_eq!(format.text(1e300), "99999999h");
    }

    #[test]
    fn a_negative_duration_takes_a_minus_sign_and_a_duration_of_0_takes_none() {
        let format = format_of(Some("duration"));
        assert_eq!(format.text(-187.0), "-0:03:07");
        assert_eq!(format.text(-4_445_000.0), "-1234h");
        assert_eq!(format.parts(-4_445_000.0), pair("-1234", "h"));
        assert_eq!(format.text(-0.5), "0:00:00");
        assert_eq!(format.text(-0.0), "0:00:00");
    }

    #[test]
    fn a_count_of_bits_that_is_not_finite_shows_the_symbol() {
        // The format writes 8 times the count of bytes.
        for value in [f64::MAX, f64::MIN] {
            let format = bits("bytes", Scale::Iec, false);
            assert_eq!(format.parts(value), (MISSING.into(), String::new()));
            assert_eq!(bits("bytes/s", Scale::Si, true).text(value), MISSING);
        }
    }

    #[test]
    fn a_duration_that_is_not_finite_shows_the_symbol() {
        let format = format_of(Some("duration"));
        assert_eq!(format.text(f64::NAN), MISSING);
        assert_eq!(format.text(f64::INFINITY), MISSING);
        assert_eq!(format.text(f64::NEG_INFINITY), MISSING);
    }

    /// A duration writes whole seconds, so the field `decimals` changes no
    /// text and no width.
    #[test]
    fn the_unit_duration_ignores_the_decimal_places() {
        for decimals in [Some(0), Some(1), Some(3)] {
            let format = NumberFormat {
                unit: Some("duration"),
                decimals,
                ..NumberFormat::default()
            };
            assert_eq!(format.text(187.25), "0:03:07", "{decimals:?}");
            assert_eq!(format.widest_label(), 9, "{decimals:?}");
            assert_eq!(format.label_unit(187.25), (1.0, 0), "{decimals:?}");
        }
    }

    #[test]
    fn no_text_of_a_duration_of_one_sign_is_wider_than_9_cells() {
        let format = format_of(Some("duration"));
        for seconds in [
            0.0,
            59.9,
            3_599.0,
            35_999.0,
            359_999.0,
            3_599_999.0,
            3_600_000.0,
            36_000_000.0,
            1e12,
            1e300,
        ] {
            let text = format.text(seconds);
            assert!(
                text.chars().count() <= usize::from(format.widest_label()),
                "The text {text} of {seconds} is wider than {}.",
                format.widest_label()
            );
        }
        assert_eq!(format.text(3_599_999.0).chars().count(), 9);
        assert_eq!(format.text(1e300).chars().count(), 9);
    }

    /// The label of a duration writes whole seconds below 1000 hours, and
    /// whole hours from 1000 hours. The end of an axis rounds in that unit.
    #[test]
    fn the_label_unit_of_a_duration_is_a_second_and_then_an_hour() {
        let format = format_of(Some("duration"));
        assert_eq!(format.label_unit(187.0), (1.0, 0));
        assert_eq!(format.label_unit(3_599_999.0), (1.0, 0));
        assert_eq!(format.label_unit(3_600_000.0), (3_600.0, 0));
        assert_eq!(format.label_unit(-3_600_000.0), (3_600.0, 0));
        assert_eq!(format.letters(), (1.0, vec![1.0, 3_600.0]));
    }

    /// The list of the core and the rules of this function must name the same
    /// units. A name that the list holds and that no rule knows would pass
    /// `Dashboard::validate`, and it would then draw no letter of a unit.
    #[test]
    fn each_unit_of_the_core_takes_a_rule_of_its_own() {
        let plain = format_value(1_500.0, None, None);
        for name in thunderbox_core::UNITS {
            assert_ne!(
                format_value(1_500.0, Some(name), None),
                plain,
                "The unit {name} takes the format of a value with no unit."
            );
        }
    }

    #[test]
    fn format_value_keeps_every_place_that_the_caller_asks_for() {
        assert_eq!(format_value(42.0, Some("percent"), Some(2)), "42.00%");
        assert_eq!(format_value(1_536.0, Some("bytes"), Some(2)), "1.50KiB");
        assert_eq!(format_value(2.6, Some("seconds"), Some(0)), "3s");
        assert_eq!(format_value(7.0, None, Some(1)), "7.0");
    }

    /// A number that rounds to 1000 takes the next letter of the scale.
    /// Each row holds a value, a unit, a count of decimal places, and the text.
    #[test]
    fn format_value_takes_the_next_letter_when_the_rounded_number_reaches_1000() {
        for (value, unit, decimals, expected) in [
            (999.9, Some("bytes"), None, "1KiB"),
            (1_023_999.0, Some("bytes"), Some(2), "0.98MiB"),
            (1_048_000.0, Some("bytes"), None, "1MiB"),
            (999.6, None, Some(0), "1K"),
            (-999.9, Some("bytes"), None, "-1KiB"),
            (999_600.0, None, None, "1M"),
            (999_600_000.0, None, None, "1G"),
            (999_600_000_000.0, None, None, "1T"),
            (999_600_000_000_000.0, None, None, "1P"),
        ] {
            assert_eq!(
                format_value(value, unit, decimals),
                expected,
                "The value {value} must take the next letter."
            );
        }
    }

    /// A number that rounds to less than 1000 keeps its letter. Each row holds
    /// a value just below one step of the scale.
    #[test]
    fn format_value_keeps_the_letter_of_a_number_that_rounds_below_1000() {
        for (value, unit, decimals, expected) in [
            (999.4, None, None, "999"),
            (999.4, Some("bytes"), Some(0), "999B"),
            (999_400.0, None, None, "999K"),
            (999_400_000.0, None, None, "999M"),
            (999_400_000_000.0, None, None, "999G"),
            (999_400_000_000_000.0, None, None, "999T"),
            (1234.5678, None, Some(4), "1.2346K"),
            (1_023_989.0, Some("bytes"), Some(2), "999.99KiB"),
        ] {
            assert_eq!(
                format_value(value, unit, decimals),
                expected,
                "The value {value} must keep its letter."
            );
        }
    }

    /// No letter is larger than `P`. A number of 1000 `P` or more therefore
    /// keeps the letter `P`, and its whole part holds four digits or more.
    #[test]
    fn format_value_keeps_the_largest_letter_for_a_number_of_1000_or_more() {
        assert_eq!(format_value(1.5e18, None, Some(0)), "1500P");
        assert_eq!(format_value(999.6e15, None, None), "1000P");
        assert_eq!(bytes(Scale::Iec, false).text(2f64.powi(60)), "1024PiB");
    }

    fn bytes(scale: Scale, short: bool) -> NumberFormat<'static> {
        NumberFormat {
            unit: Some("bytes"),
            decimals: None,
            scale,
            short,
            bits: false,
        }
    }

    /// The IEC scale counts in steps of 1024, and its letters hold two
    /// characters. Each row holds a count of bytes and the text of the long
    /// form.
    #[test]
    fn the_iec_scale_counts_in_steps_of_1024() {
        for (value, expected) in [
            (0.0, "0B"),
            (512.0, "512B"),
            (1_024.0, "1KiB"),
            (1_536.0, "1.5KiB"),
            (12.3 * 1_048_576.0, "12.3MiB"),
            (855.0 * 1_048_576.0, "855MiB"),
            (1_024.0_f64.powi(3), "1GiB"),
            (1_024.0_f64.powi(4), "1TiB"),
            (1.5 * 1_024.0_f64.powi(5), "1.5PiB"),
        ] {
            assert_eq!(
                bytes(Scale::Iec, false).text(value),
                expected,
                "The value {value} on the IEC scale."
            );
        }
    }

    /// The whole part holds three digits at most on the IEC scale too. The
    /// number 1010 KiB therefore takes the letter `Mi`.
    #[test]
    fn the_iec_scale_keeps_three_digits_in_the_whole_part() {
        assert_eq!(bytes(Scale::Iec, false).text(1_010.0 * 1_024.0), "1MiB");
        assert_eq!(bytes(Scale::Iec, false).text(999.0 * 1_024.0), "999KiB");
        assert_eq!(bytes(Scale::Iec, false).text(1_000.0), "1KiB");
        assert_eq!(bytes(Scale::Iec, false).text(1_023.0), "1KiB");
        assert_eq!(bytes(Scale::Iec, false).text(999.4), "999B");
    }

    #[test]
    fn the_si_scale_counts_in_steps_of_1000() {
        for (value, expected) in [
            (999.0, "999B"),
            (1_500.0, "1.5KB"),
            (2_000_000.0, "2MB"),
            (3_000_000_000.0, "3GB"),
            (999_999.0, "1MB"),
        ] {
            assert_eq!(
                bytes(Scale::Si, false).text(value),
                expected,
                "The value {value} on the SI scale."
            );
        }
    }

    /// The short form writes the letter of the scale alone. A number with no
    /// letter then holds no unit at all.
    #[test]
    fn the_short_form_leaves_out_the_letter_b() {
        assert_eq!(bytes(Scale::Iec, true).text(512.0), "512");
        assert_eq!(bytes(Scale::Iec, true).text(1_536.0), "1.5Ki");
        assert_eq!(bytes(Scale::Iec, true).text(12.3 * 1_048_576.0), "12.3Mi");
        assert_eq!(bytes(Scale::Si, true).text(1_500.0), "1.5K");
        assert_eq!(bytes(Scale::Si, true).text(512.0), "512");
        assert_eq!(bytes(Scale::Iec, true).text(-1_536.0), "-1.5Ki");
    }

    #[test]
    fn a_rate_of_bytes_keeps_its_suffix_in_both_forms() {
        let rate = |scale, short| NumberFormat {
            unit: Some("bytes/s"),
            decimals: None,
            scale,
            short,
            bits: false,
        };
        assert_eq!(
            rate(Scale::Iec, false).text(12.3 * 1_048_576.0),
            "12.3MiB/s"
        );
        assert_eq!(rate(Scale::Iec, true).text(12.3 * 1_048_576.0), "12.3Mi/s");
        assert_eq!(rate(Scale::Iec, false).text(512.0), "512B/s");
        assert_eq!(rate(Scale::Iec, true).text(512.0), "512/s");
        assert_eq!(rate(Scale::Si, false).text(1_500.0), "1.5KB/s");
        assert_eq!(rate(Scale::Si, true).text(1_500.0), "1.5K/s");
    }

    /// A count of things has no scale of 1024, and a unit that has no scale
    /// ignores both fields.
    #[test]
    fn a_number_that_is_not_a_count_of_bytes_ignores_the_scale_and_the_short_form() {
        for unit in [
            None,
            Some("furlongs"),
            Some("percent"),
            Some("seconds"),
            Some("celsius"),
            Some("duration"),
        ] {
            let plain = NumberFormat {
                unit,
                ..NumberFormat::default()
            };
            let set = NumberFormat {
                unit,
                decimals: None,
                scale: Scale::Iec,
                short: true,
                bits: true,
            };
            let other = NumberFormat {
                scale: Scale::Si,
                short: false,
                ..set
            };
            assert_eq!(set.text(1_536.0), plain.text(1_536.0), "The unit {unit:?}.");
            assert_eq!(
                other.text(1_536.0),
                plain.text(1_536.0),
                "The unit {unit:?}."
            );
        }
        assert_eq!(NumberFormat::default().text(1_500.0), "1.5K");
    }

    /// Returns a format for a count of bytes in bits.
    fn bits(unit: &'static str, scale: Scale, short: bool) -> NumberFormat<'static> {
        NumberFormat {
            unit: Some(unit),
            decimals: None,
            scale,
            short,
            bits: true,
        }
    }

    /// The format multiplies the count of bytes by 8, and the long form writes
    /// `bit`. Each row holds a count of bytes, a format, and the text.
    #[test]
    fn a_format_in_bits_multiplies_the_count_of_bytes_by_8_and_writes_bit() {
        for (value, format, expected) in [
            (64.0, bits("bytes", Scale::Iec, false), "512bit"),
            (
                12_500_000.0,
                bits("bytes/s", Scale::Iec, false),
                "95.4Mibit/s",
            ),
            (12_500_000.0, bits("bytes/s", Scale::Si, false), "100Mbit/s"),
            (0.0, bits("bytes", Scale::Iec, false), "0bit"),
            (125.0, bits("bytes", Scale::Si, false), "1Kbit"),
        ] {
            assert_eq!(format.text(value), expected, "The value {value}.");
        }
    }

    /// The short form writes the letter of the scale and one letter `b`.
    #[test]
    fn a_format_in_bits_writes_one_letter_b_in_the_short_form() {
        for (value, format, expected) in [
            (64.0, bits("bytes", Scale::Iec, true), "512b"),
            (12_500_000.0, bits("bytes/s", Scale::Iec, true), "95.4Mib/s"),
            (12_500_000.0, bits("bytes/s", Scale::Si, true), "100Mb/s"),
        ] {
            assert_eq!(format.text(value), expected, "The value {value}.");
        }
    }

    #[test]
    fn a_format_in_bits_keeps_the_sign_of_a_negative_number() {
        assert_eq!(bits("bytes", Scale::Iec, false).text(-64.0), "-512bit");
        assert_eq!(
            bits("bytes/s", Scale::Si, true).text(-12_500_000.0),
            "-100Mb/s"
        );
    }

    /// The product takes the next letter when it rounds to 1000. The value
    /// 124 900 bytes is 999 200 bits, and 124 999 bytes is 999 992 bits.
    #[test]
    fn a_format_in_bits_takes_the_next_letter_when_the_product_rounds_to_1000() {
        let si = bits("bytes", Scale::Si, false);
        assert_eq!(si.text(124_900.0), "999Kbit");
        assert_eq!(si.text(124_999.0), "1Mbit");
        let iec = bits("bytes", Scale::Iec, false);
        assert_eq!(iec.text(124.9 * 1024.0), "999Kibit");
        assert_eq!(iec.text(125.0 * 1024.0), "1Mibit");
    }

    #[test]
    fn a_format_in_bits_keeps_every_place_that_the_caller_asks_for() {
        let format = NumberFormat {
            decimals: Some(2),
            ..bits("bytes/s", Scale::Si, false)
        };
        assert_eq!(format.text(12_500_000.0), "100.00Mbit/s");
        assert_eq!(format.text(64.0), "512.00bit/s");
    }

    #[test]
    fn a_format_in_bits_returns_a_symbol_for_a_value_that_is_not_finite() {
        assert_eq!(bits("bytes", Scale::Iec, false).text(f64::NAN), MISSING);
    }

    /// Only a count of bytes has a form in bits. A number with no unit, and a
    /// number of another unit, keep their text.
    #[test]
    fn a_number_that_is_not_a_count_of_bytes_ignores_the_bits_field() {
        for unit in [
            None,
            Some("furlongs"),
            Some("percent"),
            Some("seconds"),
            Some("celsius"),
            Some("duration"),
        ] {
            let plain = NumberFormat {
                unit,
                ..NumberFormat::default()
            };
            let in_bits = NumberFormat {
                bits: true,
                ..plain
            };
            assert_eq!(
                in_bits.text(1_536.0),
                plain.text(1_536.0),
                "The unit {unit:?}."
            );
            assert_eq!(in_bits.text(42.7), plain.text(42.7), "The unit {unit:?}.");
        }
    }

    #[test]
    fn the_default_format_is_the_iec_scale_and_the_long_form() {
        let format = NumberFormat::default();
        assert_eq!((format.scale, format.short), (Scale::Iec, false));
        assert!(!format.bits);
        let of_bytes = NumberFormat {
            unit: Some("bytes"),
            ..format
        };
        assert_eq!(of_bytes.text(1_536.0), "1.5KiB");
    }

    #[test]
    fn a_format_keeps_every_place_that_the_caller_asks_for() {
        let format = NumberFormat {
            decimals: Some(2),
            ..bytes(Scale::Iec, true)
        };
        assert_eq!(format.text(1_536.0), "1.50Ki");
        assert_eq!(format.text(512.0), "512.00");
    }

    #[test]
    fn a_format_returns_a_symbol_for_a_value_that_is_not_finite() {
        assert_eq!(bytes(Scale::Iec, true).text(f64::NAN), MISSING);
    }

    #[test]
    fn format_time_returns_the_time_of_day() {
        assert_eq!(format_time(0), "00:00:00");
        assert_eq!(format_time(3_661_000), "01:01:01");
        assert_eq!(format_time(86_399_000), "23:59:59");
        assert_eq!(format_time(86_400_000), "00:00:00");
    }

    #[test]
    fn format_time_reads_a_moment_before_the_epoch() {
        assert_eq!(format_time(-1000), "23:59:59");
    }

    #[test]
    fn format_clock_writes_the_time_of_day_for_a_span_under_one_day() {
        assert_eq!(format_clock(3_661_000, 60_000), "01:01:01");
        assert_eq!(format_clock(3_661_000, 86_399_999), "01:01:01");
    }

    #[test]
    fn format_clock_writes_the_date_for_a_span_of_one_day_or_more() {
        assert_eq!(format_clock(0, 86_400_000), "01-01 00:00");
        assert_eq!(format_clock(3_661_000, 172_800_000), "01-01 01:01");
    }

    #[test]
    fn format_clock_reads_a_day_of_a_leap_year() {
        // 2024-02-29 12:30:45 UTC.
        assert_eq!(format_clock(1_709_209_845_000, 172_800_000), "02-29 12:30");
        // 2024-03-01 00:00:00 UTC.
        assert_eq!(format_clock(1_709_251_200_000, 172_800_000), "03-01 00:00");
        // 2023-12-31 23:59:59 UTC.
        assert_eq!(format_clock(1_704_067_199_000, 172_800_000), "12-31 23:59");
    }

    #[test]
    fn format_clock_reads_a_moment_before_the_epoch() {
        assert_eq!(format_clock(-1000, 172_800_000), "12-31 23:59");
        // 1969-07-20 20:17:40 UTC.
        assert_eq!(format_clock(-14_182_940_000, 172_800_000), "07-20 20:17");
    }

    #[test]
    fn format_from_now_names_the_present_moment() {
        assert_eq!(format_from_now(0, 1_000), "now");
    }

    #[test]
    fn format_from_now_marks_a_moment_in_the_past_with_a_minus_sign() {
        assert_eq!(format_from_now(-500, 100), "-500ms");
        assert_eq!(format_from_now(-30_000, 15_000), "-30s");
        assert_eq!(format_from_now(-600_000, 300_000), "-10m");
        assert_eq!(format_from_now(-7_200_000, 10_800_000), "-2h");
    }

    #[test]
    fn format_from_now_marks_a_moment_in_the_future_with_a_plus_sign() {
        assert_eq!(format_from_now(300_000, 150_000), "+5m");
        assert_eq!(format_from_now(5_000, 1_000), "+5s");
    }

    /// The unit comes from the distance between two labels, and not from the
    /// value. An axis of one hour that ended one hour ago would otherwise read
    /// the same text twice.
    #[test]
    fn format_from_now_selects_the_unit_from_the_distance_between_two_labels() {
        let step = 1_800_000;
        let labels = [
            format_from_now(-7_200_000, step),
            format_from_now(-5_400_000, step),
            format_from_now(-3_600_000, step),
        ];
        assert_eq!(labels, ["-120m", "-90m", "-60m"]);
    }

    /// A value that rounds to zero in the unit of the axis takes a shorter
    /// unit. The text `-0m` states both a distance and no distance, and the
    /// function keeps the word `now` for a distance of nothing.
    #[test]
    fn format_from_now_writes_no_count_of_zero() {
        assert_eq!(format_from_now(-1_000, 60_000), "-1s");
        assert_eq!(format_from_now(1_000, 60_000), "+1s");
        assert_eq!(format_from_now(-30, 60_000), "-30ms");
    }

    /// A value that needs four digits in the unit of the axis takes a longer
    /// unit. A label of eight characters does not fit a narrow panel. The
    /// three labels must still differ, so the longer unit keeps one decimal
    /// place.
    #[test]
    fn format_from_now_writes_no_count_of_four_digits() {
        let step = 500;
        let labels = [
            format_from_now(-61_000, step),
            format_from_now(-60_500, step),
            format_from_now(-60_000, step),
        ];
        assert_eq!(labels, ["-61.0s", "-60.5s", "-60.0s"]);
        assert!(
            labels[0] != labels[1] && labels[1] != labels[2],
            "Two labels of one axis must differ. {labels:?}"
        );
    }

    /// The axis of a panel and the status row of a program must name one unit
    /// for one width. The widest range of this project is ten years, and both
    /// texts then name a count of days.
    #[test]
    fn format_from_now_names_a_count_of_days() {
        let ten_years = thunderbox_core::MAX_SPAN_MS;
        assert_eq!(format_from_now(-ten_years, ten_years / 2), "-3650d");
        assert_eq!(format_from_now(-172_800_000, 86_400_000), "-2d");
    }

    #[test]
    fn format_held_window_names_both_ends_of_a_window_under_a_day() {
        let window = TimeWindow {
            from: 50_400_000,
            to: 50_520_000,
            now: 60_000_000,
        };
        assert_eq!(
            format_held_window(window),
            "The panels hold 14:00:00 to 14:02:00 UTC. Press f to follow the clock behind, or 0 to return."
        );
    }

    #[test]
    fn format_held_window_writes_the_date_for_a_window_of_two_days() {
        let window = TimeWindow {
            from: 0,
            to: 172_800_000,
            now: 200_000_000,
        };
        assert_eq!(
            format_held_window(window),
            "The panels hold 01-01 00:00 to 01-03 00:00 UTC. Press f to follow the clock behind, or 0 to return."
        );
    }

    #[test]
    fn format_held_window_does_not_change_when_only_the_present_moment_changes() {
        let window = |now| TimeWindow {
            from: 50_400_000,
            to: 50_520_000,
            now,
        };
        assert_eq!(
            format_held_window(window(60_000_000)),
            format_held_window(window(90_000_000))
        );
    }

    #[test]
    fn format_held_window_short_names_both_ends_and_the_key() {
        let window = TimeWindow {
            from: 50_400_000,
            to: 50_520_000,
            now: 60_000_000,
        };
        assert_eq!(
            format_held_window_short(window),
            "Held 14:00:00 to 14:02:00. f follows, 0 returns."
        );
    }

    #[test]
    fn format_window_names_the_width_and_the_distance_back_in_time() {
        let window = TimeWindow {
            from: 0,
            to: 300_000,
            now: 3_900_000,
        };
        assert_eq!(
            format_window(window),
            "The panels show 5 minutes that ended 1 hour ago."
        );
    }

    #[test]
    fn format_window_names_a_window_that_ends_at_the_present_moment() {
        let window = TimeWindow {
            from: 0,
            to: 300_000,
            now: 300_000,
        };
        assert_eq!(format_window(window), "The panels show the last 5 minutes.");
    }

    #[test]
    fn format_window_writes_the_name_of_one_unit_without_the_letter_s() {
        let window = TimeWindow {
            from: 0,
            to: 60_000,
            now: 120_000,
        };
        assert_eq!(
            format_window(window),
            "The panels show 1 minute that ended 1 minute ago."
        );
    }

    #[test]
    fn format_window_names_a_window_of_days() {
        let window = TimeWindow {
            from: 0,
            to: 172_800_000,
            now: 172_800_000,
        };
        assert_eq!(format_window(window), "The panels show the last 2 days.");
    }

    #[test]
    fn format_window_does_not_panic_for_the_limits_of_the_number() {
        let ends = [i64::MIN, -1, 0, 1, i64::MAX];
        for from in ends {
            for to in ends {
                for now in ends {
                    let text = format_window(TimeWindow { from, to, now });
                    assert!(text.starts_with("The panels show"), "The text is {text}");
                }
            }
        }
    }

    #[test]
    fn format_window_names_a_window_that_ended_a_very_long_time_ago() {
        let window = TimeWindow {
            from: i64::MIN,
            to: i64::MIN,
            now: i64::MAX,
        };
        let text = format_window(window);
        assert!(text.contains("that ended"), "The text is {text}");
        assert!(text.ends_with(" days ago."), "The text is {text}");
    }

    #[test]
    fn format_from_now_does_not_panic_for_the_limits_of_the_number() {
        for offset in [i64::MIN, i64::MIN + 1, -1, 1, i64::MAX] {
            for step in [i64::MIN, -1, 0, 1, i64::MAX] {
                let text = format_from_now(offset, step);
                assert!(!text.is_empty());
            }
        }
    }

    fn format_of(unit: Option<&'static str>) -> NumberFormat<'static> {
        NumberFormat {
            unit,
            ..NumberFormat::default()
        }
    }

    #[test]
    fn the_widest_label_of_a_unit_holds_the_width_of_the_table() {
        assert_eq!(format_of(Some("percent")).widest_label(), 4);
        assert_eq!(format_of(Some("celsius")).widest_label(), 5);
        assert_eq!(format_of(Some("seconds")).widest_label(), 6);
        assert_eq!(format_of(Some("duration")).widest_label(), 9);
        assert_eq!(format_of(None).widest_label(), 6);
        assert_eq!(format_of(Some("furlongs")).widest_label(), 6);
    }

    #[test]
    fn the_widest_label_of_a_count_of_bytes_follows_the_form() {
        let width = |unit, scale, short, bits| {
            NumberFormat {
                unit: Some(unit),
                scale,
                short,
                bits,
                ..NumberFormat::default()
            }
            .widest_label()
        };
        // The text `999.9MiB/s` holds 10 cells, and `999.9Mi/s` holds 9.
        assert_eq!(width("bytes/s", Scale::Iec, false, false), 10);
        assert_eq!(width("bytes/s", Scale::Iec, true, false), 9);
        assert_eq!(width("bytes", Scale::Iec, false, false), 8);
        assert_eq!(width("bytes", Scale::Iec, true, false), 7);
        assert_eq!(width("bytes/s", Scale::Si, false, false), 9);
        assert_eq!(width("bytes/s", Scale::Iec, false, true), 12);
        assert_eq!(width("bytes/s", Scale::Iec, true, true), 10);
        assert_eq!(width("bytes", Scale::Si, true, true), 7);
    }

    /// A rate with no decimal place writes `999Ki/s` at most, which holds 7
    /// cells. A count in bits on the SI scale holds 7 cells too.
    #[test]
    fn the_widest_label_of_a_count_of_bytes_with_no_decimal_place_holds_three_digits() {
        let width = |scale, bits| {
            NumberFormat {
                unit: Some("bytes/s"),
                decimals: Some(0),
                scale,
                short: true,
                bits,
            }
            .widest_label()
        };
        assert_eq!(width(Scale::Iec, false), 7);
        assert_eq!(width(Scale::Si, false), 6);
        assert_eq!(width(Scale::Si, true), 7);
    }

    /// A format that states no decimal place writes a whole number of at most
    /// three digits, with the letter of its scale. ADR 0173 in
    /// `docs/contributor/adr` records the rule. A number that rounds to 1000
    /// takes the next letter, on the IEC scale and on the SI scale.
    #[test]
    fn a_format_with_no_decimal_place_writes_at_most_three_digits_with_the_next_letter() {
        let rate = |scale, bits| NumberFormat {
            unit: Some("bytes/s"),
            decimals: Some(0),
            scale,
            short: true,
            bits,
        };
        let ki = 1_024.0;
        for (value, expected) in [
            (0.0, "0/s"),
            (0.4, "0/s"),
            (9.2 * ki, "9Ki/s"),
            (99.6 * ki, "100Ki/s"),
            (999.4 * ki, "999Ki/s"),
            (999.6 * ki, "1Mi/s"),
            (1_000.0 * ki, "1Mi/s"),
            (1_023.9 * ki, "1Mi/s"),
            (1.5 * ki * ki, "2Mi/s"),
        ] {
            assert_eq!(
                rate(Scale::Iec, false).text(value),
                expected,
                "The value {value} on the IEC scale."
            );
        }
        for (value, expected) in [
            (0.0, "0b/s"),
            (124.9, "999b/s"),
            (125.0, "1Kb/s"),
            (1_234.0, "10Kb/s"),
            (125_000.0, "1Mb/s"),
        ] {
            assert_eq!(
                rate(Scale::Si, true).text(value),
                expected,
                "The value {value} in bits on the SI scale."
            );
        }
    }

    #[test]
    fn a_format_with_no_decimal_place_writes_the_missing_symbol_for_a_value_that_is_not_finite() {
        let format = NumberFormat {
            decimals: Some(0),
            ..bytes(Scale::Iec, true)
        };
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(format.text(value), MISSING);
            assert_eq!(format.parts(value), (MISSING.to_string(), String::new()));
        }
    }

    /// The automatic form never writes four digits either: from 1000 to 1023
    /// of one letter, it takes the next letter. ADR 0173 records that fact.
    #[test]
    fn the_automatic_form_writes_no_four_digits_from_1000_to_1023() {
        let format = bytes(Scale::Iec, true);
        for value in [
            1_000.0,
            1_023.0,
            1_023.9,
            1_000.0 * 1_024.0,
            1_023.9 * 1_024.0,
        ] {
            let text = format.text(value);
            let digits = text.chars().take_while(|c| c.is_ascii_digit()).count();
            assert!(digits <= 3, "The value {value} writes {text}.");
        }
    }

    #[test]
    fn the_widest_label_adds_the_decimals_that_the_format_states() {
        let width = |unit, decimals| {
            NumberFormat {
                unit,
                decimals,
                ..NumberFormat::default()
            }
            .widest_label()
        };
        // The text `100.0%` holds 6 cells, and `100.00%` holds 7.
        assert_eq!(width(Some("percent"), Some(1)), 6);
        assert_eq!(width(Some("percent"), Some(2)), 7);
        assert_eq!(width(Some("percent"), Some(0)), 4);
        assert_eq!(width(Some("celsius"), Some(1)), 7);
        assert_eq!(width(Some("seconds"), Some(3)), 8);
        assert_eq!(width(None, Some(2)), 7);
    }

    #[test]
    fn no_text_of_a_format_is_wider_than_its_widest_label() {
        let values = [
            0.0, 0.04, 0.5, 1.234, 5.0, 12.34, 99.94, 99.99, 100.0, 512.0, 999.0, 999.4, 1_000.0,
            1_023.0, 15_300.0, 999_900.0, 12.5e6, 1.0e9, 3.3e12, 8.0e15,
        ];
        for unit in [None, Some("bytes"), Some("bytes/s"), Some("seconds")] {
            for scale in [Scale::Iec, Scale::Si] {
                for (short, bits) in [(false, false), (true, false), (false, true), (true, true)] {
                    let format = NumberFormat {
                        unit,
                        scale,
                        short,
                        bits,
                        ..NumberFormat::default()
                    };
                    for value in values {
                        // A number of seconds from 100 has 3 whole digits.
                        if unit == Some("seconds") && value >= 100.0 {
                            continue;
                        }
                        let text = format.text(value);
                        assert!(
                            text.chars().count() <= usize::from(format.widest_label()),
                            "The text {text} of {value} in {format:?} is wider than {}.",
                            format.widest_label()
                        );
                    }
                }
            }
        }
        for unit in ["percent", "celsius"] {
            for value in [0.0, 0.4, 5.0, 42.7, 99.5, 100.0, 999.0] {
                let format = format_of(Some(unit));
                let text = format.text(value);
                assert!(
                    text.chars().count() <= usize::from(format.widest_label()),
                    "The text {text} is wider than {}.",
                    format.widest_label()
                );
            }
        }
    }

    /// Returns the two texts of a value, as owned text, for a comparison.
    fn pieces(format: NumberFormat<'_>, value: f64) -> (String, String) {
        format.parts(value)
    }

    fn pair(number: &str, unit: &str) -> (String, String) {
        (number.to_string(), unit.to_string())
    }

    #[test]
    fn parts_write_the_unit_percent_as_a_number_and_a_sign() {
        let format = NumberFormat {
            unit: Some("percent"),
            ..NumberFormat::default()
        };
        assert_eq!(pieces(format, 42.7), pair("43", "%"));
        assert_eq!(pieces(format, 0.0), pair("0", "%"));
    }

    #[test]
    fn parts_write_the_unit_celsius_as_a_number_and_a_degree_sign_with_a_letter() {
        let format = NumberFormat {
            unit: Some("celsius"),
            ..NumberFormat::default()
        };
        assert_eq!(pieces(format, 53.0), pair("53", "°C"));
        assert_eq!(pieces(format, -4.0), pair("-4", "°C"));
        let decimals = NumberFormat {
            decimals: Some(1),
            ..format
        };
        assert_eq!(pieces(decimals, 48.6), pair("48.6", "°C"));
    }

    #[test]
    fn parts_write_the_unit_seconds_as_a_number_and_a_letter() {
        let format = NumberFormat {
            unit: Some("seconds"),
            ..NumberFormat::default()
        };
        assert_eq!(pieces(format, 2.5), pair("2.5", "s"));
        let whole = NumberFormat {
            decimals: Some(0),
            ..format
        };
        assert_eq!(pieces(whole, 2.6), pair("3", "s"));
    }

    #[test]
    fn parts_write_a_count_of_bytes_with_the_letter_of_the_scale_in_the_unit() {
        assert_eq!(
            pieces(bytes(Scale::Iec, false), 1_536.0),
            pair("1.5", "KiB")
        );
        assert_eq!(pieces(bytes(Scale::Iec, true), 1_536.0), pair("1.5", "Ki"));
        assert_eq!(pieces(bytes(Scale::Si, false), 1_500.0), pair("1.5", "KB"));
        assert_eq!(pieces(bytes(Scale::Si, true), 1_500.0), pair("1.5", "K"));
        assert_eq!(pieces(bytes(Scale::Iec, false), 999.0), pair("999", "B"));
        assert_eq!(pieces(bytes(Scale::Iec, true), 512.0), pair("512", ""));
        assert_eq!(
            pieces(bytes(Scale::Iec, false), -1_536.0),
            pair("-1.5", "KiB")
        );
    }

    #[test]
    fn parts_write_a_rate_with_the_suffix_in_the_unit() {
        let rate = |scale, short| NumberFormat {
            unit: Some("bytes/s"),
            decimals: None,
            scale,
            short,
            bits: false,
        };
        let mebi = 12.3 * 1_048_576.0;
        assert_eq!(pieces(rate(Scale::Iec, false), mebi), pair("12.3", "MiB/s"));
        assert_eq!(pieces(rate(Scale::Iec, true), mebi), pair("12.3", "Mi/s"));
        assert_eq!(pieces(rate(Scale::Iec, true), 512.0), pair("512", "/s"));
    }

    #[test]
    fn parts_write_a_count_of_bits_with_the_word_bit_in_the_unit() {
        assert_eq!(
            pieces(bits("bytes", Scale::Iec, false), 64.0),
            pair("512", "bit")
        );
        assert_eq!(
            pieces(bits("bytes/s", Scale::Si, false), 12_500_000.0),
            pair("100", "Mbit/s")
        );
        assert_eq!(
            pieces(bits("bytes/s", Scale::Si, true), 12_500_000.0),
            pair("100", "Mb/s")
        );
    }

    #[test]
    fn parts_write_a_number_with_no_unit_and_a_number_with_an_unknown_unit() {
        assert_eq!(pieces(NumberFormat::default(), 1_500.0), pair("1.5", "K"));
        assert_eq!(pieces(NumberFormat::default(), 7.0), pair("7", ""));
        let unknown = NumberFormat {
            unit: Some("furlongs"),
            ..NumberFormat::default()
        };
        assert_eq!(pieces(unknown, 150_000.0), pair("150", "K"));
        let decimals = NumberFormat {
            decimals: Some(1),
            ..NumberFormat::default()
        };
        assert_eq!(pieces(decimals, 7.0), pair("7.0", ""));
        assert_eq!(pieces(decimals, -1_500.0), pair("-1.5", "K"));
    }

    #[test]
    fn parts_write_a_value_that_is_not_finite_as_the_symbol_and_no_unit() {
        for unit in [
            None,
            Some("percent"),
            Some("celsius"),
            Some("bytes"),
            Some("seconds"),
        ] {
            let format = NumberFormat {
                unit,
                ..NumberFormat::default()
            };
            for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(
                    pieces(format, value),
                    pair(MISSING, ""),
                    "The unit {unit:?}."
                );
            }
        }
    }

    #[test]
    fn the_number_of_a_part_holds_no_letter_and_the_unit_holds_no_digit() {
        let formats = [
            NumberFormat::default(),
            bytes(Scale::Iec, false),
            bytes(Scale::Si, true),
            bits("bytes/s", Scale::Iec, false),
        ];
        for format in formats {
            for value in [0.0, 1.0, 12.5, 999.4, 1_536.0, 3.0e9, -42.0, -1.5e7] {
                let (number, unit) = format.parts(value);
                assert!(
                    number
                        .chars()
                        .all(|c| c.is_ascii_digit() || c == '.' || c == '-'),
                    "The number {number:?} of {value} in {format:?}."
                );
                assert!(
                    !unit.chars().any(|c| c.is_ascii_digit() || c == '.'),
                    "The unit {unit:?} of {value} in {format:?}."
                );
            }
        }
    }

    #[test]
    fn the_join_of_the_parts_is_the_text_for_each_unit_and_each_value() {
        let units = [
            None,
            Some("percent"),
            Some("celsius"),
            Some("seconds"),
            Some("bytes"),
            Some("bytes/s"),
            Some("furlongs"),
        ];
        let values = [
            0.0,
            0.04,
            1.0,
            9.99,
            12.5,
            99.5,
            999.4,
            999.6,
            1_000.0,
            1_536.0,
            123_456.0,
            1.0e9,
            3.3e12,
            1.5e18,
            -1.0,
            -42.7,
            -1_536.0,
            -2.5e9,
            f64::NAN,
            f64::INFINITY,
        ];
        for unit in units {
            for decimals in [None, Some(0), Some(1), Some(3)] {
                for scale in [Scale::Iec, Scale::Si] {
                    for short in [false, true] {
                        for in_bits in [false, true] {
                            let format = NumberFormat {
                                unit,
                                decimals,
                                scale,
                                short,
                                bits: in_bits,
                            };
                            for value in values {
                                let (number, unit_text) = format.parts(value);
                                assert_eq!(
                                    format!("{number}{unit_text}"),
                                    format.text(value),
                                    "The value {value} in {format:?}."
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
