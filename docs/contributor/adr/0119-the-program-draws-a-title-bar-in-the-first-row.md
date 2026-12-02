# ADR 0119: The program draws a title bar in the first row

| field | value |
|---|---|
| Status | Accepted. [ADR 0137](0137-a-dashboard-can-show-its-clock-times-in-local-time.md) replaces the rule for the clock of a dashboard that states `clock = "local"`. [ADR 0147](0147-the-range-of-a-window-that-follows-the-clock-behind-reads-in-the-unit-of-its-width.md) replaces the rule for the text of a range that follows the clock behind. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `crates/thunderbox/src/main.rs`, `crates/thunderbox/tests/cli.rs`, `CLAUDE.md` |
| Tests | `the_refresh_rate_of_the_title_bar_is_written_in_milliseconds`, `the_time_now_names_the_clock_in_utc`, `the_time_now_of_a_later_day_still_names_the_hour_of_that_day`, `a_live_range_names_its_two_ends_as_the_file_writes_them`, `a_range_that_follows_the_clock_behind_names_its_two_ends`, `a_held_range_names_its_two_moments_on_the_clock`, `a_held_range_names_the_same_moments_at_every_time_now`, `a_range_that_lists_its_later_end_first_names_the_earlier_end_first`, `the_label_names_the_range_after_each_key_that_moves_or_scales_it`, `the_title_bar_at_110_cells_holds_four_parts_in_the_live_mode`, `the_title_bar_at_110_cells_holds_four_parts_in_the_held_mode`, `the_title_bar_at_110_cells_holds_four_parts_in_the_following_mode`, `the_parts_of_the_title_bar_leave_in_order_as_the_row_narrows`, `the_title_bar_fills_its_width_and_cuts_no_part`, `a_dashboard_with_no_title_takes_no_room_for_one`, `the_title_of_the_dashboard_is_bold_and_the_other_parts_are_not`, `the_title_bar_takes_the_first_row_and_the_panels_start_one_row_lower`, `the_title_bar_leaves_a_screen_that_is_shorter_than_five_rows`, `the_title_bar_leaves_before_it_makes_the_renderer_drop_a_panel`, `the_title_bar_never_costs_a_panel_on_any_height_of_the_terminal`, `a_wake_in_the_same_second_with_the_same_range_draws_no_frame`, `a_new_second_draws_a_frame`, `a_key_that_moves_the_range_draws_a_frame_with_the_new_range`, `the_range_of_a_burst_of_three_keys_draws_one_frame`, `the_title_bar_is_the_first_row_and_the_first_panel_starts_one_row_lower`, `a_screen_of_four_rows_holds_no_title_bar`, `a_dashboard_that_never_refreshes_draws_one_frame_each_second_while_nobody_acts`, `an_idle_dashboard_that_refreshes_each_second_draws_about_three_frames_each_second` |
| Related | [ADR 0024](0024-a-panel-that-the-renderer-drops-asks-for-nothing.md), [ADR 0091](0091-a-held-window-labels-its-time-axis-with-clock-times.md), [ADR 0092](0092-the-status-row-names-a-held-window-by-its-clock-times.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md), [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0114](0114-a-refresh-follows-a-fixed-clock.md) |

## Context

A person asked for a title bar with these words:

```
we need a single row at the top of the dashboard which is a title bar - it
should have the current time, the current display time range, and the refresh
rate in ms
```

The program drew the panels, and it drew two rows of its own. The row of the
variables stood above the panels, and the status row stood below them. The
status row names the time range only while the window ends before the present
moment. It holds no time now and no refresh rate. A terminal of 80 cells also
fills that row with the list of the keys.

## Decision

The program draws a title bar in the first row of the terminal. The row stands
above the row of the variables and the panels, and the panels get one row less.

The row holds four parts. Three parts stand at the left, in this order, with
two spaces between them. The fourth part stands at the right end.

1. The title of the dashboard, in bold, with the style of a panel title.
2. The time range that the panels show.
3. The refresh rate in milliseconds, for example `refresh 1000 ms`. A dashboard
   with no `refresh` shows `no refresh`.
4. The time now on the clock of the program, in the form of `format_clock` and
   with the letters `UTC`, for example `14:03:22 UTC`. It changes once each
   second.

The time range follows its mode:

- A live range writes the two ends as a dashboard file writes them, for
  example `now-2m to now`. A range that follows the clock behind does the same,
  for example `now-5m to now-3m`. The earlier end comes first. `RelativeTime`
  already writes an end in that form. A key that moves or scales the range
  changes the ends, so the text is true after each key.
- A held range writes the two moments on the clock, for example
  `14:00:00 to 14:02:00 UTC`. The text uses `format_clock`, as the sentence of
  the status row does.

