//! The properties of the time range and of the text of a duration.
//!
//! A property is a rule that must hold for each input of a kind. ADR 0230 in
//! `docs/contributor/adr` records the rules for the seed and for a failure. ADR
//! 0239 in `docs/contributor/adr` records the properties of this file.
//!
//! The properties calculate each moment in an `i128`, which holds the sum of any
//! two moments. No result of the code can therefore hide an overflow.

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::{RngSeed, contextualize_config};

use super::*;

/// Returns the settings of each property.
///
/// The seed is fixed, so one commit always tests the same inputs. A failure
/// writes no file. The variables `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
/// replace the count and the seed.
fn settings() -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases: 1024,
        rng_seed: RngSeed::Fixed(230),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

/// The units that `docs/user/reference/time-ranges.md` lists, with the length of
/// each one in milliseconds.
const LENGTHS: [(&str, i128); 6] = [
    ("ms", 1),
    ("s", 1_000),
    ("m", 60 * 1_000),
    ("h", 60 * 60 * 1_000),
    ("d", 24 * 60 * 60 * 1_000),
    ("w", 7 * 24 * 60 * 60 * 1_000),
];

/// Returns any number of milliseconds. Many of the numbers are close to zero or
/// to a limit of the number.
fn any_ms() -> impl Strategy<Value = i64> {
    prop_oneof![
        3 => any::<i64>(),
        1 => -2..=2_i64,
        2 => -5_000..5_000_i64,
        1 => (0..5_000_i64).prop_map(|n| i64::MIN + n),
        1 => (0..5_000_i64).prop_map(|n| i64::MAX - n),
        2 => -2 * MAX_SPAN_MS..2 * MAX_SPAN_MS,
    ]
}

/// Returns any point in time.
fn any_point() -> impl Strategy<Value = RelativeTime> {
    prop_oneof![
        1 => Just(RelativeTime::Now),
        3 => any_ms().prop_map(RelativeTime::Offset),
        3 => any_ms().prop_map(RelativeTime::Absolute),
    ]
}

/// Returns any range. [`TimeRange::validate`] does not accept each one.
fn any_range() -> impl Strategy<Value = TimeRange> {
    (any_point(), any_point()).prop_map(|(from, to)| TimeRange { from, to })
}

/// Returns a present moment. Most of the moments are of this century.
fn any_now() -> impl Strategy<Value = Timestamp> {
    prop_oneof![3 => 946_684_800_000..4_102_444_800_000_i64, 2 => any_ms()]
}

/// Returns a width between the two limits. Some widths are a limit.
fn any_width() -> impl Strategy<Value = i64> {
    prop_oneof![
        4 => MIN_SPAN_MS..=MAX_SPAN_MS,
        4 => MIN_SPAN_MS..=MS_PER_DAY,
        1 => select(vec![MIN_SPAN_MS, MAX_SPAN_MS]),
    ]
}

/// Returns the length of a move, which is 1 or more.
fn any_move() -> impl Strategy<Value = i64> {
    prop_oneof![
        4 => 1..=MS_PER_DAY,
        3 => 1..=MAX_SPAN_MS,
        1 => 1..=i64::MAX,
    ]
}

/// A range that [`TimeRange::validate`] accepts at the moment `now`.
#[derive(Debug, Clone)]
struct Valid {
    range: TimeRange,
    now: Timestamp,
}

