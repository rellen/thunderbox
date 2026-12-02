//! The clock that writes each time of day.
//!
//! A panel writes a time of day in Coordinated Universal Time (UTC), or in the
//! local time of a time zone. A time zone is the set of rules that gives a
//! place its local time. ADR 0137 in `docs/contributor/adr` records the rules
//! of this module.

use std::fmt;

use thunderbox_core::{TimeWindow, Timestamp};

use crate::{format_clock, format_time};

/// The offset of a time zone from UTC at each moment.
///
/// The offset is the difference between the local time of the zone and UTC.
/// Many zones change the offset two times each year, for daylight saving time.
/// The offset therefore belongs to a moment, and it does not belong to the
/// zone. A panel asks for the offset of each moment that it writes.
///
/// This crate reads no zone of a machine. The crate `thunderbox-dashboard`
/// holds a type that does. A program can also give a type of its own.
///
/// A zone must be `Send` and `Sync`. A panel borrows the zone, so a panel
/// that holds a clock stays `Send` and `Sync`. Each panel held both traits
/// before it took a clock.
///
/// # Examples
///
/// ```
/// use thunderbox_core::Timestamp;
/// use thunderbox_widgets::{ClockZone, Zone};
///
/// /// A zone that moves its clock back by one hour at one moment.
/// #[derive(Debug)]
/// struct Change;
///
/// impl Zone for Change {
///     fn offset_seconds(&self, at: Timestamp) -> i32 {
///         if at < 7_200_000 { 39_600 } else { 36_000 }
///     }
/// }
///
/// let clock = ClockZone::Local(&Change);
/// assert_eq!(clock.named(3_600_000, 0), "12:00:00 +11:00");
/// assert_eq!(clock.named(7_200_000, 0), "12:00:00 +10:00");
/// ```
pub trait Zone: fmt::Debug + Send + Sync {
    /// Returns the offset from UTC at one moment, in seconds.
    ///
    /// The moment is a count of milliseconds since the Unix epoch. A zone
    /// whose clock is ahead of UTC returns a number above 0.
    fn offset_seconds(&self, at: Timestamp) -> i32;
}

/// A zone that holds one offset at every moment.
///
/// A test uses this type, so that no test depends on the zone of the machine
/// that runs it.
///
/// # Examples
///
/// ```
/// use thunderbox_widgets::{ClockZone, FixedZone};
/// let zone = FixedZone::new(-12_600);
/// assert_eq!(ClockZone::Local(&zone).named(0, 0), "20:30:00 -03:30");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedZone {
    /// The offset from UTC, in seconds.
    seconds: i32,
}

impl FixedZone {
    /// Returns the zone of one offset from UTC, in seconds.
    ///
    /// A zone whose clock is ahead of UTC takes a number above 0.
    pub const fn new(seconds: i32) -> Self {
        Self { seconds }
    }
}

impl Zone for FixedZone {
    fn offset_seconds(&self, _at: Timestamp) -> i32 {
        self.seconds
    }
}

/// The clock that a panel writes each time of day on.
///
/// The default is [`ClockZone::Utc`]. Each panel that writes a time of day
/// holds a method `clock` that takes this value. A program gives one value to
/// every panel and to its own rows, so one screen never shows two clocks.
#[derive(Debug, Clone, Copy, Default)]
pub enum ClockZone<'a> {
    /// Each time of day is a time of UTC.
    #[default]
    Utc,
    /// Each time of day is a local time of this zone.
    Local(&'a dyn Zone),
}

