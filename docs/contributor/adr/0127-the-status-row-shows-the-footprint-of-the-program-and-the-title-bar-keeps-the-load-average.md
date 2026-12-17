# ADR 0127: The status row shows the footprint of the program, and the title bar keeps the load average

| field | value |
|---|---|
| Status | Accepted. [ADR 0191](0191-the-values-of-the-footprint-are-whole-numbers-of-at-most-three-digits-and-take-a-fixed-width.md) replaces the form of the values. [ADR 0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md) replaces the rule for the short form. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `FOOTPRINT_LABEL`, `FOOTPRINT_GAP`, `footprint_text`, `with_footprint`, `StatusFacts`, `status_row`, `status_widget`, `UsageTexts::footprint`, `RowFacts`, `BarFacts`, `title_bar`, `draw_frame`, and `draw_loop` in `crates/thunderbox/src/main.rs`, `crates/thunderbox/tests/cli.rs`, `CLAUDE.md` |
| Tests | `the_footprint_names_the_program_and_puts_two_spaces_between_its_two_values`, `the_texts_of_one_read_give_the_footprint_with_the_share_first_and_the_memory_second`, `a_value_that_is_not_there_shows_nothing_for_that_value`, `a_footprint_with_no_value_shows_no_label`, `a_number_that_the_machine_does_not_give_keeps_its_symbol_in_the_footprint`, `a_dashboard_with_a_data_source_of_the_kind_sysinfo_shows_the_footprint`, `a_dashboard_with_no_data_source_of_the_kind_sysinfo_shows_no_footprint`, `the_footprint_ends_at_the_last_cell_of_the_row`, `two_spaces_or_more_stand_between_the_status_text_and_the_footprint`, `the_row_writes_no_short_form_of_the_footprint_and_cuts_no_part_of_it`, `the_status_text_keeps_its_form_and_the_footprint_takes_the_room_that_stays`, `the_hint_of_a_row_panel_takes_its_room_before_the_footprint`, `the_status_row_holds_the_status_text_and_the_whole_footprint_or_no_footprint_at_every_width_from_0_to_160`, `a_row_with_no_footprint_is_the_status_text_alone_cell_for_cell`, `the_status_row_counts_cells_and_a_text_of_wide_characters_never_passes_the_row`, `the_footprint_takes_the_style_of_the_status_row`, `the_two_rows_of_the_program_at_140_100_and_70_cells`, `the_load_average_leaves_the_title_bar_before_every_other_part`, `the_title_bar_holds_the_load_average_and_no_share_of_the_processor_and_no_memory`, `the_title_bar_with_no_load_average_holds_the_four_parts_of_adr_0119`, `the_form_none_gives_the_title_bar_of_adr_0119_at_every_width_from_0_to_140`, `each_form_draws_the_exact_row_at_116_cells`, `each_form_drops_the_parts_in_the_order_of_adr_0119`, `a_new_text_of_the_load_average_draws_a_frame`, `a_new_text_of_the_footprint_draws_a_frame`, `the_same_texts_of_the_usage_draw_no_frame`, `a_dashboard_that_reads_this_machine_shows_the_load_average_in_the_first_row_and_the_footprint_in_the_last_row`, `a_dashboard_that_reads_test_data_alone_shows_no_load_average_and_no_footprint` |
| Related | [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md), [ADR 0122](0122-the-title-bar-shows-the-load-average-and-the-usage-of-the-program-for-a-dashboard-that-reads-this-machine.md), [ADR 0124](0124-a-line-can-go-through-the-title-bar-and-it-follows-the-padding-of-the-titles.md) |

## Context

The user wrote these words: `put thunderbox's own cpu and mem footprint in the
footer, right aligned, with a label "thunderbox footprint:"`.

The footer is the status row, which is the last row of the screen. This record
calls the share of the processor and the memory that the program takes the
footprint of the program.

ADR 0122 put three texts in the title bar of a dashboard that declares a data
source of the kind `sysinfo`:

- the load average of the machine, for example `load 1.52 1.34 1.20`;
- the share of the processor that the program takes, for example `cpu 0.8%`;
- the memory of the program, for example `mem 24Mi`.

The first text describes the machine. The other two texts describe the program.
The title bar gave the two kinds of text no label of their own. A person could
read `cpu 0.8%` as the share of the whole machine.

