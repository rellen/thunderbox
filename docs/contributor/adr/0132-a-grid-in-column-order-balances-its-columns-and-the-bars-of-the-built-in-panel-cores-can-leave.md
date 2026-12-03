# ADR 0132: A grid in column order balances its columns, and the bars of the built-in panel cores can leave

| field | value |
|---|---|
| Status | Accepted. [ADR 0146](0146-a-bar-of-a-grid-that-is-too-thin-leaves-the-cell.md) replaces the rule for the bar that shrinks to a thin bar. |
| Recorded | 2026-12-03 |
| Source | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) and [ADR 0118](0118-a-part-of-a-grid-can-state-its-smallest-width.md) |
| Code | `plan` and `balanced_rows` in `crates/thunderbox-widgets/src/cells.rs`, and the bar of the panel `cores` in `crates/thunderbox/src/default.toml` |
| Tests | `ten_cells_in_column_order_take_two_columns_of_five_cells`, `sixteen_cells_in_column_order_take_three_columns_of_six_six_and_four_cells`, `seven_cells_in_column_order_take_two_columns_of_four_and_three_cells`, `one_cell_in_column_order_takes_one_column_and_one_row`, `a_column_that_holds_fewer_cells_is_the_last_column`, `cells_that_do_not_fit_still_use_every_row_in_column_order`, `a_largest_count_of_rows_holds_in_column_order`, `a_smallest_count_of_rows_holds_in_column_order`, `a_smallest_count_of_rows_above_the_area_does_not_raise_the_rows_above_the_area`, `a_smallest_count_of_columns_holds_in_column_order`, `the_choice_widest_in_column_order_still_uses_every_row`, `row_order_does_not_change_with_the_choice_fewest`, and `balanced_columns_hold_every_cell_inside_the_area_for_each_size` in `cells.rs`, `ten_cells_in_column_order_fill_two_columns_of_five_cells` and `sixteen_cells_in_column_order_fill_three_columns_of_six_six_and_four_cells` in `grid.rs`, and `the_grid_cores_balances_its_columns_on_a_terminal_of_110_by_32_cells`, `the_grid_cores_shows_16_cores_in_three_columns_on_a_terminal_of_110_by_32_cells`, `the_bars_of_the_grid_cores_stay_where_the_panel_has_room`, and `the_bar_of_the_grid_cores_states_a_smallest_width_of_0` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0121](0121-a-part-of-a-grid-can-draw-a-bar-and-the-built-in-panel-cores-is-a-grid.md), [ADR 0131](0131-a-line-between-two-columns-of-a-grid-stops-after-the-last-row-of-cells.md) |

## Context

ADR 0106 states that a grid in column order uses every row of the area before it
starts the next column. The built-in panel `cores` is 6 rows high on a terminal
of 110 by 32 cells. A machine of 10 cores then showed 6 cores in the first column
and 4 cores in the second column. The owner of the project asked for 5 and 5.

A machine of 16 cores showed a second problem. The panel had room for 2 columns
of cells that each hold a bar of 4 cells at the least. It showed 10 cores and the
note `6 cells do not fit.` The owner chose that the bar can leave: a cell drops
the room of its bar and keeps the label and the number, so that all 16 cores
show.

## Decision

### The columns balance

1. The planner chooses the count of columns as before.
2. Take column order with the choice `Fewest`, when every cell fits. The planner
   then uses the fewest rows that hold every cell in that count of columns. The
   count of rows is `ceil(count / columns)`. 10 cells in 2 columns give 5 and 5.
   16 cells in 3 columns give 6, 6, and 4.
3. When some cells do not fit, the planner uses every row, as before.
4. The limits `columns` and `rows` of the panel hold. A stated smallest count of
   rows raises the count of rows, but never above the rows that the area allows.
5. Row order does not change. The choice `Widest` does not change, so the stat
   panel draws the same buffer as before.
6. Each other rule of ADR 0106 holds. This record replaces its rule for the rows
   of a grid in column order.

The function `balanced_rows` in `cells.rs` holds rule 2 and rule 4. The planner
then counts the columns again from the rows that it chose. That count is never
larger than the count that it chose first, so each cell keeps its width.

### The bars of the panel cores can leave

