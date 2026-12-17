# ADR 0181: A column of text can stand at the right with its header

| field | value |
|---|---|
| Status | Accepted. [ADR 0189](0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md) replaces rule 7: the column `cputime` holds numbers, so it stands at the right with no `align_right`. |
| Recorded | 2026-12-16 |
| Source | A request of the owner of the project, on 2026-12-16. |
| Code | `FieldConfig::align_right` in `crates/thunderbox-core/src/frame.rs`; `Column::align_right` and the closure `at_right` in `crates/thunderbox-widgets/src/table.rs`; the columns of `crates/thunderbox-widgets/src/top.rs`; the column `cputime` in `crates/thunderbox-source-sysinfo/src/process.rs` and in `crates/thunderbox-source-testdata/src/lib.rs` |
| Tests | `a_column_of_text_that_states_align_right_puts_its_header_and_its_text_at_the_right` and `the_dashboard_keeps_a_column_of_text_that_states_align_right_at_the_left` in `crates/thunderbox-widgets/src/table.rs`; `a_top_panel_gives_the_columns_of_the_process_list_the_widths_that_the_data_source_states` in `crates/thunderbox-dashboard/tests/panels.rs`; `the_column_cputime_holds_text_of_one_width_and_no_unit` in `crates/thunderbox-source-sysinfo/src/process.rs`; `processes_gives_each_row_a_cpu_time_of_one_width_that_grows_with_the_day` in `crates/thunderbox-source-testdata/src/lib.rs` |
| Related | [ADR 0083](0083-a-column-can-hold-identifiers.md), [ADR 0174](0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md), [ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md) |

## Context

ADR 0180 added the column `cputime` to the list of the processes. The column
holds text, such as `44:20:33`, with spaces at the left up to 9 cells. The
table panel and the top panel share one sheet. The sheet puts a column of
numbers at the right of its cells, and a column of text at the left. The header
follows the same side. The header `cputime` therefore stood at the left of its 9 cells,
and each time stood at the right:

```
cpu cputime    MemB
84%  44:20:33 874Mi
```

The owner of the project asked on 2026-12-16 to put the header at the right,
over its values.

## Decision

1. `FieldConfig` holds a new field, `align_right`. Its default is `false`.
2. A table panel and a top panel put a column of text that states
   `align_right` at the right of its cells. The header stands at the same side
   as the values.
3. A column of numbers stands at the right with or without the field, as
   before.
4. The field `left` of a panel still keeps a column at the left. It wins over
   `align_right`, as it wins over a column of numbers.
5. The field changes no rule of a cut. A text that does not fit still ends
   with a full stop, and a number still never takes a cut.
6. The top panel takes the field from the first frame that holds the column,
   as it takes the width.
7. The data sources `sysinfo` and `testdata` state `align_right` for the column
   `cputime`.

## Consequences

- The header `cputime` stands over the right end of each time:

  ```
  cpu   cputime  MemB
  84%  44:20:33 874Mi
  ```

- The text of `cputime` still holds spaces at the left. The values stand at the
  same cells as before.
- A dashboard file has no field to state `align_right`. Only a data source
  states it, as it states the width of a column.
- The count of the allocations of each frame of ADR 0176 did not change.

## Measurements

The check of section 4.3 of `CLAUDE.md`:

| change | tests that failed |
|---|---|
| The sheet ignores `align_right`. | `a_column_of_text_that_states_align_right_puts_its_header_and_its_text_at_the_right` and `a_top_panel_gives_the_columns_of_the_process_list_the_widths_that_the_data_source_states` |
| The top panel does not read the field. | `a_top_panel_gives_the_columns_of_the_process_list_the_widths_that_the_data_source_states` |
| The data source `sysinfo` does not state the field. | `the_column_cputime_holds_text_of_one_width_and_no_unit` |
| The data source `testdata` does not state the field. | `processes_gives_each_row_a_cpu_time_of_one_width_that_grows_with_the_day` and `a_top_panel_gives_the_columns_of_the_process_list_the_widths_that_the_data_source_states` |

In the first run of that check, the test
`a_dashboard_that_never_refreshes_draws_one_frame_each_second_while_nobody_acts`
of `crates/thunderbox/tests/cli.rs` failed too. That test counts the frames of
a program over 5 seconds. It passed in three runs of the change after that
check, so the failure did not come from the change. The machine ran other
builds at that moment.

## Designs that the project rejected

- **Put the header of every column of text at the right.** The columns `name`
  and `user` read best at the left, and their text has no planned width.
- **Put a column of text at the right when the column states a width.** The
  width of a column and the side of its text are two separate hints. A column
  of a fixed width can hold a name.
- **Store the CPU time as a number.** ADR 0180 records why the column holds
  text.
- **Pad the header with spaces in the data source.** The header is the name of
  the column. A dashboard file names a column by its header in the fields
  `left` and `widths`, and spaces in a name break that match.
