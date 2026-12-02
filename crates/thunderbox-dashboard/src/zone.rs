//! The time zone of this machine.
//!
//! A dashboard that states `clock = "local"` writes each time of day in the
//! local time of the machine. This module reads the rules of the zone of the
//! machine, and it gives the offset from Coordinated Universal Time (UTC) at
//! each moment. ADR 0137 in `docs/contributor/adr` records the rules of this
//! module.

use std::ffi::OsStr;
use std::sync::OnceLock;

use thunderbox_core::Timestamp;
use thunderbox_widgets::Zone;
use tz::TimeZone;

/// The time zone of this machine, or the zone that a text names.
///
/// A time zone is the set of rules that gives a place its local time. The
/// rules state each change of the offset from UTC, for example the two changes
/// of each year for daylight saving time. This type gives each moment the
/// offset that the rules state for that moment. A change of the offset
/// therefore reaches the screen while the program runs.
///
/// [`LocalZone::new`] reads the zone of the machine in this order:
///
/// 1. The environment variable `TZ`, when the machine sets it. The variable
///    holds the name of a zone, as in `Europe/Paris`, or the rules themselves,
///    as in `AAA-10BBB,M10.1.0,M4.1.0/3`. A variable that names no zone gives
///    the clock of UTC, as the C library does.
/// 2. The file `/etc/localtime`, which Linux and macOS both hold.
/// 3. The clock of UTC, when the machine holds no such file.
///
/// The type reads the zone one time, at the first moment that a panel asks for
/// an offset. A dashboard that states no local clock therefore reads nothing.
/// A person who gives the machine another zone must start the program again.
///
/// The type calls no function of the C library, and it holds no `unsafe`
/// code. The crate `tz-rs` reads the rules.
///
/// # Examples
///
/// ```
/// use thunderbox_dashboard::LocalZone;
/// use thunderbox_dashboard::widgets::Zone;
///
/// // A zone that nobody uses. It is 10 hours ahead of UTC in its winter, and
/// // 11 hours ahead in its summer, which holds January.
/// let zone = LocalZone::from_tz("AAA-10BBB,M10.1.0,M4.1.0/3").unwrap();
/// // 00:00:00 UTC on 2026-01-15, and 00:00:00 UTC on 2026-07-15.
/// assert_eq!(zone.offset_seconds(1_768_435_200_000), 39_600);
/// assert_eq!(zone.offset_seconds(1_784_073_600_000), 36_000);
/// ```
#[derive(Debug, Default)]
pub struct LocalZone {
    /// The rules of the zone. The value `None` stands for the clock of UTC.
    /// The cell is empty until the first read of the zone of the machine.
    rules: OnceLock<Option<TimeZone>>,
}

impl LocalZone {
    /// Returns the zone of this machine.
    ///
    /// The function reads nothing. The first call of
    /// [`Zone::offset_seconds`] reads the zone.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the zone that a text of the variable `TZ` names.
    ///
    /// The text holds the name of a zone or the rules of a zone, as the
    /// variable `TZ` does. The function reads the file of a named zone from
    /// the machine. It returns `None` for a text that names no zone. A
    /// program can give such a zone to
    /// [`DashboardView::with_zone`](crate::DashboardView::with_zone), to show
    /// the local time of another place.
    pub fn from_tz(text: &str) -> Option<Self> {
        let rules = TimeZone::from_posix_tz(text).ok()?;
        Some(Self {
            rules: OnceLock::from(Some(rules)),
        })
    }
}

impl Zone for LocalZone {
    fn offset_seconds(&self, at: Timestamp) -> i32 {
        let rules = self.rules.get_or_init(|| {
            machine_rules(std::env::var_os("TZ").as_deref(), || TimeZone::local().ok())
        });
        rules
            .as_ref()
            // The rules count in seconds. A moment that the rules cannot hold
            // takes the clock of UTC.
            .and_then(|rules| rules.find_local_time_type(at.div_euclid(1000)).ok())
            .map_or(0, |kind| kind.ut_offset())
    }
}

