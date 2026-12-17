# ADR 0180: The list of the processes shows the CPU time of each process

| field | value |
|---|---|
| Status | Accepted. [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md) replaces the rule for the order of a top panel by the column `cputime`. [ADR 0189](0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md) replaces rule 6: the column `cputime` holds whole seconds with the unit `duration`, and not text. |
| Recorded | 2026-12-16 |
| Source | new |
| Code | `crates/thunderbox-source/src/lib.rs`, `crates/thunderbox-source-sysinfo/src/process.rs`, `crates/thunderbox-source-testdata/src/lib.rs`, `crates/thunderbox-dashboard/tests/allocations.rs` |
| Tests | `the_cpu_time_*` and `a_very_large_cpu_time_stops_at_the_largest_count_of_hours` in `crates/thunderbox-source/src/lib.rs`; `the_column_cputime_holds_text_of_one_width_and_no_unit` and `a_sample_reports_the_cpu_time_that_this_machine_gives` in `crates/thunderbox-source-sysinfo/src/process.rs`; `processes_gives_each_row_a_cpu_time_of_one_width_that_grows_with_the_day` in `crates/thunderbox-source-testdata/src/lib.rs`; `the_panel_of_the_processes_shows_its_six_columns_on_a_terminal_of_110_by_32_cells` in `crates/thunderbox/tests/default_dashboard.rs`; the three budget tests of `crates/thunderbox-dashboard/tests/allocations.rs` |
| Related | [ADR 0048](0048-the-process-list-reads-the-machine-through-its-own-system.md), [ADR 0083](0083-a-column-can-hold-identifiers.md), [ADR 0088](0088-the-process-list-names-its-memory-column-memb-and-states-no-unit.md), [ADR 0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md) |

## Context

The list of the processes held five columns: `pid`, `name`, `user`, `cpu`, and
`MemB`. The column `cpu` shows the share of the processor over the last 2
seconds. It does not show how much work a process did in its whole life.

The owner of the project asked on 2026-12-16: "add cpu time (hh:ss:mm) to the
processes table". This record reads "hh:ss:mm" as a typo of hours, minutes, and
seconds. That is the form of the column TIME of common process viewers. The
value is the CPU time that the process used since it started, summed over all
cores. A process that runs on two cores for one second adds two seconds.

The `sysinfo` crate 0.38.4 gives this value as `Process::accumulated_cpu_time()`,
in milliseconds. On Linux and on macOS, the refresh kind `with_cpu()` fills it.
The refresh of the list already asks for that kind to get the share (ADR 0048).
The refresh therefore needs no change, and it reads no extra file. The thread of the
list takes the sample each 2 seconds (ADR 0171).

## Decision

1. The frame of the query `processes` holds a new column after `cpu` and before
   `MemB`: `pid`, `name`, `user`, `cpu`, `cputime`, `MemB`. The data source
   `testdata` gives the same column, with invented values.
2. The header is `cputime`. The header `time` is not usable, because a
   panel treats a column of that name as the time of a sample (ADR 0163). The
   other headers are short lower-case words, and `cputime` is one word too. No
   row of the table of section 1.5 of `CLAUDE.md` is needed.
3. The value has the form `H:MM:SS`. The minutes and the seconds have two
   digits, and the hours have no zero before the first digit. Examples: `0:03:07`, `12:41:09`.
4. The function drops the part of a second. A value of 59,999 ms gives
   `0:00:59`. This is the rule of the program `ps`.
5. The column has the fixed width of 9 cells. The text `999:59:59` fills it.
   A value of 1000 hours or more shows the whole hours and the letter `h`, as in
   `1234h`. A value above 99,999,999 hours shows `99999999h`, so the text never
   goes over 9 cells. The width never depends on the values that the list holds
   now. The column therefore keeps its width from one refresh to the next.
6. The column holds text. The function `format_cpu_time` of the crate
   `thunderbox-source` writes the text, with spaces at the left up to 9 cells.
   The data source `sysinfo` and the data source `testdata` both call it, so
   the two lists show the same form.
7. The panel still puts the rows in order by `cpu`. The column `cputime` holds
   text, so it is not a series. The field `sort = "cputime"` shows the error
   `No column of numbers shows the header "cputime".` This is the same rule as
   for the column `user`.
