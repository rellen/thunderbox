# ADR 0189: The column cputime holds seconds, and the unit duration writes them as H:MM:SS

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18. It replaces rule 6 of [ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md), rule 7 of [ADR 0181](0181-a-column-of-text-can-stand-at-the-right-with-its-header.md), and the consequence of [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md) about the order of `cputime`. |
| Code | `UNITS` and `is_not_bytes` in `crates/thunderbox-core/src/dashboard.rs`; `crates/thunderbox-core/src/strip.rs`; `duration_parts`, `DURATION_WIDTH`, `NumberFormat::parts`, `NumberFormat::widest_label`, `NumberFormat::letters`, `NumberFormat::label_unit`, and `NumberFormat::reads_decimals` in `crates/thunderbox-widgets/src/value.rs`; `shorter_pieces` in `crates/thunderbox-widgets/src/table.rs`; `FONT` and `split_number` in `crates/thunderbox-widgets/src/stat.rs`; `default_value_width` in `crates/thunderbox-widgets/src/grid.rs`; the column `cputime` in `crates/thunderbox-source-sysinfo/src/process.rs` and in `crates/thunderbox-source-testdata/src/lib.rs`; the budgets of `crates/thunderbox-dashboard/tests/allocations.rs` |
| Tests | The tests `the_unit_duration_*`, `a_very_large_duration_stops_at_the_largest_count_of_hours`, `a_negative_duration_takes_a_minus_sign_and_a_duration_of_0_takes_none`, `a_duration_that_is_not_finite_shows_the_symbol`, `no_text_of_a_duration_of_one_sign_is_wider_than_9_cells`, and `the_label_unit_of_a_duration_is_a_second_and_then_an_hour` of `crates/thunderbox-widgets/src/value.rs`. The tests `a_duration_has_no_shorter_text_and_never_takes_a_cut` of `table.rs`, `the_panel_draws_a_duration_in_the_large_form_with_its_colons` of `stat.rs`, `a_duration_fills_a_value_of_9_cells` of `grid.rs`, `a_range_of_durations_follows_the_digits_of_the_hours` of `plan.rs`, and `a_chart_of_durations_takes_the_round_numbers_of_the_seconds` of `timeseries_axis_tests.rs`. The tests `each_known_unit_except_a_count_of_bytes_is_not_bytes` and the tests of an input unit and of a scale in `crates/thunderbox-core/src/dashboard.rs` and `strip_tests.rs`. The tests `the_column_cputime_holds_whole_seconds_with_the_unit_duration` and `the_column_cputime_drops_the_part_of_a_second` of `process.rs`, and `processes_gives_each_row_a_cpu_time_in_seconds_that_grows_with_the_day` of the crate `thunderbox-source-testdata`. The tests `the_column_cputime_of_each_data_source_takes_the_planned_width_of_the_unit_duration` and `a_top_panel_in_the_order_of_cputime_puts_the_largest_time_first` of `crates/thunderbox-dashboard/tests/panels.rs`. The three budget tests of `allocations.rs`. The file `docs/contributor/mutants/0189-the-unit-duration.toml` holds one mutant for each rule. |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md), [ADR 0065](0065-no-panel-cuts-a-number.md), [ADR 0080](0080-a-dashboard-states-a-refresh-above-0-and-a-known-unit.md), [ADR 0103](0103-a-temperature-has-the-unit-celsius-and-a-panel-writes-it-as-49c.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md), [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md), [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md), [ADR 0181](0181-a-column-of-text-can-stand-at-the-right-with-its-header.md), [ADR 0182](0182-the-store-of-sysinfo-keeps-its-samples-in-memory-alone.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md) |

## Context

[ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md)
added the column `cputime` to the list of the processes. The column held text,
such as `  0:03:07`. The function `format_cpu_time` of the crate
`thunderbox-source` wrote that text, with spaces at the left up to 9 cells.

[ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)
then added the keys of the sort. A column of text puts its text in the order
from A to Z, with the arrow `▲`. The keys therefore put `cputime` in the order
of its text. A space comes before each digit, so a short text came first:
`1033h` stood before `0:14:51`, and the order ran from a small time to a large
time. The picture `docs/media/sort.gif` showed that fault.

On 2026-12-18 the owner of the project asked that the data source give the
column `cputime` in seconds. The owner then chose a new unit `duration`. The unit writes a
number of seconds in the form `H:MM:SS`, and any panel can state it.

## Decision

1. **The list of the units.** `UNITS` of `thunderbox-core` holds a sixth name,
   `duration`. A panel, a chart of a strip, and a value part of a grid can
   state `unit = "duration"`. The error for a unit that no rule knows lists
   the six names.
2. **The form.** `NumberFormat::parts` writes a duration with these rules:
   - It drops the part of a second. The number 59.9 writes `0:00:59`, as the
     program `ps` does.
   - Below 1000 hours the form is `H:MM:SS`. The minutes and the seconds have
     two digits, and the hours have no zero before the first digit:
     `0:03:07`, `12:41:09`, `999:59:59`.
   - From 1000 hours the form is the whole hours and the letter `h`:
     `1000h`, `1234h`.
   - A count above 99,999,999 hours writes `99999999h`.
   - A negative number takes a minus sign before the text of its size, as in
     `-0:03:07` and `-1234h`. A number that drops to 0 seconds takes no sign,
     so -0.5 writes `0:00:00`.
   - A number that is not finite writes the symbol `—`, as for each unit.
3. **The number and the unit text.** The colons of the form `H:MM:SS` belong
   to the number, and that form has an empty unit text. The letter `h` of the
   long form is the unit text. It takes the style of the unit of
   [ADR 0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md).
4. **The field `decimals`.** The unit ignores it. A duration writes whole
   seconds or whole hours for each value of the field.
   `NumberFormat::reads_decimals` returns `false` for this unit alone. A table
   panel and a top panel then build no shorter form of a duration. A duration
   that does not fit its column shows `—`. No panel cuts a digit
   ([ADR 0065](0065-no-panel-cuts-a-number.md)).
5. **The width.** The widest text of one sign takes 9 cells: `999:59:59` and
   `99999999h`. The constant `DURATION_WIDTH` of `value.rs` holds the width.
   `NumberFormat::widest_label` returns it for each value of `decimals`. A
   value part of a grid that states no width takes it. The plan of a range
   ([ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md))
   reads the sizes 1 and 3600 from `NumberFormat::letters`. It then finds the
   widest text of the range, because the width of a duration follows the count
   of the digits of its hours. No width comes from the value that a panel
   shows now ([ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md)).
6. **The axis.** A chart of durations takes the round numbers of its seconds:
   1, 2, and 5 times a power of 10, as the unit `seconds` does
   ([ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md)).
   An axis of 310 seconds ends at 500 seconds, and its labels read `0:08:20`,
   `0:04:10`, and `0:00:00`. `NumberFormat::label_unit` gives the size 1 below
   1000 hours and the size 3600 from 1000 hours, with no decimal place. The end
   of an axis that follows a percentile therefore rounds whole seconds or
   whole hours.
7. **The limits.** A threshold, a gradient, `min`, and `max` compare the number
   of seconds. The unit needs no code for them.
8. **The fields of a count of bytes.** A duration is not a count of bytes. A
   panel or a value part of this unit that states `scale`, `short`, or `bits`
   returns the error of the units `percent`, `seconds`, and `celsius`. A target
   with `input` under a panel, a chart, or a value part of this unit returns the
   error of an input unit. The function `is_not_bytes` of `dashboard.rs` holds
   the list of those units for the three checks of an input unit. Before this
   record each check held its own copy of the list.