The function `title_bar` chooses the parts for a width and returns the text. It
draws nothing. When the row is too narrow, the parts leave in this order: the
title, the refresh rate, and the time range. The time now leaves last. The
function cuts no part in the middle.

The function `split_screen` gives the title bar the lowest rank. The bar takes
the first row only when two conditions hold:

- the screen is tall enough. It must hold the bar, 3 rows for the panels, and
  the status row, which is 5 rows. A row of the variables adds one row;
- the panels lose no panel to the bar. The renderer must drop no more panels in
  the area with the bar than it drops in the area without it.

A screen that fails a condition draws the rows that the program drew before the
bar, with the same three constraints. The counts of rows that ADR 0024 and the
page "Read a dashboard on a small terminal" state therefore stay the same. A
panel needs the same terminal as before. The bar only takes a row from a
terminal that has a spare row.

The texts of the bar are facts of a frame. `BarFacts` holds the text of the
range and the text of the time now, and it implements `PartialEq`. `Facts`
holds it beside `RowFacts`. The time now changes each second, so the program
draws at least one frame each second, also for a dashboard with no refresh.
A burst of keys still costs one frame.

The program draws the bar for each dashboard. No field and no option turns it
off. The example `full_embed` holds rows of its own, and it does not change.

The status row keeps each text that it held before.

CLAUDE.md section 1.5 holds a row for the form of the bar. The bar holds four
values in one row, and a sentence for each does not fit. A test compares
against the form.

## Consequences

- The panels get one row less on a terminal that holds a spare row. A picture
  of each scene that runs `thunderbox` with a dashboard changes. The scenes are
  `app`, `grid`, `variables`, `half_bars`, `bits`, `title_padding`,
  `stack_none`, `stack_column`, `rows`, `too_small`, `diverging_chart`, and
  `gradient`.
- Every dashboard draws at least one frame each second. The cost is small, and
  the section "Measurements" gives the numbers. A dashboard that refreshes each
  second draws up to three frames each second: one for the clock, and two for
  a refresh. The test `an_idle_dashboard_that_refreshes_each_second_draws_about_three_frames_each_second`
  changed its limit from two frames each second to three. ADR 0094 keeps its
  text, and a reader reads its limit as this record states it.
- Four tests of the screen changed, because the clock now draws a frame each
  second. Each one waits for a frame of the clock before it sends its keys. The
  next frame of the clock then comes about one second later. The tests are
  `a_key_reaches_the_screen_at_once`, `a_new_size_of_the_terminal_reaches_the_screen_at_once`,
  `a_burst_of_three_keys_costs_one_frame`, and
  `the_frame_of_a_burst_of_three_keys_lies_inside_a_synchronized_update`.
  Their assertions stay the same. The two tests of a dashboard that never
  refreshes, `a_dashboard_that_never_refreshes_draws_no_frame_while_nobody_acts`
  and `a_dashboard_that_never_refreshes_writes_no_start_of_an_update_while_nobody_acts`,
  now hold a new rule: such a dashboard draws one frame each second, and a wake
  inside a second draws no frame.
- A person who reads the clock sees the clock of the program, which is UTC. The
  program holds no time zone data.
- A new input of the title bar that changes with the clock needs a fact in
  `BarFacts`.

## Measurements

The method is the method of ADR 0094. The script `measure_frames.py` starts the
program in a pseudo-terminal of 110 by 32 cells, sends no key for 10 seconds,
and counts the end of each draw. It reads the processor time with
`getrusage(RUSAGE_CHILDREN)`. Each result is the median of three runs of the
same debug build.

| input | measure | before | after |
|---|---|---|---|
| `dashboards/variables.toml`, `refresh = "1s"` | frames | 11 | 19 |
| the same input | processor time | 1.05 percent | 1.98 percent |
| a dashboard with no `refresh`, two stat panels | frames | 7 | 16 |
| the same input | processor time | 0.26 percent | 0.38 percent |

The runs of `variables.toml` gave 19, 21, and 11 frames after the change. The
cause of the run of 11 frames is not confirmed. The second of the clock can
fall at the same moment as the refresh, and one frame then holds both changes.
The frames of the dashboard with no refresh include the frames that the age of
the numbers draws after the first 5 seconds.

## Designs that the project rejected

- **The three values in the status row.** That row is full on a narrow
  terminal, and the list of the keys already leaves first. A person asked for a
  row at the top.
- **The local time.** The program holds no time zone data, and each other clock
  text of the program is UTC. A local time would also differ from the time axes
  of the panels.
- **The refresh as the text of the file.** The text `1s` is the form of the
  file. The person asked for milliseconds.
- **An option that turns the bar off.** Nobody asked for it. A later record can
  add one.