/// Returns a range that [`TimeRange::validate`] accepts.
///
/// The window can end before the present moment, at it, or after it. Each end
/// can follow the clock or be a fixed moment. The range can state its later end
/// first.
fn any_valid() -> impl Strategy<Value = Valid> {
    let distance = prop_oneof![
        2 => Just(0),
        4 => -MS_PER_DAY..MS_PER_DAY,
        2 => -2 * MAX_SPAN_MS..2 * MAX_SPAN_MS,
        1 => any_ms(),
    ];
    let kinds = prop_oneof![3 => Just([true; 2]), 3 => Just([false; 2]), 2 => any::<[bool; 2]>()];
    (any_now(), distance, any_width(), kinds, any::<[bool; 2]>()).prop_map(
        |(now, distance, width, [from_follows, to_follows], [reversed, word])| {
            let end = now.saturating_add(distance).max(i64::MIN + width);
            let point = |moment: Timestamp, follows: bool| match moment.checked_sub(now) {
                Some(0) if follows && word => RelativeTime::Now,
                Some(offset) if follows => RelativeTime::Offset(offset),
                _ => RelativeTime::Absolute(moment),
            };
            let from = point(end - width, from_follows);
            let to = point(end, to_follows);
            let range = if reversed {
                TimeRange { from: to, to: from }
            } else {
                TimeRange { from, to }
            };
            Valid { range, now }
        },
    )
}

/// Returns the moment of a point, with no limit of the number.
fn exact(point: RelativeTime, now: Timestamp) -> i128 {
    match point {
        RelativeTime::Now => now.into(),
        RelativeTime::Offset(offset) => i128::from(now) + i128::from(offset),
        RelativeTime::Absolute(moment) => moment.into(),
    }
}

/// Returns the earlier moment and the later moment of a range, with no limit of
/// the number.
fn ends(range: &TimeRange, now: Timestamp) -> (i128, i128) {
    let (from, to) = (exact(range.from, now), exact(range.to, now));
    (from.min(to), from.max(to))
}

/// Returns a moment as a fixed point, or `None` when the number does not hold
/// the moment.
fn fixed(moment: i128) -> Option<RelativeTime> {
    i64::try_from(moment).ok().map(RelativeTime::Absolute)
}

/// Returns the range of two fixed moments, or `None` when the number does not
/// hold a moment.
fn held((from, to): (i128, i128)) -> Option<TimeRange> {
    Some(TimeRange {
        from: fixed(from)?,
        to: fixed(to)?,
    })
}

/// Returns the live range of a width, or `None` when the number does not hold
/// its start.
fn live(width: i128, now: Timestamp) -> Option<TimeRange> {
    fixed(i128::from(now) - width)?;
    Some(TimeRange {
        from: RelativeTime::Offset(i64::try_from(-width).ok()?),
        to: RelativeTime::Now,
    })
}

/// Returns a moment at the limit of the number in place of a moment past it.
fn limited(moment: i128) -> i64 {
    moment.clamp(i64::MIN.into(), i64::MAX.into()) as i64
}

/// One operation on a range, or one step of the clock.
#[derive(Debug, Clone)]
enum Step {
    /// The method `moved`, which keeps the mode of the range.
    Move(i64),
    /// The method `panned`.
    Pan(i64),
    /// The method `with_span_ms`.
    Width(i64),
    /// The method `to_absolute`.
    Hold,
    /// The method `following`.
    Follow,
    /// The present moment becomes later by this count of milliseconds.
    Clock(i64),
}

/// Returns any step.
fn any_step() -> impl Strategy<Value = Step> {
    let signed = || (any_move(), any::<bool>()).prop_map(|(by, back)| if back { -by } else { by });
    prop_oneof![
        2 => signed().prop_map(Step::Move),
        4 => signed().prop_map(Step::Pan),
        2 => prop_oneof![any_width(), any_ms()].prop_map(Step::Width),
        1 => Just(Step::Hold),
        2 => Just(Step::Follow),
        3 => (0..=MS_PER_DAY).prop_map(Step::Clock),
    ]
}