/// Returns the rules of the zone that the variable `TZ` and the zone file of
/// the machine state.
///
/// The argument `tz` holds the value of the variable, or `None` for a machine
/// that does not set it. The function calls `file` only for such a machine,
/// and `file` reads the zone file. The value `None` stands for the clock of
/// UTC. A variable that names no zone gives that clock, and the function then
/// does not read the zone file. The C library follows the same rule.
fn machine_rules(tz: Option<&OsStr>, file: impl FnOnce() -> Option<TimeZone>) -> Option<TimeZone> {
    match tz {
        Some(text) => text
            .to_str()
            .and_then(|text| TimeZone::from_posix_tz(text).ok()),
        None => file(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A count of milliseconds in one hour.
    const HOUR: i64 = 3_600_000;

    /// The moment 00:00:00 UTC on 2026-01-15, in milliseconds.
    const JANUARY: Timestamp = 1_768_435_200_000;

    /// The moment 00:00:00 UTC on 2026-07-15, in milliseconds.
    const JULY: Timestamp = 1_784_073_600_000;

    /// A text of the variable `TZ` for a zone that nobody uses. The standard
    /// time is 10 hours ahead of UTC. The daylight saving time is 11 hours
    /// ahead. It starts on the first Sunday of October at 02:00, and it ends
    /// on the first Sunday of April at 03:00.
    const TWO_OFFSETS: &str = "AAA-10BBB,M10.1.0,M4.1.0/3";

    /// Returns the zone of a text, which must name a zone.
    fn zone(text: &str) -> LocalZone {
        LocalZone::from_tz(text).unwrap_or_else(|| panic!("The text {text} must name a zone."))
    }

    #[test]
    fn a_text_with_one_offset_gives_that_offset_at_every_moment() {
        for (text, seconds) in [("XXX-11", 39_600), ("XXX3:30", -12_600), ("XXX0", 0)] {
            for at in [JANUARY, JULY, 0, -HOUR] {
                assert_eq!(
                    zone(text).offset_seconds(at),
                    seconds,
                    "The text {text} at the moment {at}."
                );
            }
        }
    }

    #[test]
    fn a_text_with_two_offsets_gives_each_moment_the_offset_of_its_date() {
        let zone = zone(TWO_OFFSETS);
        assert_eq!(
            zone.offset_seconds(JANUARY),
            39_600,
            "January holds the daylight saving time of this zone."
        );
        assert_eq!(
            zone.offset_seconds(JULY),
            36_000,
            "July holds the standard time of this zone."
        );
    }

    /// The daylight saving time of the zone ends on 2026-04-05 at 03:00 local
    /// time. That moment is 16:00:00 UTC on 2026-04-04.
    #[test]
    fn the_offset_changes_at_the_moment_that_the_rule_of_the_zone_states() {
        let zone = zone(TWO_OFFSETS);
        let change: Timestamp = 1_775_318_400_000;
        assert_eq!(zone.offset_seconds(change - 1), 39_600);
        assert_eq!(zone.offset_seconds(change), 36_000);
    }

    #[test]
    fn a_text_that_names_no_zone_gives_no_zone() {
        for text in ["", "No/Such_Zone", "+11:00", "XXX-99"] {
            assert!(
                LocalZone::from_tz(text).is_none(),
                "The text {text:?} names no zone."
            );
        }
    }

    /// The rules count in seconds, and they return an error only for a
    /// moment that lies past the largest timestamp of this project.
    #[test]
    fn the_first_and_the_last_timestamp_take_an_offset_of_the_zone() {
        let zone = zone(TWO_OFFSETS);
        for at in [Timestamp::MIN, Timestamp::MAX] {
            let seconds = zone.offset_seconds(at);
            assert!(
                [36_000, 39_600].contains(&seconds),
                "The moment {at} gave {seconds}, which is not an offset of the zone."
            );
        }
    }

    /// Returns the offset in January of the rules that `machine_rules`
    /// returns. The value `None` stands for the clock of UTC.
    fn january(tz: Option<&str>, file: Option<&str>) -> Option<i32> {
        let file = || file.and_then(|text| TimeZone::from_posix_tz(text).ok());
        machine_rules(tz.map(OsStr::new), file).map(|rules| {
            rules
                .find_local_time_type(JANUARY / 1000)
                .expect("The rules must hold the moment.")
                .ut_offset()
        })
    }

    #[test]
    fn the_variable_tz_wins_over_the_zone_file_of_the_machine() {
        assert_eq!(january(Some("XXX-11"), Some("YYY5")), Some(39_600));
        assert_eq!(january(Some(TWO_OFFSETS), None), Some(39_600));
    }

    #[test]
    fn a_machine_with_no_variable_tz_takes_its_zone_file() {
        assert_eq!(january(None, Some("YYY5")), Some(-18_000));
    }

    #[test]
    fn a_variable_tz_that_names_no_zone_takes_utc_and_not_the_zone_file() {
        assert_eq!(january(Some(""), Some("YYY5")), None);
        assert_eq!(january(Some("No/Such_Zone"), Some("YYY5")), None);
    }

    #[test]
    fn a_machine_with_no_variable_tz_and_no_zone_file_takes_utc() {
        assert_eq!(january(None, None), None);
        let zone = LocalZone {
            rules: OnceLock::from(None),
        };
        assert_eq!(zone.offset_seconds(JANUARY), 0);
    }

    /// The test reads the zone of the machine, and it does not compare the
    /// offset against a number. It checks that the zone keeps the rules.
    #[test]
    fn the_zone_of_the_machine_reads_its_rules_one_time_and_keeps_them() {
        let zone = LocalZone::new();
        assert!(zone.rules.get().is_none(), "A new zone must read nothing.");
        let first = zone.offset_seconds(JANUARY);
        assert!(
            zone.rules.get().is_some(),
            "The first offset must keep the rules, so no later offset reads the machine."
        );
        assert_eq!(zone.offset_seconds(JANUARY), first);
    }

    #[test]
    fn the_zone_of_the_machine_returns_an_offset_that_a_real_zone_can_hold() {
        let zone = LocalZone::new();
        let seconds = zone.offset_seconds(JANUARY);
        assert!(
            (-86_400..=86_400).contains(&seconds),
            "The offset {seconds} is more than one day."
        );
        assert_eq!(
            zone.offset_seconds(JANUARY),
            seconds,
            "The zone must give one moment one offset."
        );
    }
}
