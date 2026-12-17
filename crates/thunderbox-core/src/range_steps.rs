//! The steps of the width that the keys `-` and `+` move the time range along.
//!
//! A step is one width of the time range. The key `-` makes the range as wide
//! as the next step, and the key `+` makes it as narrow as the step before.
//! ADR 0190 in `docs/contributor/adr` records the rules.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::time::{MAX_SPAN_MS, MIN_SPAN_MS, duration_text, parse_duration_ms};

/// The widths of the default steps, in milliseconds, from the narrowest to the
/// widest.
///
/// The steps are 1m, 2m, 5m, 10m, 15m, 20m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d,
/// 2d, 3d, 5d, and 7d. The owner of the project chose them.
///
/// # Examples
///
/// ```
/// use thunderbox_core::DEFAULT_RANGE_STEPS;
/// assert_eq!(DEFAULT_RANGE_STEPS.first(), Some(&60_000));
/// assert_eq!(DEFAULT_RANGE_STEPS.last(), Some(&604_800_000));
/// ```
pub const DEFAULT_RANGE_STEPS: [i64; 18] = [
    60_000,
    2 * 60_000,
    5 * 60_000,
    10 * 60_000,
    15 * 60_000,
    20 * 60_000,
    30 * 60_000,
    HOUR_MS,
    2 * HOUR_MS,
    4 * HOUR_MS,
    6 * HOUR_MS,
    8 * HOUR_MS,
    12 * HOUR_MS,
    DAY_MS,
    2 * DAY_MS,
    3 * DAY_MS,
    5 * DAY_MS,
    7 * DAY_MS,
];

/// The number of milliseconds in one hour.
const HOUR_MS: i64 = 3_600_000;

/// The number of milliseconds in one day.
const DAY_MS: i64 = 24 * HOUR_MS;

/// The narrowest step of the powers of two, which is one minute.
const FIRST_POWER_OF_TWO_MS: i64 = 60_000;

/// One key press past an end of the steps makes the range this many times
/// wider, or this many times narrower.
const WIDTH_FACTOR: i64 = 2;

/// The steps of the width that the keys `-` and `+` move the time range along.
///
/// The field `range_steps` at the top level of a dashboard file states the
/// steps. The field takes a name, or a list of widths:
///
/// ```toml
/// range_steps = "default"
/// range_steps = "powers_of_two"
/// range_steps = ["1m", "5m", "1h"]
/// ```
///
/// A dashboard that states no field takes [`RangeSteps::Default`].
/// [`RangeSteps::wider`] and [`RangeSteps::narrower`] hold the rule of the
/// keys. ADR 0190 in `docs/contributor/adr` records the decision.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RangeSteps {
    /// The widths of [`DEFAULT_RANGE_STEPS`]. This value is the default value.
    #[default]
    Default,
    /// One minute, and each width two times the width before it: 1m, 2m, 4m,
    /// 8m, and so on. The last step is the widest such width that is not
    /// wider than [`MAX_SPAN_MS`].
    PowersOfTwo,
    /// The widths that a dashboard states, in milliseconds.
    ///
    /// [`RangeSteps::check`] accepts a list that holds one width or more, from
    /// the narrowest to the widest. Each width is between [`MIN_SPAN_MS`] and
    /// [`MAX_SPAN_MS`], and no width appears two times.
    List(Vec<i64>),
}

impl RangeSteps {
    /// The names that a dashboard file can state in place of a list, in the
    /// order that the error for an unknown name lists them.
    const NAMES: [&'static str; 2] = ["default", "powers_of_two"];

    /// Returns the widths of the steps, in milliseconds, from the narrowest to
    /// the widest.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::RangeSteps;
    /// let powers = RangeSteps::PowersOfTwo.widths();
    /// assert_eq!(&powers[..4], &[60_000, 120_000, 240_000, 480_000]);
    /// ```
    pub fn widths(&self) -> Cow<'_, [i64]> {
        match self {
            Self::Default => Cow::Borrowed(&DEFAULT_RANGE_STEPS),
            Self::PowersOfTwo => Cow::Owned(
                std::iter::successors(Some(FIRST_POWER_OF_TWO_MS), |width| {
                    width.checked_mul(WIDTH_FACTOR)
                })
                .take_while(|width| *width <= MAX_SPAN_MS)
                .collect(),
            ),
            Self::List(widths) => Cow::Borrowed(widths),
        }
    }