9. **The stat panel.** The large font holds the colon. A duration such as
   `0:03:07` therefore takes the large form in full. The two dots of the colon
   stand on the upper half of the second row and of the third row. The bar of
   the minus sign stands on the lower half of the second row, between them.
10. **The column `cputime`.** The data sources `sysinfo` and `testdata` give
    `cputime` as a column of numbers. Each number is the CPU time in whole
    seconds. The column states the unit `duration`, the smallest value 0, and
    the width 9. Each data source holds the width in a constant of its own,
    as it holds the widths of `pid`, `cpu`, and `MemB`. The test
    `the_column_cputime_of_each_data_source_takes_the_planned_width_of_the_unit_duration`
    holds both constants equal to `NumberFormat::widest_label` of the unit.
11. **The part of a second.** The data sources keep the rule of ADR 0180, and
    they drop the part of a second. The unit drops it too, so a part of a
    second never reaches the screen. A kept part would change one thing alone:
    the order of two processes of the same whole second. The sort is stable,
    so such a pair keeps the order of the data, which is the order of the
    number of each process.
12. **The sort.** `cputime` is a column of numbers. The keys of the sort and
    the field `sort = "cputime"` therefore put the largest CPU time first, with
    the arrow `▼`. The code of the sort holds no rule for this column.
13. **The alignment.** A column of numbers stands at the right with its header,
    so the data sources no longer state `align_right` for `cputime`. The field
    `align_right` stays for a column of text.
14. **The code that became dead.** The function `format_cpu_time`, the
    constant `CPU_TIME_WIDTH`, and the constant `CPU_TIME_MAX_HOURS` left the
    crate `thunderbox-source`. The rule of the form lives in `value.rs` alone.

## Consequences

- A key of the sort can select `cputime` in the list of the processes of the
  built-in dashboard. The list then shows first the process that used the
  most CPU time.
- Each time keeps the 9 cells of the column at each refresh, with spaces at
  its left. The screen shows the same text as before this record.
- Another program that reads the query `processes` gets numbers in the column
  `cputime`, and not text. Such a program must write the form itself, or draw
  the frame with a panel of this project.
