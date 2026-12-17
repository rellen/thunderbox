//! Tests of the rows of the program for a dashboard that states a clock.
//!
//! The title bar and the status row write each time of day on the clock of the
//! dashboard. A local clock names itself by its offset from Coordinated
//! Universal Time (UTC). Each test here gives a zone that it invents, so no
//! test reads the zone of the machine that runs it. ADR 0137 in
//! `docs/contributor/adr` records the rules.

use super::*;
use thunderbox_widgets::{FixedZone, Zone};

/// The moment 14:03:22 UTC on 1970-01-01, in milliseconds.
const NOW: Timestamp = 50_602_000;

/// A count of milliseconds in one hour.
const HOUR: i64 = 3_600_000;

/// A zone that is 11 hours ahead of UTC.
const AHEAD: FixedZone = FixedZone::new(39_600);

/// A zone that is 3 hours and 30 minutes behind UTC.
const BEHIND: FixedZone = FixedZone::new(-12_600);

/// A zone that holds the offset 0.
const ZERO: FixedZone = FixedZone::new(0);

/// The time now of the title bar, on the clock of UTC and on a local clock.
const UTC_CLOCK: &str = "14:03:22 UTC";
const LOCAL_CLOCK: &str = "01:03:22 +11:00";

/// A zone that holds one offset before a moment, and another offset at that
/// moment and after it.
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

/// Returns a range that holds 14:00:00 UTC and 14:02:00 UTC.
fn held_range() -> TimeRange {
    TimeRange {
        from: RelativeTime::Absolute(50_400_000),
        to: RelativeTime::Absolute(50_520_000),
    }
}

/// Returns the window of [`held_range`], at a later present moment.
fn held_window() -> TimeWindow {
    TimeWindow {
        from: 50_400_000,
        to: 50_520_000,
        now: 60_000_000,
    }
}

#[test]
fn the_time_now_of_a_local_clock_names_its_offset_from_utc() {
    assert_eq!(clock_text(NOW, ClockZone::Utc), UTC_CLOCK);
    assert_eq!(clock_text(NOW, ClockZone::Local(&AHEAD)), LOCAL_CLOCK);
    assert_eq!(
        clock_text(NOW, ClockZone::Local(&BEHIND)),
        "10:33:22 -03:30"
    );
    assert_eq!(
        clock_text(NOW, ClockZone::Local(&ZERO)),
        "14:03:22 +00:00",
        "A local clock with no offset must not read as the clock of UTC."
    );
}

#[test]
fn the_time_now_takes_a_new_offset_at_the_moment_of_the_change() {
    let clock = ClockZone::Local(&BACK);
    assert_eq!(clock_text(16 * HOUR - 1000, clock), "02:59:59 +11:00");
    assert_eq!(clock_text(16 * HOUR, clock), "02:00:00 +10:00");
    let before = BarFacts::new(&TimeRange::default(), 16 * HOUR - 1000, clock);
    let after = BarFacts::new(&TimeRange::default(), 16 * HOUR, clock);
    assert_ne!(
        before, after,
        "The change of the offset must draw a frame with no restart."
    );
}

#[test]
fn a_held_range_of_a_local_clock_names_its_two_moments_and_the_offset() {
    let text = |zone: &FixedZone| range_text(&held_range(), NOW, ClockZone::Local(zone));
    assert_eq!(text(&AHEAD), "01:00:00 to 01:02:00 +11:00");
    assert_eq!(text(&BEHIND), "10:30:00 to 10:32:00 -03:30");
    assert_eq!(text(&ZERO), "14:00:00 to 14:02:00 +00:00");
    assert_eq!(
        range_text(&held_range(), NOW, ClockZone::Utc),
        "14:00:00 to 14:02:00 UTC"
    );
}

#[test]
fn a_held_range_that_holds_a_change_of_the_offset_names_both_offsets() {
    let range = TimeRange {
        from: RelativeTime::Absolute(15 * HOUR + 1_800_000),
        to: RelativeTime::Absolute(16 * HOUR + 1_800_000),
    };
    assert_eq!(
        range_text(&range, 20 * HOUR, ClockZone::Local(&BACK)),
        "02:30:00 +11:00 to 02:30:00 +10:00"
    );
}

#[test]
fn a_range_with_one_fixed_end_names_that_end_on_the_local_clock() {
    let clock = ClockZone::Local(&AHEAD);
    let fixed_start = TimeRange {
        from: RelativeTime::Absolute(50_400_000),
        to: RelativeTime::Now,
    };
    assert_eq!(
        range_text(&fixed_start, NOW, clock),
        "01:00:00 +11:00 to now"
    );
    let fixed_end = TimeRange {
        from: RelativeTime::Offset(-300_000),
        to: RelativeTime::Absolute(50_520_000),
    };
    assert_eq!(
        range_text(&fixed_end, NOW, clock),
        "now-5m to 01:02:00 +11:00"
    );
}