The status row writes its sentences and the list of the keys from the left. Its
right end is empty on a wide terminal.

## Decision

The program shows the footprint of the program in the status row. The title bar
keeps the load average. The decision holds nine rules:

1. The share of the processor and the memory of the program leave the title
   bar. The load average stays in its place, after the refresh rate. The title
   bar holds up to five parts. The parts leave a narrow title bar in this
   order: the load average, the title, the refresh rate, and the time range.
   The time now leaves last. Each other rule of ADR 0119 and of ADR 0124 for
   the title bar stays.
2. The status row shows the footprint in this form, with two spaces between
   the two values: `thunderbox footprint: cpu 0.8%  mem 24Mi`. The label is
   always the text `thunderbox footprint:`. It is the name of the program, and
   it is not the title of the dashboard.
3. The footprint ends at the last cell of the row. Two spaces or more stand
   between the status text and the footprint.
4. The footprint draws under the condition of ADR 0122. The dashboard declares
   a data source of the kind `sysinfo`, and the reader holds a value. A value
   that is not there shows nothing. The row shows no footprint and no label
   when both values are not there.
5. The status text takes its room first. The row writes the status text of
   that width in the form that it has with no footprint. That text holds each
   sentence, the list of the keys, and the hint `enter fold`. The footprint
   draws only when the row holds that text, two spaces, and the whole
   footprint. The footprint leaves as a whole. The row cuts no part of it, and
   the row writes no short form of it.
6. The footprint takes the style of the status row.
7. A row with no footprint is the row from before this record, cell for cell.
8. The row counts cells, as `cells` of `main.rs` does. It does not count
   characters.
9. The example `crates/thunderbox-dashboard/examples/full_embed.rs` does not
   change. It showed no usage before this record, and it shows none now.

The request left five details open. The project decided them in this way:

- **A value that is not there is an empty text.** `UsageTexts` holds an empty
  text for each value of a dashboard that does not read this machine. A number
  that the machine does not give is a different case. It is `NaN`, and it keeps
  the symbol `—` that ADR 0122 gave it. The text
  `thunderbox footprint: cpu —  mem —` is an example.
- **The hint `enter fold` belongs to the status text.** The row adds that hint
  before it measures the footprint. A row that has room for only one of the
  two therefore shows the hint.
- **The footprint does not follow the title bar.** The title bar leaves a short
  terminal, and the status row stays. The status row of a short terminal
  therefore still shows the footprint, and that terminal shows no load
  average.
- **One function builds the whole row.** `status_row` takes the plain values of
  `StatusFacts` and one width. It calls `status_text`, then `with_row_key`, and
  then `with_footprint`, and it gives each of them the whole width. It draws
  nothing. `status_widget` draws the row as one text in one style.
- **The footprint is a fact of the two rows.** `RowFacts` holds the text of the
  footprint, and `BarFacts` holds the text of the load average. `OwnUsage`
  gives both from one read.

ADR 0122 still holds for each of these parts:

- the form of the three texts, and the scale of each number;
- the condition, which is a data source of the kind `sysinfo`;
- the types `UsageReader` and `Usage`, and the rule that a read lists no
  process of the machine;
- the one read each second of `OwnUsage`;
- the symbol `—` for a number that the machine does not give;
- the place of the load average, and the rule that it leaves first;
- the two repairs of that record.

This record replaces the place of the share of the processor and of the memory.
It also replaces the first two steps of the order in which the parts leave.
Six tests of ADR 0122 have a new name, because the old name stated the old
place:

| the name in ADR 0122 | the name now |
|---|---|
| `the_usage_leaves_the_title_bar_before_every_other_part_in_the_order_memory_cpu_load` | `the_load_average_leaves_the_title_bar_before_every_other_part` |
| `the_title_bar_with_the_usage_holds_each_part_at_140_110_80_and_50_cells` | `the_title_bar_holds_the_load_average_and_no_share_of_the_processor_and_no_memory` |
| `the_title_bar_with_no_usage_is_the_title_bar_of_adr_0119` | `the_title_bar_with_no_load_average_holds_the_four_parts_of_adr_0119` |
| `a_new_text_of_the_usage_draws_a_frame` | `a_new_text_of_the_load_average_draws_a_frame` and `a_new_text_of_the_footprint_draws_a_frame` |
| `the_title_bar_of_a_dashboard_that_reads_this_machine_holds_the_usage_of_the_program` | `a_dashboard_that_reads_this_machine_shows_the_load_average_in_the_first_row_and_the_footprint_in_the_last_row` |
| `the_title_bar_of_a_dashboard_that_reads_test_data_alone_holds_no_usage` | `a_dashboard_that_reads_test_data_alone_shows_no_load_average_and_no_footprint` |

