# ADR 0122: The title bar shows the load average and the usage of the program for a dashboard that reads this machine

| field | value |
|---|---|
| Status | Superseded by [ADR 0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md) for the place of the share of the processor and of the memory. Every other part stays Accepted. |
| Recorded | 2026-12-01 |
| Source | [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md) |
| Code | `UsageTexts`, `OwnUsage`, `BarFacts`, `title_bar`, `cells`, `end_text`, and `range_text` in `crates/thunderbox/src/main.rs`, `UsageReader` and `Usage` in `crates/thunderbox-source-sysinfo/src/usage.rs`, `crates/thunderbox/tests/cli.rs`, `CLAUDE.md` |
| Tests | `the_three_parts_of_the_usage_follow_the_form_of_the_title_bar`, `a_share_of_the_processor_above_one_core_keeps_its_value`, `a_number_that_the_machine_does_not_give_shows_the_symbol_of_a_missing_number`, `a_dashboard_with_a_data_source_of_the_kind_sysinfo_shows_the_usage`, `a_dashboard_with_no_data_source_of_the_kind_sysinfo_shows_no_usage`, `a_dashboard_with_one_data_source_of_the_kind_sysinfo_among_others_shows_the_usage`, `the_usage_is_read_at_most_one_time_each_second`, `the_usage_is_read_again_when_the_clock_moves_back`, `a_reader_that_is_off_reads_nothing_and_shows_nothing`, `the_usage_leaves_the_title_bar_before_every_other_part_in_the_order_memory_cpu_load`, `the_title_bar_with_the_usage_holds_each_part_at_140_110_80_and_50_cells`, `the_title_bar_with_no_usage_is_the_title_bar_of_adr_0119`, `the_title_bar_counts_cells_and_a_wide_title_never_passes_the_row`, `the_line_of_a_wide_title_splits_after_the_title`, `a_range_with_a_fixed_start_and_a_live_end_names_the_start_on_the_clock`, `a_range_with_a_live_start_and_a_fixed_end_names_the_end_on_the_clock`, `a_range_with_one_fixed_end_names_no_raw_milliseconds`, `a_new_text_of_the_usage_draws_a_frame`, `the_same_texts_of_the_usage_draw_no_frame`, `a_read_gives_finite_numbers_or_missing_numbers_and_a_memory_above_zero`, `the_title_bar_of_a_dashboard_that_reads_this_machine_holds_the_usage_of_the_program`, `the_title_bar_of_a_dashboard_that_reads_test_data_alone_holds_no_usage` |
| Related | [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md), [ADR 0120](0120-the-process-list-shows-the-user-of-each-process.md) |

## Context

The user wrote these words: `the title bar could also have load avg and the cpu
and mem that thunderbox instance itself is using`.

ADR 0119 gave the program a title bar with four parts. The crate
`thunderbox-source-sysinfo` is the one crate that reads this machine, through
the crate `sysinfo` in version 0.38.4. The program depends on that crate for the
data source of the built-in dashboard, and it holds no direct dependency on
`sysinfo`.

The review of ADR 0119 left two notes. The width of the title bar counted
characters, so a title of wide characters could pass the row. A range with one
fixed end and one live end showed raw milliseconds. This record repairs both,
because it changes the same function.

## Decision

The title bar gets three parts. They stand after the refresh rate and before
the time now:

- `load 1.52 1.34 1.20`, the load average of the machine for 1, 5, and 15
  minutes, with two decimal places;
- `cpu 0.8%`, the share of the processor of this process, with one decimal
  place. The value is the share of one core, as the column `cpu` of the process
  list states it, so it can pass 100;
- `mem 24Mi`, the memory of this process, in bytes on the IEC scale in the short
  form. The program writes it with `NumberFormat`.

The three parts show only when the dashboard declares a data source of the kind
`sysinfo`. A dashboard that reads test data alone or Prometheus alone shows the
title bar of ADR 0119 with no change. The numbers describe this machine, and
such a dashboard does not show this machine.

`thunderbox-source-sysinfo` gains the public types `UsageReader` and `Usage`.
The reader refreshes one process, which is the process of the caller, with the
call `refresh_processes_specifics` and `ProcessesToUpdate::Some`. It reads the
load average with `System::load_average`. It never lists the processes of the
machine. `UsageReader::new` refreshes the process one time, so the first read
reports a share since that call. A number that the machine does not give is
`NaN`, and the program writes it as the symbol `—`.

The program holds one `OwnUsage`. It reads in the place where it builds the
facts of the title bar, and it reads at most one time each second. A wake inside
the second reuses the last texts. The three texts are facts of a frame in
`BarFacts`. They change at most one time each second, so they add no frame to
the one frame each second of ADR 0119.

The parts leave a narrow row in this order: the memory, the share of the
processor, and the load average. Then the order of ADR 0119 follows: the title,
the refresh rate, and the time range. The function cuts no part.

The two repairs:

- `title_bar` counts cells with the width that ratatui gives a text, and it
  does not count characters. A title of wide characters no longer passes the
  row.
- A range with one fixed end writes that end on the clock, with the letters
  `UTC`, as the held window does. The text `14:00:00 UTC to now` is an example.

CLAUDE.md section 1.5 holds the new labels in the row of the title bar.

## Consequences

- No scene declares a data source of the kind `sysinfo`, so no picture changes.
- The program draws one more frame each second at most. It draws that frame
  when a text of the usage differs from the text of the second before. The share
  of the processor changes often.
- The title bar of the built-in dashboard is wider by up to 50 cells.
- The three numbers come from the machine that runs the program. A dashboard of
  other machines therefore never shows them as numbers of those machines.

## Measurements

The program was a release build. The machine ran no other heavy task.

| measure | value |
|---|---|
| one read of `UsageReader`, median of 200 reads | 171 microseconds |
| one read, fastest | 28 microseconds |
| one read, slowest | 3.3 milliseconds |
| `UsageReader::new` | 119 microseconds |

The program ran 10 seconds in a pseudo-terminal of 110 by 32 cells, with the
built-in dashboard. Each row is the median of three runs:

| measure | before | after |
|---|---|---|
| processor time | 1.99 percent | 2.10 percent |
| frames | 22 | 27 |

The extra frames come from the text of the share of the processor, which differs
from one second to the next.

## Designs that the project rejected

- **The three parts for each dashboard.** A picture would then hold data of the
  machine that records it. A dashboard of other machines would also show the
  numbers of this machine.
- **A direct dependency of the program on the crate `sysinfo`.** One crate reads
  the machine, and the program keeps that rule.
- **The numbers through a query of the data source and the runtime.** The title
  bar is a row of the program, and it must not wait for a set of queries.