proptest! {
    #![proptest_config(settings())]

    /// The comments of `TimeRange::window`, `RelativeTime::resolve`, and
    /// `TimeWindow::span_ms` state these rules.
    #[test]
    fn a_window_holds_its_ends_in_order_and_keeps_them_at_the_limit_of_the_number(
        range in any_range(),
        now in any_now(),
    ) {
        let (from, to) = ends(&range, now);
        let (from, to) = (limited(from), limited(to));
        prop_assert_eq!(range.window(now), TimeWindow { from, to, now });
        prop_assert_eq!(range.resolve(now), (from, to));
        let width = limited((i128::from(to) - i128::from(from)).max(1));
        prop_assert_eq!(range.span_ms(now), width);
    }

    /// ADR 0074 in `docs/contributor/adr` records the three errors.
    #[test]
    fn validate_accepts_a_range_only_when_its_ends_fit_and_its_width_is_inside_the_limits(
        range in any_range(),
        valid in any_valid(),
        change in -2..=2_i64,
    ) {
        let Valid { range: near, now } = valid;
        prop_assert!(near.validate(now).is_ok(), "{near:?}");
        // The range `near` can be at a limit of the width. This change then
        // moves the width to the other side of that limit.
        let near = TimeRange { from: near.from.moved(change), to: near.to };
        for range in [range, near] {
            let (from, to) = ends(&range, now);
            let fault = if fixed(exact(range.from, now)).is_none() {
                Some("holds a `from` field")
            } else if fixed(exact(range.to, now)).is_none() {
                Some("holds a `to` field")
            } else if to - from > i128::from(MAX_SPAN_MS) {
                Some("wider than 3650 days")
            } else if to - from < i128::from(MIN_SPAN_MS) {
                Some("narrower than 1000 milliseconds")
            } else {
                None
            };
            match (range.validate(now), fault) {
                (Ok(()), None) => {}
                (Err(error), Some(words)) => {
                    let text = error.to_string();
                    prop_assert!(text.contains(words), "{text} {words}");
                }
                (result, _) => prop_assert!(false, "{range:?} {result:?} {fault:?}"),
            }
        }
    }

    /// The comment of `TimeRange::panned` states that a move back always holds
    /// the window. ADR 0076 in `docs/contributor/adr` records the rule for the
    /// limit of the number.
    #[test]
    fn a_move_back_holds_the_window_and_keeps_the_width(valid in any_valid(), by in any_move()) {
        let Valid { range, now } = valid;
        let (from, to) = ends(&range, now);
        let by_exact = i128::from(by);
        let expected = held((from - by_exact, to - by_exact)).unwrap_or_else(|| range.clone());
        prop_assert_eq!(range.panned(now, -by), expected);
    }

    /// The comment of `TimeRange::panned` states the two conditions of the live
    /// range, and ADR 0035 and ADR 0076 in `docs/contributor/adr` record them.
    #[test]
    fn a_move_forward_holds_the_window_until_it_is_less_than_one_move_before_the_present(
        valid in any_valid(),
        by in any_move(),
        close in any::<bool>(),
        near in -1..=1_i64,
    ) {
        let Valid { range, now } = valid;
        let (from, to) = ends(&range, now);
        // This length stops the window about one move before the present moment.
        let half = (i128::from(now) - to) / 2 + i128::from(near);
        let by = match i64::try_from(half) {
            Ok(half) if close && half > 0 => half,
            _ => by,
        };
        let by_exact = i128::from(by);
        let moved = held((from + by_exact, to + by_exact));
        let distance = i128::from(now) - (to + by_exact);
        let expected = match moved {
            Some(_) if distance < by_exact => live(to - from, now),
            moved => moved,
        };
        prop_assert_eq!(range.panned(now, by), expected.unwrap_or_else(|| range.clone()));
    }

    /// The comment of `TimeRange::panned` states that a move back and then a
    /// move forward return to the present moment.
    #[test]
    fn a_move_and_its_opposite_return_the_same_window(valid in any_valid(), by in any_move()) {
        let Valid { range, now } = valid;
        let (_, to) = range.resolve(now);
        let back = range.panned(now, -by);
        // A move forward takes two windows to the present moment, and not to
        // their place. The first ends after the present moment. The second ends
        // less than one move before it.
        let returns = to == now || i128::from(now) - i128::from(to) >= i128::from(by);
        if back != range && returns {
            prop_assert_eq!(back.panned(now, by).resolve(now), range.resolve(now));
        }
        let ahead = range.panned(now, by);
        if ahead != range && !ahead.moves_with_the_clock() {
            prop_assert_eq!(ahead.panned(now, -by).resolve(now), range.resolve(now));
        }
    }

    /// The comment of `RelativeTime::moved` states these rules.
    #[test]
    fn moved_keeps_the_kind_of_a_point_and_keeps_the_value_at_the_limit_of_the_number(
        point in any_point(),
        by in any_ms(),
        now in any_now(),
    ) {
        let moved = point.moved(by);
        prop_assert_eq!(moved.moves_with_the_clock(), point.moves_with_the_clock());
        let start = if point.moves_with_the_clock() { now } else { 0 };
        let value = exact(point, now) - i128::from(start) + i128::from(by);
        prop_assert_eq!(exact(moved, now) - i128::from(start), i128::from(limited(value)));
        if i64::try_from(value).is_ok() && by != i64::MIN {
            prop_assert_eq!(exact(moved.moved(-by), now), exact(point, now));
        }
        prop_assert_eq!(point.moved(0), point);
    }

    /// The comment of `TimeRange::with_span_ms` states these rules, and ADR 0076
    /// in `docs/contributor/adr` records the rule for the limit of the number.
    #[test]
    fn a_change_of_the_width_keeps_the_later_end_and_its_kind(
        valid in any_valid(),
        asked in prop_oneof![any_width(), any_ms()],
    ) {
        let Valid { range, now } = valid;
        let (from, to) = ends(&range, now);
        let later = if exact(range.to, now) == to { range.to } else { range.from };
        let width = asked.clamp(1_000, 3_650 * 24 * 60 * 60 * 1_000);
        let changed = range.with_span_ms(now, asked);
        if fixed(to - i128::from(width)).is_none() {
            prop_assert_eq!(changed, range);
            return Ok(());
        }
        // An offset can pass the limit of the number while its moment does not.
        // The range then also stays as it was.
        let offset = to - i128::from(width) - i128::from(now);
        if later.moves_with_the_clock() && i64::try_from(offset).is_err() {
            prop_assert_eq!(changed, range);
            return Ok(());
        }
        prop_assert_eq!(changed.to, later);
        prop_assert_eq!(changed.from.moves_with_the_clock(), later.moves_with_the_clock());
        prop_assert_eq!(ends(&changed, now), (to - i128::from(width), to));
        prop_assert!(changed.validate(now).is_ok());
        // The opposite change returns the first window, except at the limit of the
        // number. The range then stays as it was.
        let first = changed.with_span_ms(now, (to - from) as i64);
        if first != changed {
            prop_assert_eq!(ends(&first, now), (from, to));
        }
    }

    /// The comments of `TimeRange::to_absolute` and of
    /// `TimeRange::moves_with_the_clock` state these rules.
    #[test]
    fn a_held_window_is_the_same_window_at_each_moment(
        range in any_range(),
        now in any_now(),
        other in any_now(),
    ) {
        let hold = range.to_absolute(now);
        prop_assert!(!hold.moves_with_the_clock());
        prop_assert!(!hold.ends_at_the_present());
        prop_assert_eq!(hold.resolve(other), range.resolve(now));
        let (from, to) = ends(&range, now);
        let ordered = held((limited(from).into(), limited(to).into()));
        prop_assert_eq!(Some(hold), ordered);
        // Two different moments give two windows only when an end follows the
        // clock.
        if other != now {
            let changes = ends(&range, other) != (from, to);
            prop_assert_eq!(range.moves_with_the_clock(), changes);
        }
    }

    /// The comment of `TimeRange::following` states these rules, and ADR 0093 in
    /// `docs/contributor/adr` records them.
    #[test]
    fn a_following_window_keeps_its_width_and_moves_with_the_clock(
        valid in any_valid(),
        passed in 0..=MAX_SPAN_MS,
    ) {
        let Valid { range, now } = valid;
        let (from, to) = ends(&range, now);
        let following = range.following(now);
        let present = i128::from(now);
        if to >= present {
            let expected = live(to - from, now).unwrap_or_else(|| range.clone());
            prop_assert_eq!(following, expected);
            return Ok(());
        }
        if i64::try_from(from - present).is_err() {
            prop_assert_eq!(following, range);
            return Ok(());
        }
        prop_assert!(!following.ends_at_the_present());
        prop_assert_eq!(ends(&following, now), (from, to));
        let offsets = [following.from, following.to];
        prop_assert!(offsets.iter().all(|end| end.moves_with_the_clock()), "{following:?}");
        if let Some(later) = now.checked_add(passed) {
            let passed = i128::from(passed);
            prop_assert_eq!(ends(&following, later), (from + passed, to + passed));
        }
    }

    /// The comment of `TimeRange::ends_at_the_present` states this rule.
    ///
    /// The property reads no range that holds a fixed moment and a point that
    /// follows the clock. The method takes no present moment, so it cannot
    /// order the two ends of such a range.
    #[test]
    fn a_range_is_live_when_its_later_offset_is_zero_or_more(valid in any_valid()) {
        let Valid { range, now } = valid;
        let follows = range.from.moves_with_the_clock();
        if follows != range.to.moves_with_the_clock() {
            return Ok(());
        }
        let reaches = ends(&range, now).1 >= i128::from(now);
        prop_assert_eq!(range.ends_at_the_present(), follows && reaches);
    }

    /// ADR 0076 in `docs/contributor/adr` states that a range inside the two
    /// limits stays inside them after each key. ADR 0093 states which operation
    /// keeps the mode of a range.
    #[test]
    fn a_sequence_of_keys_keeps_a_valid_window_and_its_mode(
        start in any_valid(),
        steps in vec(any_step(), 1..25),
    ) {
        let Valid { mut range, mut now } = start;
        // The clock changes the width of a range with one fixed moment and one
        // point that follows the clock. This range becomes a held range here.
        if range.from.moves_with_the_clock() != range.to.moves_with_the_clock() {
            range = range.to_absolute(now);
        }
        let mut width = range.span_ms(now);
        for step in steps {
            let before = range.clone();
            let follows = before.moves_with_the_clock();
            let mut expected = follows;
            match step {
                Step::Move(by) => {
                    let moved = before.moved(by);
                    // A move to the limit of the number changes the width, so a
                    // caller does not use the result.
                    if moved.span_ms(now) == width {
                        range = moved;
                    }
                }
                Step::Pan(by) => {
                    range = before.panned(now, by);
                    if range != before {
                        expected = by > 0 && range.ends_at_the_present();
                    }
                }
                Step::Width(asked) => {
                    range = before.with_span_ms(now, asked);
                    if range != before {
                        width = asked.clamp(MIN_SPAN_MS, MAX_SPAN_MS);
                    }
                }
                Step::Hold => {
                    range = before.to_absolute(now);
                    expected = false;
                }
                Step::Follow => {
                    range = before.following(now);
                    expected = follows || range != before;
                }
                Step::Clock(passed) => {
                    let later = now.saturating_add(passed);
                    let (from, to) = ends(&before, later);
                    // No clock reaches the limit of the number.
                    if fixed(from).is_some() && fixed(to).is_some() {
                        let moved = if follows { i128::from(later) - i128::from(now) } else { 0 };
                        let (old_from, old_to) = ends(&before, now);
                        prop_assert_eq!((from, to), (old_from + moved, old_to + moved));
                        now = later;
                    }
                }
            }
            prop_assert!(range.validate(now).is_ok(), "{before:?} {step:?} {range:?} {now}");
            prop_assert_eq!(range.span_ms(now), width, "{:?} {:?} {:?}", before, step, range);
            prop_assert_eq!(range.moves_with_the_clock(), expected, "{:?} {:?}", before, step);
            prop_assert_eq!(
                range.from.moves_with_the_clock(),
                range.to.moves_with_the_clock()
            );
        }
    }

    /// The comment of `duration_text` states these rules, and ADR 0077 in
    /// `docs/contributor/adr` records the choice of the unit.
    #[test]
    fn a_duration_returns_from_its_text_in_the_largest_exact_unit(
        count in any_ms(),
        small in 0..10_000_i64,
        unit in select(LENGTHS.to_vec()),
    ) {
        for ms in [0, count, small * unit.1 as i64] {
            let text = duration_text(ms);
            let Some(digits) = text.strip_prefix('-') else {
                prop_assert!(ms >= 0, "{text}");
                prop_assert_eq!(parse_duration_ms(&text).ok(), Some(ms));
                let written = text.trim_start_matches(|c: char| c.is_ascii_digit());
                let own = LENGTHS.iter().find(|(name, _)| *name == written);
                let (_, own) = own.expect("The parser accepted the unit.");
                let larger = LENGTHS.iter().any(|(_, length)| {
                    length > own && ms != 0 && i128::from(ms) % length == 0
                });
                prop_assert!(!larger, "{text}");
                prop_assert!(ms != 0 || text == "0ms", "{text}");
                continue;
            };
            prop_assert!(ms < 0, "{text}");
            prop_assert!(parse_duration_ms(&text).is_err(), "{text}");
            // The largest duration is `i64::MAX`, so the text of `i64::MIN`
            // holds a count that no parser reads.
            if ms != i64::MIN {
                prop_assert_eq!(parse_duration_ms(digits).ok(), Some(-ms));
            }
        }
    }

    /// The comment of `parse_duration_ms` states the form, and ADR 0073 in
    /// `docs/contributor/adr` records the limit.
    #[test]
    fn a_duration_is_a_whole_number_and_a_known_unit(
        spaces in "[ \t]{0,2}",
        number in prop_oneof!["[0-9]{0,6}", "[0-9]{14,22}", "-[0-9]{1,3}", "[0-9]\\.[0-9]"],
        unit in prop_oneof![
            4 => select(LENGTHS.to_vec()).prop_map(|(name, _)| name),
            1 => select(vec!["", "y", "M", "S", "MS", " s", "mss", "sm", "5"]),
        ],
    ) {
        let text = format!("{spaces}{number}{unit}{spaces}");
        let length = LENGTHS.iter().find(|(name, _)| *name == unit);
        let expected = match (number.parse::<u128>(), length) {
            (Ok(count), Some((_, length))) => i64::try_from(count * length.unsigned_abs()).ok(),
            _ => None,
        };
        let result = parse_duration_ms(&text);
        if let Err(error) = &result {
            prop_assert!(error.to_string().contains(text.trim()), "{error}");
        }
        prop_assert_eq!(result.ok(), expected, "{:?}", text);
    }

    /// ADR 0075 in `docs/contributor/adr` states that no path of the library
    /// panics on a time value.
    #[test]
    fn any_text_gives_a_point_in_time_or_an_error(
        text in prop_oneof![any::<String>(), "(now)?[-+ ]?[0-9]{0,20}[a-z ]{0,3}"],
    ) {
        if let Ok(ms) = parse_duration_ms(&text) {
            prop_assert!(ms >= 0, "{text}");
        }
        if let Ok(point) = parse_relative(&text) {
            prop_assert_eq!(parse_relative(&point.to_string()).ok(), Some(point));
        }
    }

    /// ADR 0077 in `docs/contributor/adr` states that the parser reads each text
    /// that `Display` writes.
    #[test]
    fn a_range_returns_from_the_text_of_a_dashboard_file(range in any_range()) {
        // The largest duration is `i64::MAX`, so no text states this offset.
        let least = RelativeTime::Offset(i64::MIN);
        prop_assume!(range.from != least && range.to != least);
        let text = toml::to_string(&range).expect("The range has a text form.");
        prop_assert_eq!(toml::from_str::<TimeRange>(&text).ok(), Some(range), "{}", text);
    }
}
