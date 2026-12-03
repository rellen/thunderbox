# ADR 0147: The range of a window that follows the clock behind reads in the unit of its width

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md) |
| Code | `range_text`, `unit_of_width`, and `end_behind` in `crates/thunderbox/src/main.rs` |
| Tests | `a_range_that_follows_the_clock_behind_rounds_each_end_to_the_unit_of_its_width`, `a_range_that_follows_the_clock_behind_takes_the_second_when_no_unit_divides_its_width`, `a_width_that_is_not_a_whole_count_of_a_unit_takes_a_shorter_unit`, `a_width_of_one_minute_takes_the_second_because_its_count_is_under_2`, `an_end_that_rounds_to_no_count_takes_a_shorter_unit`, `a_range_that_follows_the_clock_behind_names_the_earlier_end_first`, `the_text_of_a_range_that_follows_the_clock_behind_stays_the_same_300_milliseconds_later`, `a_live_range_keeps_the_text_of_the_file_with_each_end_in_its_own_unit`, `a_range_that_ends_after_the_present_moment_keeps_the_text_of_the_file`, `a_range_with_one_fixed_end_keeps_the_text_of_the_file_for_its_other_end`, and `the_label_names_the_range_after_each_key_that_moves_or_scales_it` in `crates/thunderbox/src/main.rs` |
| Related | [ADR 0036](0036-each-label-of-the-time-axis-states-its-distance-from-now.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md), [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md) |

## Context

The key `f` makes a held window follow the clock behind the present moment
([ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md)). The
offsets of the new range are the distances of the two held moments from the
present moment, so they are not whole units. The title bar then wrote
`now-361544ms to now-121544ms`
([ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md)). A reader
cannot read that text. The owner of the project answered on 2026-12-03 with the
words "Round to the step".

## Decision

1. A range that follows the clock behind has an offset at each end, and
   `TimeRange::ends_at_the_present` returns `false` for it. The title bar names
   each end of such a range in the unit of the width of the range.
2. The unit of a width is the largest of `d`, `h`, `m`, and `s` in which the
   width is a whole count of 2 or more. A width that has no such unit takes `s`.
   The function `unit_of_width` holds the rule. Examples:
   - a width of 4 minutes takes `m`;
   - a width of 90 seconds takes `s`, because it is 1.5 minutes;
   - a width of 36 hours takes `h`, because it is 1.5 days;
   - a width of 7 days takes `d`;
   - a width of 5 seconds takes `s`;
   - a width of 1 minute takes `s`, because the count 1 is under 2;
   - a width of 1500 milliseconds takes `s`, because no unit divides it.
3. Each end rounds to a whole count of that unit. The function `format_from_now`
   of `thunderbox-widgets` writes the count. It also writes the labels of a time
   axis ([ADR 0036](0036-each-label-of-the-time-axis-states-its-distance-from-now.md)),
   so the title bar and the axis round each number in the same way. The function takes the
   length of the unit as the distance between two labels. The title bar puts
   `now` before the text. A count of 0 writes `now`.
4. An end that rounds to the count 0 takes the next shorter unit, as an axis
   label does. A window of 4 minutes that ends 20 seconds behind the present
   moment writes `now-4m to now-20s`.
5. A count that ends in one half rounds to the even count, because `format!`
   does so. The window of 5 minutes with its ends 450 and 150 seconds behind
   writes `now-8m to now-2m`. The two rounded ends can differ from the width by
   one unit.
6. The text changes only when the rounded text changes. The offsets of a
   following range do not change with the clock, so the text of one range is the
   same at every moment. The frame rule of
   [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md)
   therefore draws no frame for each millisecond. A test holds two moments that
   are 300 milliseconds apart.
7. A live range, a held range, and a range with one fixed end keep the text of
   [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md). A range
   that ends at the present moment or later keeps it too, even when both ends
   are offsets.
8. This record replaces the rule of ADR 0119 for the text of a range that follows
   the clock behind. Each other rule of ADR 0119 holds.

## Consequences

- A dashboard file can state a range that follows the clock behind, for example
  `from = "now-1d"` and `to = "now-12h"`. The title bar then writes
  `now-24h to now-12h`, and the file writes the first end as `now-1d`. The text
  uses the unit of the width, as this record states.
- The status row and the axis keep their own texts. The status row for a
  following range does not change.

## Measurements

| width | the two ends behind the present moment | text |
|---|---|---|
| 4 minutes | 361544 ms and 121544 ms | `now-6m to now-2m` |
| 90 seconds | 360400 ms and 270400 ms | `now-360s to now-270s` |
| 150 seconds | 361000 ms and 211000 ms | `now-361s to now-211s` |
| 36 hours | 361200000 ms and 231600000 ms | `now-100h to now-64h` |
| 7 days | 2610000000 ms and 2005200000 ms | `now-30d to now-23d` |
| 5 seconds | 12400 ms and 7400 ms | `now-12s to now-7s` |
| 4 minutes | 260000 ms and 20000 ms | `now-4m to now-20s` |

- The tests failed against the code of before. The first run failed 5 tests, and
  each of the 5 wrote a text with milliseconds or seconds in place of the unit
  of the width.
- Nine mutations of the rule each failed at least one test. The counts of the
  failed tests were:
  - the check `ends_at_the_present` removed: 2;
  - the count 1 in place of 2 for the unit: 2;
  - the day removed from the units: 2;
  - the hour removed from the units: 2;
  - the two ends swapped: 9;
  - the word `now` left out: 8;
  - the unit minute in place of the second as the last unit: 2;
  - the unit millisecond for every width: 8;
  - the check that the unit divides the width removed: 2.
  The first run of the last mutation failed no test, and the project added the
  test `a_width_that_is_not_a_whole_count_of_a_unit_takes_a_shorter_unit`. The
  first run of the swap of the two ends used a pattern that the formatter had
  changed, and the project ran it again.
- The old test `the_label_names_the_range_after_each_key_that_moves_or_scales_it`
  held `now-450s to now-150s` after the key `f`. It now holds `now-8m to now-2m`.

## Designs that the project rejected

- **The text of the file for each end.** A dashboard file writes an end in the
  largest unit that divides it exactly. The two ends would then read in two
  units, and a reader could not compare them.
- **A new function for the numbers.** The function `format_from_now` already
  writes the labels of an axis. A second function would let the title bar and
  the axis disagree.