#[test]
fn a_range_that_moves_with_the_clock_names_no_time_of_day_on_any_clock() {
    let live = TimeRange {
        from: RelativeTime::Offset(-120_000),
        to: RelativeTime::Now,
    };
    assert_eq!(
        range_text(&live, NOW, ClockZone::Local(&AHEAD)),
        "now-2m to now"
    );
}

#[test]
fn the_facts_of_the_title_bar_hold_the_texts_of_the_local_clock() {
    let facts = BarFacts::new(&held_range(), NOW, ClockZone::Local(&AHEAD));
    assert_eq!(facts.range, "01:00:00 to 01:02:00 +11:00");
    assert_eq!(facts.clock, LOCAL_CLOCK);
    let utc = BarFacts::new(&held_range(), NOW, ClockZone::Utc);
    assert_eq!(utc.range, "14:00:00 to 14:02:00 UTC");
    assert_eq!(utc.clock, UTC_CLOCK);
}

/// Returns each form of the line of the title bar.
fn forms() -> Vec<TitleBarLine> {
    vec![
        TitleBarLine::None,
        TitleBarLine::Space,
        TitleBarLine::Corners,
        TitleBarLine::Square,
        TitleBarLine::Tees,
        TitleBarLine::Vertical,
        TitleBarLine::Text {
            left: "┤ ".to_string(),
            right: " ├".to_string(),
        },
    ]
}

/// Returns the title bar of the tests, with one text of the time now.
fn bar(clock: &str, width: u16, form: &TitleBarLine) -> TitleBar {
    title_bar(
        "thunderbox",
        "now-2m to now",
        "refresh 1000 ms",
        "load 1.52 1.34 1.20",
        clock,
        width,
        form,
    )
}

/// Returns the parts that a row holds, out of the four parts at the left.
fn parts_of(row: &TitleBar) -> Vec<&'static str> {
    [
        "thunderbox",
        "now-2m to now",
        "refresh 1000 ms",
        "load 1.52",
    ]
    .into_iter()
    .filter(|part| row.text.contains(part))
    .collect()
}

#[test]
fn the_title_bar_holds_the_local_time_now_at_the_right_end() {
    let row = bar(LOCAL_CLOCK, 110, &TitleBarLine::None);
    assert!(
        row.text
            .starts_with("thunderbox  now-2m to now  refresh 1000 ms  load 1.52 1.34 1.20  "),
        "{}",
        row.text
    );
    assert!(row.text.ends_with("  01:03:22 +11:00"), "{}", row.text);
    assert_eq!(row.text.chars().count(), 110);
    let lined = bar(LOCAL_CLOCK, 110, &TitleBarLine::Corners);
    assert!(lined.text.ends_with("╮01:03:22 +11:00╭─"), "{}", lined.text);
}

/// The time now of a local clock holds 15 cells, and the time now of UTC holds
/// 12 cells. The row of a local clock is therefore the row of UTC with three
/// cells less for the other parts. No other rule of the width changes.
#[test]
fn the_title_bar_of_a_local_clock_keeps_each_width_rule_with_three_cells_less() {
    for form in forms() {
        for width in 0..=140_u16 {
            let local = bar(LOCAL_CLOCK, width, &form);
            if width < 15 {
                assert_eq!(
                    local.text, "",
                    "The time now does not fit {width} cells. Form {form:?}."
                );
                continue;
            }
            assert_eq!(
                cells(&local.text),
                usize::from(width),
                "The row must fill {width} cells. Form {form:?}."
            );
            assert!(
                local.text.contains(LOCAL_CLOCK),
                "The row must hold the whole time now. {} Form {form:?}.",
                local.text
            );
            let utc = bar(UTC_CLOCK, width - 3, &form);
            assert_eq!(
                parts_of(&local),
                parts_of(&utc),
                "The row of {width} cells must hold the parts that the row of UTC holds at {} cells. Form {form:?}.",
                width - 3
            );
            assert_eq!(
                local.title_chars(),
                utc.title_chars(),
                "Width {width}. Form {form:?}."
            );
        }
    }
}