impl ClockZone<'_> {
    /// Returns the offset of this clock from UTC at one moment, in seconds.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_widgets::{ClockZone, FixedZone};
    /// assert_eq!(ClockZone::Utc.offset_seconds(0), 0);
    /// assert_eq!(ClockZone::Local(&FixedZone::new(39_600)).offset_seconds(0), 39_600);
    /// ```
    pub fn offset_seconds(self, at: Timestamp) -> i32 {
        match self {
            Self::Utc => 0,
            Self::Local(zone) => zone.offset_seconds(at),
        }
    }

    /// Returns the moment that reads on a clock of UTC as `at` reads on this
    /// clock.
    fn shifted(self, at: Timestamp) -> Timestamp {
        at.saturating_add(i64::from(self.offset_seconds(at)).saturating_mul(1000))
    }

    /// Returns the text of a moment, as a time of day on this clock.
    ///
    /// The text holds the form `HH:MM:SS`, as [`format_time`] writes it.
    pub fn time(self, t: Timestamp) -> String {
        format_time(self.shifted(t))
    }

    /// Returns the text of a moment on this clock, for a label of an axis of
    /// time.
    ///
    /// The `span_ms` argument holds the width of the axis in milliseconds.
    /// [`format_clock`] states the two forms of the text.
    pub fn label(self, t: Timestamp, span_ms: i64) -> String {
        format_clock(self.shifted(t), span_ms)
    }

    /// Returns the name of this clock at one moment.
    ///
    /// The clock of UTC returns `UTC`. A local clock returns its offset from
    /// UTC at that moment, in the form `+11:00` or `-03:30`. A local clock
    /// with an offset of 0 returns `+00:00`, so a reader sees the difference
    /// from the clock of UTC. An offset that is not a whole number of minutes also
    /// writes its seconds, as in `+10:04:52`.
    pub fn name(self, at: Timestamp) -> String {
        match self {
            Self::Utc => "UTC".to_string(),
            Self::Local(zone) => offset_text(zone.offset_seconds(at)),
        }
    }

    /// Returns the text of a moment on this clock, with the name of the
    /// clock.
    ///
    /// The texts `14:03:22 UTC` and `01:03:22 +11:00` are examples. The
    /// `span_ms` argument selects the form of the time, as for
    /// [`ClockZone::label`].
    pub fn named(self, t: Timestamp, span_ms: i64) -> String {
        format!("{} {}", self.label(t, span_ms), self.name(t))
    }

    /// Returns the text of the two ends of a window on this clock, with the
    /// name of the clock.
    ///
    /// The text names the clock one time, after the second end, as in
    /// `14:00:00 to 14:02:00 UTC`. A local clock can hold a different offset
    /// at each end. Each end then names its own offset, as in
    /// `02:30:00 +11:00 to 02:30:00 +10:00`.
    pub fn ends(self, window: TimeWindow) -> String {
        let span = window.span_ms();
        let (from, to) = (self.label(window.from, span), self.label(window.to, span));
        let (first, last) = (self.name(window.from), self.name(window.to));
        if first == last {
            format!("{from} to {to} {last}")
        } else {
            format!("{from} {first} to {to} {last}")
        }
    }

    /// Returns the sentence that describes a window that stands still, on
    /// this clock.
    ///
    /// [`crate::format_held_window`] states the rules of the sentence, and it
    /// writes the sentence on the clock of UTC.
    pub fn held_window(self, window: TimeWindow) -> String {
        format!(
            "The panels hold {}. Press f to follow the clock behind, or 0 to return.",
            self.ends(window)
        )
    }

    /// Returns the short form of the sentence of [`ClockZone::held_window`].
    ///
    /// The clock of UTC writes no name in the short form. A local clock
    /// writes its offset, so a reader sees which clock the form shows.
    /// `CLAUDE.md` lists both forms in section 1.5.
    pub fn held_window_short(self, window: TimeWindow) -> String {
        let ends = match self {
            Self::Utc => {
                let span = window.span_ms();
                format!(
                    "{} to {}",
                    self.label(window.from, span),
                    self.label(window.to, span)
                )
            }
            Self::Local(_) => self.ends(window),
        };
        format!("Held {ends}. f follows, 0 returns.")
    }
}