    /// Returns the width that the key `-` asks for, from a width of `span_ms`.
    ///
    /// The result is the narrowest step that is wider than `span_ms`. A width
    /// between two steps therefore goes to the wider step. A width at the
    /// widest step or wider has no such step, and the result is then two times
    /// `span_ms`. The caller passes the result to
    /// [`crate::TimeRange::with_span_ms`], which keeps the width at
    /// [`MAX_SPAN_MS`] or less.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::RangeSteps;
    /// let steps = RangeSteps::Default;
    /// // 3 minutes is not a step, so the key goes to the next step.
    /// assert_eq!(steps.wider(180_000), 300_000);
    /// // 7 days is the widest step, so the key doubles the width.
    /// assert_eq!(steps.wider(604_800_000), 1_209_600_000);
    /// ```
    pub fn wider(&self, span_ms: i64) -> i64 {
        self.widths()
            .iter()
            .copied()
            .find(|width| *width > span_ms)
            .unwrap_or_else(|| span_ms.saturating_mul(WIDTH_FACTOR))
    }

    /// Returns the width that the keys `+` and `=` ask for, from a width of
    /// `span_ms`.
    ///
    /// The result is the widest step that is narrower than `span_ms`. A width
    /// between two steps therefore goes to the narrower step. A width at the
    /// narrowest step or narrower has no such step, and the result is then
    /// half of `span_ms`. The caller passes the result to
    /// [`crate::TimeRange::with_span_ms`], which keeps the width at
    /// [`MIN_SPAN_MS`] or more.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::RangeSteps;
    /// let steps = RangeSteps::Default;
    /// // 3 minutes is not a step, so the key goes to the step before.
    /// assert_eq!(steps.narrower(180_000), 120_000);
    /// // 14 days is not a step, so the key goes to the widest step.
    /// assert_eq!(steps.narrower(1_209_600_000), 604_800_000);
    /// // 1 minute is the narrowest step, so the key halves the width.
    /// assert_eq!(steps.narrower(60_000), 30_000);
    /// ```
    pub fn narrower(&self, span_ms: i64) -> i64 {
        self.widths()
            .iter()
            .copied()
            .rev()
            .find(|width| *width < span_ms)
            .unwrap_or(span_ms / WIDTH_FACTOR)
    }

    /// Checks the widths of a list.
    ///
    /// A name always passes.
    ///
    /// # Errors
    ///
    /// This method returns the reason as text in each of these conditions:
    ///
    /// - the list holds no width;
    /// - a width is narrower than [`MIN_SPAN_MS`];
    /// - a width is wider than [`MAX_SPAN_MS`];
    /// - a width appears two times;
    /// - a width is narrower than the width before it.
    pub fn check(&self) -> std::result::Result<(), String> {
        let Self::List(widths) = self else {
            return Ok(());
        };
        if widths.is_empty() {
            return Err("The list holds no width. The list must hold one width or more.".into());
        }
        for &width in widths {
            if width < MIN_SPAN_MS {
                return Err(format!(
                    "The width {} is narrower than 1 second. Each width must be 1 second or more.",
                    duration_text(width)
                ));
            }
            if width > MAX_SPAN_MS {
                return Err(format!(
                    "The width {} is wider than {} days. Each width must be {} days or less.",
                    duration_text(width),
                    MAX_SPAN_MS / DAY_MS,
                    MAX_SPAN_MS / DAY_MS
                ));
            }
        }
        for pair in widths.windows(2) {
            let (before, after) = (pair[0], pair[1]);
            if after == before {
                return Err(format!(
                    "The width {} appears two times. Each width must appear one time only.",
                    duration_text(after)
                ));
            }
            if after < before {
                return Err(format!(
                    "The width {} follows the width {}. The widths must go from the narrowest \
                     to the widest.",
                    duration_text(after),
                    duration_text(before)
                ));
            }
        }
        Ok(())
    }

    /// Returns the value that a name states, or `None` for an unknown name.
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "default" => Some(Self::Default),
            "powers_of_two" => Some(Self::PowersOfTwo),
            _ => None,
        }
    }
}