- The data source `sysinfo` keeps no past of the list of the processes
  ([ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md)). The store
  file of [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
  therefore holds no list of the processes, as rule 4 of
  [ADR 0182](0182-the-store-of-sysinfo-keeps-its-samples-in-memory-alone.md)
  states. The format of the file and its version stay as they are. An old
  file loads as before, and the first list after the start holds the new
  column.
- A dashboard that states `unit = "duration"` on a top panel applies the unit
  to the column that gives the order alone
  ([ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md)). A table
  panel applies it to each column of numbers.
- The program has no round numbers of a clock, such as 15 minutes or 6 hours.
  The section "Designs that the project rejected" states why.
- The budgets of [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md)
  rise. The section "Measurements" states the counts and the cause.
- The pictures `sort.gif` and `wrong_unit.gif` change. The report of the change
  states the other scenes.
- This record replaces rule 6 of ADR 0180 and rule 7 of ADR 0181. It also
  replaces the consequence of ADR 0188 that states the order of the text of
  `cputime`. Each of those records names this record in its status.

## Measurements

All measurements ran on macOS arm64, on 2026-12-18, in a debug build. The
tree before is commit `c8b3127`. A copy of the test of allocations counted the
bytes too. It added the size of each request of new memory, and the new size
of each `realloc`. It measured both trees with release 1.100.1 and with release
1.88.0.

| frame | allocations before | allocations after | bytes before, 1.100.1 | bytes after, 1.100.1 | bytes before, 1.88.0 | bytes after, 1.88.0 |
|---|---|---|---|---|---|---|
| the scene `app` on 110 by 32 cells | 8,141 | 8,150 | 1,764,225 | 1,764,389 | 1,764,297 | 1,764,461 |
| the scene `app` on 200 by 60 cells | 15,162 | 15,178 | 4,568,909 | 4,569,047 | 4,568,981 | 4,569,119 |
| a panel of each kind on 110 by 32 cells | 3,527 | 3,539 | 631,630 | 631,784 | 634,870 | 635,024 |

- The two releases gave the same counts of allocations, before and after.
- The bytes rose by 164, 138, and 154 with each release.
- The copy of the test counted more bytes than the table of
  `docs/contributor/architecture.md` states for the tree before. The
  difference was 336 bytes for each frame of the scene `app`, and 459 bytes
  for the panel of each kind, with each release. The table of that file
  therefore holds its earlier numbers with the rise of this change added.

The cause of the rise: a cell of text made one copy of its text. A cell of
numbers makes three things:

- the text of the number;
- the text of the number and the unit;
- the list of the lengths of the number parts.

The panel `processes` of the scene `app` shows one such cell more in each row.
The top panel of the dashboard of every kind does the same. A first draft built the shorter forms of each
duration too, and the three counts were then 8,162, 15,204, and 3,557. Those
forms all equal the whole text, because the unit ignores `decimals`. The rule
`NumberFormat::reads_decimals` removed them.

The check of section 4.3 of `CLAUDE.md`. The command
`python3 scripts/mutate.py docs/contributor/mutants/0189-the-unit-duration.toml`
ran 23 mutants. The first run caught 21 of them and missed two:

- Mutant 14 took the upper dot out of the colon of the large font. The test
  of the stat panel built its expected rows from the same font, so it passed.
  The test `the_font_holds_the_shape_of_each_digit` now states the shape of
  the colon.
- Mutant 22 kept the part of a second in the column `cputime` of testdata.
  The test read the list at a whole second, and at that moment each CPU time
  of testdata is a whole number of seconds. The test now reads the list 123
  milliseconds after a whole second.

A second run of those two mutants gave the result caught for each. In the
first run, one test of the time series panel passed only on its second try.
That test does not catch a mutant of this record, and the load average of the
machine was above 100 at that time.

## Designs that the project rejected

**A field of a form on the unit `seconds`, such as `form = "clock"`.** The
owner of the project did not choose it. The field would mean nothing for the
five other units, and `Dashboard::validate` would need an error for each of
them. A top panel applies the fields of the panel to one column alone. A data
source would therefore need a new field of `FieldConfig` to state the form.

**A text form that only the table panel and the top panel read.** The data
source would give the seconds and a text of the form together. A panel could
also turn the seconds into text with a rule of its own. The owner of the
project did not choose it. The stat panel, a chart, and a grid would then
write `187` in place of `0:03:07`. The rule of the form would also live in two
places.

**The part of a second in the data source.** No panel writes it, because the
unit drops it. The program `ps` and the program `top` drop it too. The one
effect would be the order of two processes of one whole second.

**A part of a second with `decimals`, as in `0:03:07.25`.** The width would
then follow `decimals`, and the column of 9 cells would no longer hold
`999:59:59`. The owner asked for the form `H:MM:SS`, and no tool of the
processes shows a part of a second.

**The round numbers of a clock for an axis, such as 15 seconds, 15 minutes,
and 6 hours.** The labels `0:15:00` and `0:30:00` read better than `0:08:20`.
No chart of the project draws a duration today. The change needs a second
list of round numbers in `Rule::up`, `Rule::down`, and `two_digits_up` of
`axis.rs`. A later record can add the list when a chart of durations needs it.

**A width that follows the longest value.** The project plans the width of a
number from its known range and its format
([ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md)).
A width that follows the value moves the columns at a refresh.

**One constant of the width in the crate `thunderbox-source`.** The data
sources would read the width from that crate, and the unit would read it from
`thunderbox-widgets`. The rule would then live in two places again. A data
source does not depend on `thunderbox-widgets`, so the test of
`thunderbox-dashboard` holds the two numbers together.