/// Returns the text of an offset from UTC, as in `+11:00`.
fn offset_text(seconds: i32) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let size = seconds.unsigned_abs();
    let (hours, minutes, rest) = (size / 3600, (size / 60) % 60, size % 60);
    if rest == 0 {
        format!("{sign}{hours:02}:{minutes:02}")
    } else {
        format!("{sign}{hours:02}:{minutes:02}:{rest:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{format_held_window, format_held_window_short};

    /// A count of milliseconds in one hour.
    const HOUR: i64 = 3_600_000;

    /// The moment 14:03:22 UTC on 1970-01-01, in milliseconds.
    const NOW: Timestamp = 14 * HOUR + 3 * 60_000 + 22_000;

    /// A zone that is 11 hours ahead of UTC.
    const AHEAD: FixedZone = FixedZone::new(39_600);

    /// A zone that is 3 hours and 30 minutes behind UTC.
    const BEHIND: FixedZone = FixedZone::new(-12_600);

    /// A zone that holds the offset 0.
    const ZERO: FixedZone = FixedZone::new(0);

    /// A zone that holds one offset before a moment, and another offset at
    /// that moment and after it.
    #[derive(Debug)]
    struct Change {
        /// The moment of the change.
        at: Timestamp,
        /// The offset before the change, in seconds.
        before: i32,
        /// The offset at the change and after it, in seconds.
        after: i32,
    }

    impl Zone for Change {
        fn offset_seconds(&self, at: Timestamp) -> i32 {
            if at < self.at {
                self.before
            } else {
                self.after
            }
        }
    }

    /// The zone moves its clock back from 03:00 to 02:00 at 16:00 UTC.
    const BACK: Change = Change {
        at: 16 * HOUR,
        before: 39_600,
        after: 36_000,
    };

    /// Returns a window of two minutes that starts at 14:00:00 UTC.
    fn window() -> TimeWindow {
        TimeWindow {
            from: 14 * HOUR,
            to: 14 * HOUR + 120_000,
            now: 20 * HOUR,
        }
    }

    #[test]
    fn the_clock_of_utc_writes_each_text_as_the_functions_of_utc_do() {
        let clock = ClockZone::Utc;
        for t in [0, NOW, -1000, 86_399_000, 1_709_209_845_000] {
            assert_eq!(clock.time(t), format_time(t), "The moment {t}.");
            for span in [0, 60_000, 172_800_000] {
                assert_eq!(clock.label(t, span), format_clock(t, span), "{t} {span}");
            }
            assert_eq!(clock.name(t), "UTC", "The moment {t}.");
            assert_eq!(clock.offset_seconds(t), 0, "The moment {t}.");
        }
        assert_eq!(clock.named(NOW, 0), "14:03:22 UTC");
        assert_eq!(clock.ends(window()), "14:00:00 to 14:02:00 UTC");
        assert_eq!(clock.held_window(window()), format_held_window(window()));
        assert_eq!(
            clock.held_window_short(window()),
            format_held_window_short(window())
        );
        assert_eq!(
            clock.held_window_short(window()),
            "Held 14:00:00 to 14:02:00. f follows, 0 returns."
        );
    }

    #[test]
    fn the_default_clock_is_the_clock_of_utc() {
        assert!(matches!(ClockZone::default(), ClockZone::Utc));
    }

    #[test]
    fn a_local_clock_adds_the_offset_of_the_zone_to_the_time_of_day() {
        assert_eq!(ClockZone::Local(&AHEAD).time(NOW), "01:03:22");
        assert_eq!(ClockZone::Local(&BEHIND).time(NOW), "10:33:22");
        assert_eq!(ClockZone::Local(&ZERO).time(NOW), "14:03:22");
        assert_eq!(ClockZone::Local(&AHEAD).offset_seconds(NOW), 39_600);
        assert_eq!(ClockZone::Local(&BEHIND).offset_seconds(NOW), -12_600);
    }

    #[test]
    fn a_local_clock_writes_the_local_date_for_a_span_of_one_day_or_more() {
        let two_days = 172_800_000;
        // 14:03 UTC on 1 January is 01:03 on 2 January, 11 hours ahead.
        assert_eq!(ClockZone::Local(&AHEAD).label(NOW, two_days), "01-02 01:03");
        // 02:00 UTC on 1 January is 22:30 on 31 December, 3.5 hours behind.
        assert_eq!(
            ClockZone::Local(&BEHIND).label(2 * HOUR, two_days),
            "12-31 22:30"
        );
        assert_eq!(ClockZone::Local(&ZERO).label(NOW, two_days), "01-01 14:03");
    }

    #[test]
    fn a_local_clock_names_itself_by_its_offset_from_utc() {
        assert_eq!(ClockZone::Local(&AHEAD).name(NOW), "+11:00");
        assert_eq!(ClockZone::Local(&BEHIND).name(NOW), "-03:30");
        assert_eq!(
            ClockZone::Local(&ZERO).name(NOW),
            "+00:00",
            "A local clock with no offset must not read as the clock of UTC."
        );
        assert_eq!(ClockZone::Local(&AHEAD).named(NOW, 0), "01:03:22 +11:00");
        assert_eq!(ClockZone::Local(&BEHIND).named(NOW, 0), "10:33:22 -03:30");
        assert_eq!(ClockZone::Local(&ZERO).named(NOW, 0), "14:03:22 +00:00");
    }

    #[test]
    fn an_offset_that_is_not_a_whole_number_of_minutes_writes_its_seconds() {
        assert_eq!(offset_text(36_292), "+10:04:52");
        assert_eq!(offset_text(-36_292), "-10:04:52");
        assert_eq!(offset_text(-60), "-00:01");
        assert_eq!(offset_text(0), "+00:00");
    }

    #[test]
    fn each_moment_takes_the_offset_of_its_own_date() {
        let clock = ClockZone::Local(&BACK);
        // One second before the change, the clock reads 02:59:59 with the
        // first offset. At the change, it reads 02:00:00 with the second.
        assert_eq!(clock.named(16 * HOUR - 1000, 0), "02:59:59 +11:00");
        assert_eq!(clock.named(16 * HOUR, 0), "02:00:00 +10:00");
        assert_eq!(clock.time(16 * HOUR + 1000), "02:00:01");
    }

    #[test]
    fn the_ends_of_a_window_name_one_offset_one_time() {
        assert_eq!(
            ClockZone::Local(&AHEAD).ends(window()),
            "01:00:00 to 01:02:00 +11:00"
        );
        assert_eq!(
            ClockZone::Local(&BEHIND).ends(window()),
            "10:30:00 to 10:32:00 -03:30"
        );
        assert_eq!(
            ClockZone::Local(&ZERO).ends(window()),
            "14:00:00 to 14:02:00 +00:00"
        );
    }

    #[test]
    fn the_ends_of_a_window_that_holds_a_change_of_the_offset_name_both_offsets() {
        let across = TimeWindow {
            from: 15 * HOUR + 30 * 60_000,
            to: 16 * HOUR + 30 * 60_000,
            now: 20 * HOUR,
        };
        assert_eq!(
            ClockZone::Local(&BACK).ends(across),
            "02:30:00 +11:00 to 02:30:00 +10:00",
            "The two ends read the same time of day, so each must name its offset."
        );
    }

    #[test]
    fn the_held_sentence_of_a_local_clock_names_the_offset() {
        assert_eq!(
            ClockZone::Local(&AHEAD).held_window(window()),
            "The panels hold 01:00:00 to 01:02:00 +11:00. Press f to follow the clock behind, or 0 to return."
        );
        assert_eq!(
            ClockZone::Local(&BEHIND).held_window(window()),
            "The panels hold 10:30:00 to 10:32:00 -03:30. Press f to follow the clock behind, or 0 to return."
        );
        assert_eq!(
            ClockZone::Local(&ZERO).held_window(window()),
            "The panels hold 14:00:00 to 14:02:00 +00:00. Press f to follow the clock behind, or 0 to return."
        );
    }

    #[test]
    fn the_short_held_form_of_a_local_clock_names_the_offset() {
        assert_eq!(
            ClockZone::Local(&AHEAD).held_window_short(window()),
            "Held 01:00:00 to 01:02:00 +11:00. f follows, 0 returns."
        );
        assert_eq!(
            ClockZone::Local(&BEHIND).held_window_short(window()),
            "Held 10:30:00 to 10:32:00 -03:30. f follows, 0 returns."
        );
        assert_eq!(
            ClockZone::Local(&ZERO).held_window_short(window()),
            "Held 14:00:00 to 14:02:00 +00:00. f follows, 0 returns."
        );
    }

    #[test]
    fn the_held_sentence_of_a_local_clock_writes_the_local_date_for_two_days() {
        let two_days = TimeWindow {
            from: 14 * HOUR,
            to: 14 * HOUR + 172_800_000,
            now: 400_000_000,
        };
        assert_eq!(
            ClockZone::Local(&AHEAD).held_window(two_days),
            "The panels hold 01-02 01:00 to 01-04 01:00 +11:00. Press f to follow the clock behind, or 0 to return."
        );
    }

    #[test]
    fn a_local_clock_does_not_panic_for_the_limits_of_the_number() {
        /// A zone that returns the largest offset that the type holds.
        #[derive(Debug)]
        struct Far(i32);
        impl Zone for Far {
            fn offset_seconds(&self, _at: Timestamp) -> i32 {
                self.0
            }
        }
        for zone in [Far(i32::MAX), Far(i32::MIN), Far(39_600)] {
            let clock = ClockZone::Local(&zone);
            for t in [Timestamp::MIN, -1, 0, Timestamp::MAX] {
                assert_eq!(clock.time(t).len(), 8, "The moment {t}.");
                let _ = clock.named(t, 172_800_000);
                let _ = clock.held_window(TimeWindow {
                    from: t,
                    to: t,
                    now: t,
                });
            }
        }
    }
}