impl Serialize for RangeSteps {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Default => serializer.serialize_str(Self::NAMES[0]),
            Self::PowersOfTwo => serializer.serialize_str(Self::NAMES[1]),
            Self::List(widths) => serializer.collect_seq(widths.iter().map(|w| duration_text(*w))),
        }
    }
}

/// Reads the field `range_steps`, which holds a name or a list of widths.
struct StepsVisitor;

impl<'de> serde::de::Visitor<'de> for StepsVisitor {
    type Value = RangeSteps;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the name \"default\", the name \"powers_of_two\", or a list of widths such as \
             [\"1m\", \"5m\", \"1h\"]"
        )
    }

    fn visit_str<E: serde::de::Error>(self, name: &str) -> std::result::Result<RangeSteps, E> {
        RangeSteps::from_name(name).ok_or_else(|| {
            E::custom(format!(
                "The name {name:?} is not a name of a set of steps. Use the name \"{}\", the \
                 name \"{}\", or a list of widths such as [\"1m\", \"5m\", \"1h\"].",
                RangeSteps::NAMES[0],
                RangeSteps::NAMES[1]
            ))
        })
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> std::result::Result<RangeSteps, A::Error> {
        use serde::de::Error as _;
        let mut widths = Vec::new();
        while let Some(text) = seq.next_element::<String>()? {
            widths.push(parse_duration_ms(&text).map_err(A::Error::custom)?);
        }
        Ok(RangeSteps::List(widths))
    }
}

