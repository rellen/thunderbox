# ADR 0133: The footprint of the program takes a short form on a narrow terminal

| field | value |
|---|---|
| Status | Accepted. [ADR 0191](0191-the-values-of-the-footprint-are-whole-numbers-of-at-most-three-digits-and-take-a-fixed-width.md) replaces the widths of the two forms. [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md) replaces the rule for the text before the footprint. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `short_footprint`, `with_footprint`, and `status_row` in `crates/thunderbox/src/main.rs`, `crates/thunderbox/tests/cli.rs`, `CLAUDE.md` |
| Tests | `the_short_form_of_the_footprint_is_the_footprint_with_no_label`, `the_short_form_draws_one_value_alone_when_the_other_value_is_not_there`, `the_short_form_of_a_number_that_the_machine_does_not_give_keeps_its_symbol`, `the_short_form_ends_at_the_last_cell_of_the_row`, `two_spaces_or_more_stand_between_the_status_text_and_the_whole_footprint`, `two_spaces_or_more_stand_between_the_status_text_and_the_short_form`, `the_whole_footprint_wins_when_it_fits_and_the_short_form_wins_when_only_it_fits`, `the_row_cuts_no_part_of_the_footprint_or_of_its_short_form`, `the_status_text_keeps_its_form_and_the_footprint_takes_the_room_that_stays`, `the_hint_of_a_row_panel_takes_its_room_before_the_footprint`, `the_form_of_the_footprint_changes_at_95_and_117_cells_and_at_107_and_129_with_a_row_panel`, `the_status_row_holds_the_status_text_and_the_whole_footprint_or_the_short_form_or_no_footprint_at_every_width_from_0_to_160`, `the_status_row_counts_cells_and_a_text_of_wide_characters_never_passes_the_row`, `the_footprint_takes_the_style_of_the_status_row`, `the_two_rows_of_the_program_at_140_100_and_70_cells`, `a_terminal_of_100_columns_shows_the_short_form_of_the_footprint_with_no_label` |
| Related | [ADR 0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md) |

## Context

ADR 0127 put the footprint of the program at the right end of the status row.
The footprint is the share of the processor and the memory that the program
takes. Its form is `thunderbox footprint: cpu 0.8%  mem 24Mi`. The status text
takes its room first, so the footprint shows only on a terminal of 117 columns
or more. A narrow terminal showed no footprint at all.

Rule 5 of ADR 0127 stated that the row writes no short form of the footprint.
The reason was that a number with no label is not clear. A reader can take
`cpu 0.8%` for the share of the whole machine.

The owner of the project answered on 2026-12-03 with the words "Short form
when narrow". The row shows the whole text when it fits. It shows
`cpu 0.8%  mem 24Mi` with no label when only that fits.

## Decision

The status row draws the footprint in one of three results. The decision holds
six rules:

1. The row first writes the status text that it writes today for that width.
   That text holds each sentence, the list of the keys, and the hint
   `enter fold`.
2. When that text, two spaces, and the whole footprint fit, the row draws the
   whole footprint: `thunderbox footprint: cpu 0.8%  mem 24Mi`.
3. Otherwise, when that text, two spaces, and the short form fit, the row draws
   the short form. The short form is the same text with no label:
   `cpu 0.8%  mem 24Mi`.
4. Otherwise the row draws no footprint.
5. The short form follows each other rule of the footprint:
   - It ends at the last cell of the row.
   - It draws one value alone when the other value is not there.
   - It cuts no part. A value that the machine does not give keeps the symbol
     `—`, so `cpu —  mem —` is a short form.
   - It takes the style of the status row.
6. Each other rule of ADR 0127 holds. This record replaces the one rule that
   the row writes no short form of the footprint.

The function `short_footprint` builds the short form from the whole footprint.
It removes the label, so one function holds the order and the words of the two
values. `StatusFacts` and `RowFacts` still hold the whole footprint, and
`with_footprint` chooses the form. The function `status_row` keeps its order.
Each step reads the whole width.

Three tests of ADR 0127 have a new name, because the old name stated the old
rule:

| the name in ADR 0127 | the name now |
|---|---|
| `two_spaces_or_more_stand_between_the_status_text_and_the_footprint` | `two_spaces_or_more_stand_between_the_status_text_and_the_whole_footprint` and `two_spaces_or_more_stand_between_the_status_text_and_the_short_form` |
| `the_row_writes_no_short_form_of_the_footprint_and_cuts_no_part_of_it` | `the_whole_footprint_wins_when_it_fits_and_the_short_form_wins_when_only_it_fits` and `the_row_cuts_no_part_of_the_footprint_or_of_its_short_form` |
| `the_status_row_holds_the_status_text_and_the_whole_footprint_or_no_footprint_at_every_width_from_0_to_160` | `the_status_row_holds_the_status_text_and_the_whole_footprint_or_the_short_form_or_no_footprint_at_every_width_from_0_to_160` |

The tests `the_status_text_keeps_its_form_and_the_footprint_takes_the_room_that_stays`,
`the_hint_of_a_row_panel_takes_its_room_before_the_footprint`,
`the_status_row_counts_cells_and_a_text_of_wide_characters_never_passes_the_row`,
`the_footprint_takes_the_style_of_the_status_row`, and
`the_two_rows_of_the_program_at_140_100_and_70_cells` keep their names. Each
one now also states the short form.

## Consequences

- A terminal of 95 columns or more shows the footprint. Before this record the
  smallest width was 117 columns.
- The short form takes 18 cells for the example values. The label and its
  space take the other 22 cells of the whole footprint.
- The footprint still never takes room from the status text. A terminal that
  has room for the list of the keys alone shows no footprint.
- A reader can take the short form for numbers of the whole machine. The owner
  of the project accepted that risk. The whole footprint shows whenever the
  room allows it.
- The loop draws a frame when the text of the footprint changes, as before.
  The short form adds no new text, so the number of frames stays the same.
- A later change to the status row must keep the order of `status_row`, and it
  must keep the choice of the form inside `with_footprint`.
- No scene of `scripts/record-demo.py` declares a data source of the kind
  `sysinfo`. The function `machine_fault` of that script stops such a scene.
  No scene therefore draws the footprint in either form, and no picture
  changes. This change records no picture.

## Measurements

The tests of the program measured each width. The values are the invented
values `cpu 0.8%` and `mem 24Mi`. A larger number makes each form wider.

| measure | cells |
|---|---|
| the whole footprint | 40 |
| the short form | 18 |
| the list of the keys | 75 |
| the list of the keys and the hint `enter fold` | 87 |
| the sentence of a held window | 93 |

This table gives the smallest width at which each form shows. The status text
is the list of the keys, with the hint `enter fold` for a dashboard that holds
a row panel:

| status text | the short form shows from | the whole footprint shows from |
|---|---|---|
| the list of the keys, for a dashboard with no row panel | 95 | 117 |
| the list of the keys and the hint, for a dashboard with a row panel | 107 | 129 |
| the sentence of a held window | 113 | 135 |

The step of CLAUDE.md section 4.3 took each rule out of the code in turn, with
the command `cargo test --no-fail-fast`. Each of the 7 changes made one test
or more fail:

| the change | tests that failed |
|---|---|
| the row draws no short form | 11 unit tests and 1 test of the program |
| `short_footprint` returns the whole footprint | 14 unit tests and 1 test of the program |
| the short form draws before the whole footprint | 10 unit tests and 1 test of the program |
| one space, and not two, stands before the short form | 10 unit tests |
| the short form does not end at the last cell | 7 unit tests and 1 test of the program |
| the short form loses its last characters | 14 unit tests |
| an empty form draws | 2 unit tests |

## Designs that the project rejected

- **The footprint wins over the last keys of the list.** The row would drop
  the end of the list of the keys to make room for the footprint. A reader
  then loses a key that the row named. ADR 0127 rejected the same cost for the
  whole footprint.
- **No short form, as ADR 0127 decided.** The footprint then needed 117
  columns. A terminal of 80 or 100 columns never showed it, and the owner of
  the project asked for a form that fits there.