The bar part of the built-in panel `cores` states `min_width = 0`. ADR 0118 and
the code already let a part of the kind `bar` state this key. Such a bar can
leave a cell. The project therefore made no change to the rule of ADR 0118. The planner counts a bar
of `min_width = 0` as 0 cells in the smallest cell. The grid can then take a third
column, and the bar takes the room that remains in each cell.

The bar does not leave a cell completely. The cell shows the bar that fits in the
room that remains. On a terminal of 110 by 32 cells, 16 cores give cells of 10
cells, and the bar is 1 cell wide. The bar leaves a cell only when no room
remains.

The limit `columns = { max = 3 }` of the panel stays. Three columns show 16 cores
on a terminal of 110 by 32 cells, so the project did not raise it to 4.

## Consequences

- The panel `cores` of the scene `app` shows 8 cores as 4 and 4, in place of 6 and
  2. The panel then holds 2 empty rows below its cells.
- A grid in column order can show fewer rows than the area holds. A reader sees
  an empty area below the cells.
- A bar of 1 cell shows the load in 8 steps. A reader can still compare two
  cores, and the number gives the exact value.
- A grid in column order with a stated smallest count of columns can take fewer
  columns than that count, as ADR 0106 states. Balanced rows do not change this
  rule.

## Measurements

The command ran the default dashboard over the data source testdata, through
`DashboardView`. The panel `cores` has 6 rows inside its border on a terminal of
110 by 32 cells. It has 8 rows on a terminal of 160 by 45 cells. The column
`cores per row` lists the count of cores in each row of the panel. A bar width is
the count of cells of one bar.

| terminal | cores | before: cores shown, cores per row, bar width | after: cores shown, cores per row, bar width |
|---|---|---|---|
| 110 by 32 | 8 | 8, 2 2 1 1 1 1, 8 | 8, 2 2 2 2, 8 |
| 110 by 32 | 10 | 10, 2 2 2 2 1 1, 8 | 10, 2 2 2 2 2, 8 |
| 110 by 32 | 12 | 12, 2 2 2 2 2 2, 7 | 12, 2 2 2 2 2 2, 7 |
| 110 by 32 | 16 | 10 and a note for 6 cells, 2 2 2 2 2, 7 | 16, 3 3 3 3 2 2, 1 |
| 160 by 45 | 8 | 8, 1 in each of 8 rows, 43 | 8, 1 in each of 8 rows, 43 |
| 160 by 45 | 10 | 10, 2 2 1 1 1 1 1 1, 16 | 10, 2 2 2 2 2, 16 |
| 160 by 45 | 12 | 12, 2 2 2 2 1 1 1 1, 15 | 12, 2 2 2 2 2 2, 15 |
| 160 by 45 | 16 | 16, 2 in each of 8 rows, 15 | 16, 2 in each of 8 rows, 15 |

- Three columns show 16 cores on a terminal of 110 by 32 cells, so the project
  kept `columns = { max = 3 }`.
- The test run before the change failed 8 new tests of the planner and of the
  grid, and 3 new tests of the built-in dashboard. One new test of the dashboard
  passed before the change, because it holds a result that does not change.
- Each mutation of the rules failed at least one test, except one:
  - the planner that never balances failed 9 tests;
  - the planner that also balances for the choice `Widest` failed 4 tests;
  - the floor of the rows that the planner ignores failed 1 test;
  - the floor that the planner does not limit to the rows of the area failed 1
    test, which the project then wrote;
  - the division that rounds down in place of up failed 10 tests;
  - the bar of the panel `cores` with no `min_width` failed 2 tests.
- The mutation that balances the columns when some cells do not fit changed no
  behaviour. The limit to the rows of the area already gives every row then, so
  the test `cells_that_do_not_fit_still_use_every_row_in_column_order` holds the
  result, and not the condition.
- The old test `sixteen_cells_in_column_order_fill_the_height_first` passes with
  the new rule, because 16 cells in a panel of 6 rows give 6, 6, and 4 with both
  rules. The project changed its name to
  `sixteen_cells_in_column_order_balance_their_columns_in_a_panel_of_6_rows`.

## Designs that the project rejected

- **The height first, as ADR 0106 chose.** 10 cores gave 6 and 4 on a terminal of
  110 by 32 cells. The second column held fewer cells than the first column by
  2, and a reader saw the difference as an error.
- **A bar that leaves a cell completely.** The rule of ADR 0118 gives the bar
  the room that remains. A second rule that drops the bar below a stated width
  would need a new key. The owner chose the key that the dashboard file has today.
