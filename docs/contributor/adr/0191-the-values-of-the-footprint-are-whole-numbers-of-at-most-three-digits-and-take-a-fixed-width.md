# ADR 0191: The values of the footprint are whole numbers of at most three digits and take a fixed width

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | The owner of the project sent a picture of the right end of the status row, which read `cpu 16.6%  mem 32.1Mi`. The owner wrote "ensure that [the footprint] is fixed width and integer cpu and memory values displayed (three sig figs)" on 2026-12-18. |
| Code | `UsageTexts::new`, `at_left`, `CPU_CAP`, `CPU_VALUE_CELLS`, and `MEM_VALUE_CELLS` in `crates/thunderbox/src/main.rs`, `CLAUDE.md` |
| Tests | The tests `a_share_of_the_processor_above_one_core_keeps_its_value_up_to_999_percent`, `a_share_of_the_processor_above_999_percent_shows_as_999_percent`, `a_share_of_the_processor_below_half_a_percent_shows_as_0_percent`, `the_share_takes_4_cells_and_the_memory_takes_5_cells_for_each_value`, `a_value_that_stays_alone_keeps_its_cells`, `the_three_parts_of_the_usage_follow_the_form_of_the_title_bar`, and `a_number_that_the_machine_does_not_give_shows_the_symbol_of_a_missing_number` in `crates/thunderbox/src/main.rs`. The tests of the module `footprint_tests` hold the widths of the two forms. The file `docs/contributor/mutants/0191-the-values-of-the-footprint.toml` holds one mutant for each rule. |
| Related | [ADR 0122](0122-the-title-bar-shows-the-load-average-and-the-usage-of-the-program-for-a-dashboard-that-reads-this-machine.md), [ADR 0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md), [ADR 0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md), [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md), [ADR 0173](0173-a-panel-can-write-its-legend-values-as-whole-numbers-of-at-most-three-digits.md) |

## Context

The footprint of the program is the share of the processor and the memory that
the program takes. The status row shows it at its right end. ADR 0127 gave it
the form `thunderbox footprint: cpu 0.8%  mem 24Mi`. The share had one decimal
place, and the memory had one decimal place below 100 of a letter.

The footprint changes at each refresh. Its text therefore changed its width.
The text `cpu 16.6%` takes 9 cells, and the text `cpu 9.9%` takes 8 cells. The
footprint ends at the last cell of the row, so its start moved. The owner saw
the numbers move, and asked for a fixed width and whole numbers of at most
three digits.

The owner chose the rule of ADR 0173. That rule writes a legend value as a
whole number of at most three digits, with the letter of its scale. The
formatter `NumberFormat` holds the rule, and it takes the field `decimals` with
the value 0.

## Decision

The footprint writes each value as a whole number of at most three digits, and
each value takes a fixed number of cells. The decision holds seven rules:

1. The share of the processor and the memory use the formatter of ADR 0173.
   The program gives it the value 0 for the decimal places. The program keeps
   no second copy of the rule.
2. The value of the share takes 4 cells, as `999%` does. The value of the
   memory takes 5 cells, as `999Mi` does. A shorter value has spaces at its
   left. The text `cpu  17%  mem  32Mi` is an example.
3. The share is never more than 999 percent. The program can use more than one
   core, and a share above 999 percent shows as `999%`. A share that rounds to
   1000 shows as `999%` too. The widest share is `999%`.
4. A share below one half of one percent shows as `0%`, with spaces at its
   left: `cpu   0%`.
5. The memory follows the IEC rule of ADR 0173. A number takes the next letter
   when its rounded text reaches 1000. A memory of 999.6 `Mi` therefore shows as
   `1Gi`, and the value never takes four digits. A memory below 1 `Ki` shows
   as a number with no letter, for example `512`.
6. A number that the machine does not give keeps the symbol `—`, and it takes
   the same cells as the other values: `cpu    —  mem     —`.
7. A value that is not there still shows nothing. The value that stays keeps
   its own cells, so `thunderbox footprint: cpu  17%` holds the same cells for
   the share as the footprint of two values.

The widths of the two forms change:

| form | example | cells before | cells now |
|---|---|---|---|
| the whole footprint | `thunderbox footprint: cpu  17%  mem  32Mi` | 40 | 41 |
| the short form | `cpu  17%  mem  32Mi` | 18 | 19 |

The label and the gap of two spaces stay as they were. The widest text of each
form is `thunderbox footprint: cpu 999%  mem 999Mi` and
`cpu 999%  mem 999Mi`, and both take the same cells as the example. The two
forms take the same cells at each refresh. The footprint never moves, and the
text at its left never moves.

## Consequences

- ADR 0127 stated the form of the values in its rule 2 and in its example.
  This record replaces that form. Every other rule of ADR 0127 stays.
- ADR 0133 stated the widths 40 and 18, and the widths of the terminal that
  follow from them. This record replaces those widths. The whole footprint
  needs one more cell than before, and so does the short form. A terminal that
  is one cell too narrow for a form shows the next form, as the rule of ADR
  0133 states.
- The title bar keeps the load average with two decimal places. This record
  does not change it.
- A later change to the formatter of ADR 0173 changes the footprint too. The
  constants `CPU_VALUE_CELLS` and `MEM_VALUE_CELLS` state the planned width,
  and the tests of the widths fail when the formatter writes more cells.
- The value of the memory shows no decimal place, so a change of less than 0.5
  `Mi` does not show. The owner chose that loss of detail.

Three tests have a new name, because the old name stated the old rule. The
older records keep the old name:

| the old name | the name now |
|---|---|
| `a_share_of_the_processor_above_one_core_keeps_its_value` | `a_share_of_the_processor_above_one_core_keeps_its_value_up_to_999_percent` |
| `the_form_of_the_footprint_changes_at_114_and_136_cells_and_at_126_and_148_with_a_row_panel` | `the_form_of_the_footprint_changes_at_115_and_137_cells_and_at_127_and_149_with_a_row_panel` |
| `the_status_row_holds_the_status_text_and_the_whole_footprint_or_the_short_form_or_no_footprint_at_every_width_from_0_to_160` | `the_status_row_holds_the_status_text_and_the_whole_footprint_or_the_short_form_or_no_footprint_at_every_width_from_0_to_220` |

## Designs that the project rejected

- **Three significant figures with a decimal point.** The share would read
  `16.6%` and `9.94%`, and the memory would read `32.1Mi`. A decimal point
  keeps the digits, but the value takes a different number of cells, because
  the point moves with the size of the number. A fixed width needs the
  worst-case width, and `999.9Mi` is wider than the legend values of ADR 0173.
  The owner did not choose this design.
- **A whole share and three figures of memory.** The share would read `17%`, and
  the memory would read `32.1Mi`. The two values would follow two rules, and the
  footprint would still change its width when the memory changes its letter.
  The owner did not choose this design.
- **No cap on the share.** A share of 1000 percent or more needs a fourth cell.
  A share that high is rare, because it needs ten busy cores. The footprint
  would move for that case alone, which breaks the rule of the fixed width. The
  project takes a cap, and `999%` is the widest text.
- **Spaces at the right of a value.** The value would start at the same cell,
  but the digits would not stand under each other. The gap before the next
  label would change. Spaces at the left keep the units at the same cells.