8. The data source `testdata` gives each invented process a CPU time at the
   start of the day. For each moment of the day, it adds half of the largest
   share of the process. The time returns to its start at the end of the day
   of the invented machine. The process `database` shows more than 1000 hours.

## Consequences

- The header stands at the left of its 9 cells, and the text stands at the right.
  The sheet aligns a column of text to the left, and it aligns a column of
  numbers to the right. The spaces in the text give the right alignment.
  ADR 0181 later put the header at the right too.
- The cell holds spaces at its left. A dashboard that reads the column with the
  field `widths` and a width below 9 cuts the text from the right.
- The panel `processes` of the built-in dashboard needs 9 cells and 1 gap more.
  The columns `name` and `user` share the rest, so they lose 10 cells in the
  ratio 3 to 1.
- The frame of the scene `app` costs 31 allocations more on 110 by 32 cells.
  The budgets of `allocations.rs` change as the table below shows.
- Another program that reads the query `processes` gets one more column. A
  dashboard that reads the columns by their position must change. The
  dashboard files of this project read them by their headers.

## Measurements

The values on the macOS machine of the author, from one sample. The largest CPU
time of a process was 352,094,302 ms, which is `97:48:14`.

The allocations of one frame, macOS arm64, debug build. The counts before
are the budgets after ADR 0179. Release 1.88.0 gave the same counts.

| frame | allocations before | allocations after | bytes after, release 1.100.1 | bytes after, release 1.88.0 |
|---|---|---|---|---|
| the scene `app` on 110 by 32 cells | 8,110 | 8,141 | 1,763,889 | 1,763,961 |
| the scene `app` on 200 by 60 cells | 15,089 | 15,162 | 4,568,573 | 4,568,645 |
| a panel of each kind on 110 by 32 cells | 3,521 | 3,527 | 631,171 | 634,411 |

The check of section 4.3 of `CLAUDE.md`:

| change | tests that failed |
|---|---|
| Remove `with_cpu()` from the refresh. | `a_sample_reports_the_cpu_time_that_this_machine_gives` and `a_second_sample_reports_the_share_of_a_busy_process` |
| Round the seconds in place of a drop of the part of a second. | `the_cpu_time_drops_the_part_of_a_second` and three more tests of the format |
| Write no spaces at the left. | `the_cpu_time_always_fills_the_planned_width` and four more tests of the format |
| Remove the limit of 99,999,999 hours. | `a_very_large_cpu_time_stops_at_the_largest_count_of_hours` and `the_cpu_time_always_fills_the_planned_width` |
| Write the minutes with one digit. | `the_cpu_time_writes_the_minutes_and_the_seconds_with_two_digits` and two more tests |
| Start the form with `h` at 2000 hours. | `the_cpu_time_of_1000_hours_or_more_writes_the_hours_and_the_letter_h` and `the_cpu_time_always_fills_the_planned_width` |
| Give the column of the sysinfo list no width. | `the_columns_state_the_widths_of_the_process_list` and `the_frame_holds_the_six_columns_in_order_with_their_widths` |
| Remove the column from the frame of `testdata`. | `the_panel_of_the_processes_shows_its_six_columns_on_a_terminal_of_110_by_32_cells` |
| Give the invented CPU time no growth. | `processes_gives_each_row_a_cpu_time_of_one_width_that_grows_with_the_day` |

## Designs that the project rejected

- **A number with a new unit, such as `duration`.** A column of numbers would
  sort, and a panel could colour it with a gradient. But the list `UNITS` in
  `thunderbox-core` and every unit function would grow. Each unit function would need a form for `H:MM:SS`, a short form, and
  a rule for the width. The owner asked for a column that shows a value. No panel
  needs the order by CPU time now. A later record can add the unit.
- **The unit `seconds` that exists.** It writes `187s` or `3.1m`, not the form
  `H:MM:SS`, and its width changes with the value.
- **A column of text with no spaces at the left.** The sheet then aligns the
  text to the left, so the colons of `0:03:07` and `12:41:09` do not stand in
  one place. The digits of a time are hard to compare.
- **The header `time`.** A column of that name means the time of a sample.
- **The header `TIME`.** The other headers are lower-case words.
- **A width that follows the longest value.** The project rule is that a number
  takes a planned width from its known range and format. A width that follows
  the value changes at a refresh.
- **A round to the nearest second.** The program `ps` and the program `top`
  drop the part of a second, so the list shows the same time as they do.