#[test]
fn the_parts_of_a_local_title_bar_leave_in_the_order_of_the_utc_title_bar() {
    let at = |width| bar(LOCAL_CLOCK, width, &TitleBarLine::None).text;
    // The widths are the widths of the row of UTC, and 3 cells more.
    assert_eq!(
        parts_of(&bar(LOCAL_CLOCK, 80, &TitleBarLine::None)).len(),
        4
    );
    assert!(at(59).starts_with("thunderbox  now-2m to now  refresh 1000 ms  "));
    assert!(
        !at(58).contains("thunderbox"),
        "The title leaves. {}",
        at(58)
    );
    assert!(at(47).starts_with("now-2m to now  refresh 1000 ms"));
    assert!(!at(46).contains("refresh"), "The refresh rate leaves.");
    assert!(at(30).starts_with("now-2m to now"));
    assert_eq!(at(29), format!("{}{LOCAL_CLOCK}", " ".repeat(14)));
    assert_eq!(at(15), LOCAL_CLOCK, "The time now fits at its own width.");
    assert_eq!(at(14), "", "The time now leaves last.");
}

/// Returns the status row of a held window on a clock, at a width.
fn held_row(clock: ClockZone<'_>, errors: usize, width: u16) -> String {
    status_text(
        errors,
        0,
        None,
        None,
        false,
        Some(Behind::Held(held_window(), clock)),
        width,
    )
}

/// The complete sentence of a local clock.
const LOCAL_SENTENCE: &str = "The panels hold 01:00:00 to 01:02:00 +11:00. Press f to follow the clock behind, or 0 to return.";

/// The short form of a local clock.
const LOCAL_SHORT: &str = "Held 01:00:00 to 01:02:00 +11:00. f follows, 0 returns.";

#[test]
fn the_status_row_names_a_held_window_on_the_local_clock() {
    let clock = ClockZone::Local(&AHEAD);
    assert!(
        held_row(clock, 0, 200).starts_with(LOCAL_SENTENCE),
        "{}",
        held_row(clock, 0, 200)
    );
    assert_eq!(
        held_row(ClockZone::Local(&BEHIND), 0, 100),
        "The panels hold 10:30:00 to 10:32:00 -03:30. Press f to follow the clock behind, or 0 to return."
    );
    assert_eq!(
        held_row(ClockZone::Local(&ZERO), 0, 100),
        "The panels hold 14:00:00 to 14:02:00 +00:00. Press f to follow the clock behind, or 0 to return."
    );
}

/// The complete sentence of a local clock is 96 characters wide. The row
/// keeps it at 96 cells, and it takes the short form at 95 cells.
#[test]
fn the_status_row_takes_the_short_local_form_when_the_sentence_does_not_fit() {
    let clock = ClockZone::Local(&AHEAD);
    assert_eq!(LOCAL_SENTENCE.chars().count(), 96);
    assert_eq!(LOCAL_SHORT.chars().count(), 55);
    assert_eq!(held_row(clock, 0, 96), LOCAL_SENTENCE);
    assert_eq!(held_row(clock, 0, 95), LOCAL_SHORT);
    assert_eq!(
        held_row(clock, 0, 40),
        LOCAL_SHORT,
        "The short form stays when it is the last part of the row."
    );
    assert_eq!(
        held_row(ClockZone::Local(&BEHIND), 0, 60),
        "Held 10:30:00 to 10:32:00 -03:30. f follows, 0 returns."
    );
}

/// The sentence of one error is 23 characters wide, and the gap is 4. The
/// short local form therefore needs 82 cells beside it. The row drops the form
/// at 81 cells, as it drops each sentence that does not fit.
#[test]
fn the_status_row_keeps_the_short_local_form_beside_an_error_while_it_fits() {
    let clock = ClockZone::Local(&AHEAD);
    assert_eq!(
        held_row(clock, 1, 82),
        format!("1 panel holds an error.    {LOCAL_SHORT}")
    );
    assert_eq!(held_row(clock, 1, 81), "1 panel holds an error.");
    assert_eq!(
        held_row(ClockZone::Utc, 1, 81),
        "1 panel holds an error.    Held 14:00:00 to 14:02:00. f follows, 0 returns.",
        "The form of UTC is 7 characters shorter, so it stays."
    );
}

#[test]
fn the_status_row_of_utc_keeps_each_text_of_the_held_window() {
    assert_eq!(
        held_row(ClockZone::Utc, 0, 93),
        "The panels hold 14:00:00 to 14:02:00 UTC. Press f to follow the clock behind, or 0 to return."
    );
    assert_eq!(
        held_row(ClockZone::Utc, 0, 92),
        "Held 14:00:00 to 14:02:00. f follows, 0 returns."
    );
}