CLAUDE.md section 1.5 holds the form of the footprint in a row of its own. The
row of the title bar there holds no `cpu 0.8%` and no `mem 24Mi` now.

## Consequences

- No scene of `scripts/record-demo.py` declares a data source of the kind
  `sysinfo`. The function `machine_fault` of that script stops such a scene,
  because no picture shows data of the machine that records it. No scene
  therefore draws the load average or the footprint, and no picture changes.
  This change records no picture.
- The two values need a wider terminal than before. The section Measurements
  gives the widths. A terminal of 80 columns showed neither value before this
  record, and it shows neither now.
- The load average shows at the same widths as before. The title bar is
  narrower by up to 20 cells on a wide terminal.
- The loop draws a frame when the text of the footprint changes. It also draws
  that frame when the row is too narrow for the footprint, and the frame then
  holds no new cell. ADR 0122 held the same cost for a narrow title bar. The
  text changes at most one time each second.
- A later change to the status row must keep the order of `status_row`. Each
  step reads the whole width. A step that gives `status_text` a smaller width
  makes the footprint take room from a sentence.
- A row that holds a sentence can show the footprint and no list of the keys.
  The row of a held window at 135 cells is an example. `status_text` drops the
  list of the keys for that width, as it did before this record.

## Measurements

The tests of the program measured each width. The values are the invented
values `cpu 0.8%` and `mem 24Mi`. A larger number makes the footprint wider.

| measure | cells |
|---|---|
| the footprint `thunderbox footprint: cpu 0.8%  mem 24Mi` | 40 |
| the list of the keys | 75 |
| the list of the keys, two spaces, and the footprint | 117 |
| the list of the keys, the hint `enter fold`, two spaces, and the footprint | 129 |
| the sentence of a held window, two spaces, and the footprint | 135 |

This table gives the smallest width that shows each text, for the title
`thunderbox`, the range `now-2m to now`, and the refresh rate `refresh 1000 ms`.
The built-in dashboard draws the form `corners`:

| text | form of the title bar | before this record | after this record |
|---|---|---|---|
| the load average | `none` | 77 | 77 |
| the load average | `corners` | 85 | 85 |
| the share of the processor | `none` | 87 | 117 |
| the share of the processor | `corners` | 96 | 117 |
| the memory | `none` | 97 | 117 |
| the memory | `corners` | 107 | 117 |

The step of CLAUDE.md section 4.3 took each rule out of the code in turn, with
the command `cargo test --no-fail-fast`. Each of the 17 changes made one test
or more fail. For two of the changes, one test alone failed, and it was the test
`a_dashboard_that_reads_this_machine_shows_the_load_average_in_the_first_row_and_the_footprint_in_the_last_row`
of `crates/thunderbox/tests/cli.rs`. Those two changes sit in `draw_loop`. One
gave the title bar the two values again, and one gave the status row no
footprint. No unit test reaches `draw_loop`. That test runs the program in a
pseudo-terminal, and it holds both rules alone.

## Designs that the project rejected

- **The footprint at the left of the status row.** The status text and the list
  of the keys start at the left, and a reader finds them there. A footprint at
  the left moves each sentence to the right by 42 cells, and it moves again
  when a number gets one more digit.
- **A short form of the footprint for a narrow row.** The request asks for the
  label by its words. A number with no label is not clear. A reader can take
  `cpu 0.8%` for the share of the whole machine. The footprint therefore leaves
  as a whole.
- **The title of the dashboard as the label.** The numbers describe the
  program, and they do not describe the dashboard. A dashboard with the title
  `machine` would get the label `machine footprint:`. A reader would then take
  the two numbers for numbers of the whole machine. The label therefore names
  the program.