impl<'de> Deserialize<'de> for RangeSteps {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        d.deserialize_any(StepsVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the widths of a list of duration texts.
    fn list(texts: &[&str]) -> RangeSteps {
        RangeSteps::List(
            texts
                .iter()
                .map(|text| parse_duration_ms(text).expect("The test states a correct width."))
                .collect(),
        )
    }

    #[test]
    fn the_default_steps_hold_the_eighteen_widths_that_the_owner_chose() {
        let texts: Vec<String> = DEFAULT_RANGE_STEPS
            .iter()
            .map(|width| duration_text(*width))
            .collect();
        assert_eq!(
            texts,
            [
                "1m", "2m", "5m", "10m", "15m", "20m", "30m", "1h", "2h", "4h", "6h", "8h", "12h",
                "1d", "2d", "3d", "5d", "1w"
            ]
        );
        assert_eq!(RangeSteps::Default.widths(), &DEFAULT_RANGE_STEPS[..]);
    }

    #[test]
    fn the_powers_of_two_start_at_one_minute_and_stop_at_the_widest_range() {
        let widths = RangeSteps::PowersOfTwo.widths();
        assert_eq!(widths[0], 60_000);
        for pair in widths.windows(2) {
            assert_eq!(pair[1], pair[0] * 2, "{pair:?}");
        }
        let last = *widths.last().expect("The list holds a width.");
        assert!(last <= MAX_SPAN_MS, "{last}");
        assert!(last * 2 > MAX_SPAN_MS, "{last}");
        // 2 to the power 22 minutes is about 2913 days.
        assert_eq!(widths.len(), 23);
    }

    /// The owner gave these examples: from 3 minutes, the key `-` goes to 5
    /// minutes, and the key `+` goes to 2 minutes.
    #[test]
    fn a_width_between_two_steps_goes_to_the_next_step() {
        let steps = RangeSteps::Default;
        assert_eq!(steps.wider(3 * 60_000), 5 * 60_000);
        assert_eq!(steps.narrower(3 * 60_000), 2 * 60_000);
    }

    #[test]
    fn a_width_at_a_step_goes_to_the_step_beside_it() {
        let steps = RangeSteps::Default;
        for pair in DEFAULT_RANGE_STEPS.windows(2) {
            assert_eq!(steps.wider(pair[0]), pair[1], "{pair:?}");
            assert_eq!(steps.narrower(pair[1]), pair[0], "{pair:?}");
        }
    }

    /// The owner gave these examples: from 14 days, the key `+` goes to 7
    /// days, and from 30 seconds, the key `-` goes to 1 minute.
    #[test]
    fn past_the_ends_the_keys_double_and_halve_the_width() {
        let steps = RangeSteps::Default;
        assert_eq!(steps.wider(7 * DAY_MS), 14 * DAY_MS);
        assert_eq!(steps.wider(14 * DAY_MS), 28 * DAY_MS);
        assert_eq!(steps.narrower(14 * DAY_MS), 7 * DAY_MS);
        assert_eq!(steps.narrower(28 * DAY_MS), 7 * DAY_MS);
        assert_eq!(steps.narrower(60_000), 30_000);
        assert_eq!(steps.narrower(30_000), 15_000);
        assert_eq!(steps.wider(30_000), 60_000);
        assert_eq!(steps.wider(MIN_SPAN_MS), 60_000);
    }

    #[test]
    fn the_powers_of_two_double_and_halve_from_one_minute() {
        let steps = RangeSteps::PowersOfTwo;
        assert_eq!(steps.wider(60_000), 120_000);
        assert_eq!(steps.wider(3 * 60_000), 4 * 60_000);
        assert_eq!(steps.narrower(3 * 60_000), 2 * 60_000);
        assert_eq!(steps.narrower(60_000), 30_000);
        let last = *steps.widths().last().expect("The list holds a width.");
        assert_eq!(steps.wider(last), last * 2);
        assert_eq!(steps.narrower(MAX_SPAN_MS), last);
    }

    #[test]
    fn a_list_of_widths_gives_its_own_steps() {
        let steps = list(&["1m", "5m", "1h"]);
        assert_eq!(steps.wider(60_000), 300_000);
        assert_eq!(steps.wider(300_000), HOUR_MS);
        assert_eq!(steps.wider(HOUR_MS), 2 * HOUR_MS);
        assert_eq!(steps.narrower(HOUR_MS), 300_000);
        assert_eq!(steps.narrower(2 * 60_000), 60_000);
    }

    /// The caller of the two methods states the width, and it can be any
    /// number. No width may panic.
    #[test]
    fn no_width_panics() {
        for steps in [RangeSteps::Default, RangeSteps::PowersOfTwo, list(&["1s"])] {
            for span in [i64::MIN, -1, 0, 1, i64::MAX] {
                let _ = steps.wider(span);
                let _ = steps.narrower(span);
            }
        }
        assert_eq!(RangeSteps::Default.wider(i64::MAX), i64::MAX);
    }

    #[test]
    fn check_accepts_each_name_and_a_correct_list() {
        assert_eq!(RangeSteps::Default.check(), Ok(()));
        assert_eq!(RangeSteps::PowersOfTwo.check(), Ok(()));
        assert_eq!(list(&["1s", "5m", "3650d"]).check(), Ok(()));
        assert_eq!(list(&["90s"]).check(), Ok(()));
    }

    #[test]
    fn check_returns_the_text_of_each_fault_of_a_list() {
        let cases: [(RangeSteps, &str); 6] = [
            (
                RangeSteps::List(Vec::new()),
                "The list holds no width. The list must hold one width or more.",
            ),
            (
                list(&["0s"]),
                "The width 0ms is narrower than 1 second. Each width must be 1 second or more.",
            ),
            (
                list(&["999ms", "1m"]),
                "The width 999ms is narrower than 1 second. Each width must be 1 second or more.",
            ),
            (
                list(&["1m", "3651d"]),
                "The width 3651d is wider than 3650 days. Each width must be 3650 days or less.",
            ),
            (
                list(&["1m", "60m", "1h"]),
                "The width 1h appears two times. Each width must appear one time only.",
            ),
            (
                list(&["5m", "1m"]),
                "The width 1m follows the width 5m. The widths must go from the narrowest to \
                 the widest.",
            ),
        ];
        for (steps, want) in cases {
            assert_eq!(steps.check(), Err(want.to_string()), "{steps:?}");
        }
    }

    #[test]
    fn check_returns_an_error_for_a_negative_width() {
        assert_eq!(
            RangeSteps::List(vec![-60_000]).check(),
            Err(
                "The width -1m is narrower than 1 second. Each width must be 1 second or more."
                    .to_string()
            )
        );
    }

    #[test]
    fn duration_text_writes_the_largest_exact_unit() {
        assert_eq!(duration_text(90_000), "90s");
        assert_eq!(duration_text(HOUR_MS), "1h");
        assert_eq!(duration_text(0), "0ms");
        assert_eq!(duration_text(-1_500), "-1500ms");
    }
}