#[test]
fn the_whole_status_row_holds_the_local_sentence_of_a_held_window() {
    let facts = StatusFacts {
        errors: 0,
        dropped: 0,
        variable: None,
        store: None,
        age: None,
        waits: false,
        behind: behind(&held_range(), Some(held_window()), ClockZone::Local(&AHEAD)),
        row_panel: false,
        full_screen: false,
        groups: false,
        sorts: false,
        menu: false,
        footprint: "",
    };
    assert_eq!(status_row(&facts, 96), LOCAL_SENTENCE);
    assert_eq!(status_row(&facts, 80), LOCAL_SHORT);
}

#[test]
fn a_window_that_follows_the_clock_names_no_time_of_day_on_any_clock() {
    let following = TimeRange {
        from: RelativeTime::Offset(-300_000),
        to: RelativeTime::Offset(-180_000),
    };
    let window = following.window(NOW);
    let text = status_text(
        0,
        0,
        None,
        None,
        false,
        behind(&following, Some(window), ClockZone::Local(&AHEAD)),
        200,
    );
    assert!(
        text.starts_with("The panels show 2 minutes that ended 3 minutes ago."),
        "{text}"
    );
}

/// The footprint of two invented values. It takes 41 cells.
const FOOTPRINT: &str = "thunderbox footprint: cpu  17%  mem  32Mi";

/// The short form of that footprint, which has no label. It takes 19 cells.
const SHORT_FOOTPRINT: &str = "cpu  17%  mem  32Mi";

/// Returns the facts of a status row that names the held window of
/// [`held_window`] on the local clock of [`AHEAD`].
fn local_held(full_screen: bool, footprint: &'static str) -> StatusFacts<'static> {
    StatusFacts {
        errors: 0,
        dropped: 0,
        variable: None,
        store: None,
        age: None,
        waits: false,
        behind: Some(Behind::Held(held_window(), ClockZone::Local(&AHEAD))),
        row_panel: false,
        full_screen,
        groups: false,
        sorts: false,
        menu: false,
        footprint,
    }
}

/// The footprint takes only the room that the status text leaves. The
/// sentence of a local clock holds 96 characters, so the whole footprint needs
/// 139 cells, and the short form needs 117 cells. A row under 96 cells holds
/// the short form of the window, and the short footprint fits beside it.
/// ADR 0127 and ADR 0133 in `docs/contributor/adr` record the rules of the
/// footprint.
#[test]
fn the_footprint_takes_the_room_that_the_local_sentence_of_a_held_window_leaves() {
    let facts = local_held(false, FOOTPRINT);
    assert_eq!(
        status_row(&facts, 139),
        format!("{LOCAL_SENTENCE}  {FOOTPRINT}")
    );
    assert_eq!(
        status_row(&facts, 138),
        format!("{LOCAL_SENTENCE}{}{SHORT_FOOTPRINT}", " ".repeat(23)),
        "The short footprint draws, and the sentence keeps its complete form."
    );
    assert_eq!(
        status_row(&facts, 117),
        format!("{LOCAL_SENTENCE}  {SHORT_FOOTPRINT}")
    );
    assert_eq!(
        status_row(&facts, 116),
        LOCAL_SENTENCE,
        "The footprint leaves, and the sentence keeps its complete form."
    );
    assert_eq!(status_row(&facts, 96), LOCAL_SENTENCE);
    assert_eq!(
        status_row(&facts, 95),
        format!("{LOCAL_SHORT}{}{SHORT_FOOTPRINT}", " ".repeat(21)),
        "The window takes its short form, and the short footprint fits beside it."
    );
    assert_eq!(
        status_row(&facts, 76),
        format!("{LOCAL_SHORT}  {SHORT_FOOTPRINT}")
    );
    assert_eq!(status_row(&facts, 75), LOCAL_SHORT);
}

/// The status text of a local clock takes the form that it takes with no
/// footprint, at each width. The footprint follows it, or the row holds no
/// footprint. No form of the row names a time of UTC.
#[test]
fn the_status_row_of_a_local_held_window_keeps_its_text_beside_the_footprint_at_each_width() {
    for full_screen in [false, true] {
        let facts = local_held(full_screen, FOOTPRINT);
        let alone = local_held(full_screen, "");
        for width in 0..=240_u16 {
            let plain = status_row(&alone, width);
            let row = status_row(&facts, width);
            let rest = row.strip_prefix(plain.as_str()).unwrap_or_else(|| {
                panic!("The footprint changed the status text at {width} cells: {row}")
            });
            let footprint = rest.trim_start_matches(' ');
            assert!(
                [FOOTPRINT, SHORT_FOOTPRINT, ""].contains(&footprint),
                "The row of {width} cells holds a part that is not a footprint: {row}"
            );
            assert!(
                !row.contains("UTC") && !row.contains("14:0"),
                "The row of {width} cells names a time of UTC: {row}"
            );
        }
    }
}

/// On the full screen, the list of the keys starts with the key `Esc`. The
/// sentence of a local held window stands before that list. The list gives
/// way as a whole, and the sentence takes its short form only when it stands
/// alone. The row of the dashboard adds the hint of the key `z` after the
/// list, and the row of the full screen does not. ADR 0139 in
/// `docs/contributor/adr` records the rules of the list.
#[test]
fn the_full_screen_row_names_the_local_held_window_before_the_key_esc() {
    let full = local_held(true, "");
    let whole = format!("{LOCAL_SENTENCE}{GAP}{}", full_screen_keys());
    assert_eq!(cells(&whole), 185);
    assert_eq!(status_row(&full, 185), whole);
    assert_eq!(
        status_row(&full, 184),
        LOCAL_SENTENCE,
        "The list of the keys gives way as a whole."
    );
    assert_eq!(status_row(&full, 95), LOCAL_SHORT);
    assert_eq!(
        status_row(&full, 400),
        whole,
        "The full screen shows no hint of the key z."
    );
    let with_footprint = local_held(true, FOOTPRINT);
    assert_eq!(
        status_row(&with_footprint, 228),
        format!("{whole}  {FOOTPRINT}")
    );
    assert_eq!(
        status_row(&with_footprint, 227),
        format!("{whole}{}{SHORT_FOOTPRINT}", " ".repeat(23))
    );
    let dashboard = local_held(false, "");
    assert_eq!(
        status_row(&dashboard, 194),
        format!("{LOCAL_SENTENCE}{GAP}{KEYS}  {FULL_SCREEN_KEY}")
    );
    assert_eq!(
        status_row(&dashboard, 193),
        format!("{LOCAL_SENTENCE}{GAP}{KEYS}"),
        "The hint of the key z leaves first."
    );
}

/// Returns a range that follows the clock behind. Each end is an offset from
/// the present moment, in milliseconds.
fn following(from_ms: i64, to_ms: i64) -> TimeRange {
    TimeRange {
        from: RelativeTime::Offset(from_ms),
        to: RelativeTime::Offset(to_ms),
    }
}

/// A range that follows the clock behind names each end in the unit of its
/// width, and it names no time of day. Its text is therefore the same on each
/// clock. ADR 0147 in `docs/contributor/adr` records the rule of the unit.
#[test]
fn a_range_that_follows_the_clock_behind_names_the_same_ends_on_each_clock() {
    for (range, text) in [
        (following(-361_544, -121_544), "now-6m to now-2m"),
        (following(-360_400, -270_400), "now-360s to now-270s"),
        (following(-361_200_000, -231_600_000), "now-100h to now-64h"),
        (following(-260_000, -20_000), "now-4m to now-20s"),
    ] {
        assert_eq!(range_text(&range, NOW, ClockZone::Utc), text);
        for zone in [&AHEAD, &BEHIND, &ZERO] {
            assert_eq!(
                range_text(&range, NOW, ClockZone::Local(zone)),
                text,
                "The zone {zone:?} must not change the text of a range that follows the clock behind."
            );
        }
        assert_eq!(range_text(&range, NOW, ClockZone::Local(&BACK)), text);
    }
}

/// The key `f` makes a held range follow the clock behind, and the title bar
/// then names each end in the unit of the width. The key `f` holds that range
/// again, and the title bar then names the two moments on the local clock.
#[test]
fn the_key_f_takes_a_local_held_range_to_the_unit_of_its_width_and_back() {
    let clock = ClockZone::Local(&AHEAD);
    let declared = TimeRange::default();
    assert_eq!(
        range_text(&held_range(), NOW, clock),
        "01:00:00 to 01:02:00 +11:00"
    );
    let moving = time_key(
        Key::Char('f'),
        &held_range(),
        &declared,
        &thunderbox_core::RangeSteps::Default,
        NOW,
    )
    .expect("The key f must make the held range follow the clock.");
    assert_eq!(
        range_text(&moving, NOW, clock),
        "now-3m to now-1m",
        "The width is 2 minutes, and the ends are 202 and 82 seconds behind the present moment."
    );
    let held = time_key(
        Key::Char('f'),
        &moving,
        &declared,
        &thunderbox_core::RangeSteps::Default,
        NOW,
    )
    .expect("The key f must hold the range that follows the clock.");
    assert_eq!(
        range_text(&held, NOW, clock),
        "01:00:00 to 01:02:00 +11:00",
        "The held range names its moments on the local clock again."
    );
}
