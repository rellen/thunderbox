# ADR 0131: A line between two columns of a grid stops after the last row of cells

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | [ADR 0125](0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md) |
| Code | `draw_lines` in `crates/thunderbox-widgets/src/grid.rs` |
| Tests | `the_sketch_a_stops_the_line_after_the_last_row_of_cells`, `the_line_stands_in_the_last_row_of_cells_when_that_row_holds_fewer_cells_than_columns`, `the_line_stops_after_the_last_row_of_cells_in_column_order`, `the_sketch_d_stops_the_line_and_the_crossings_after_the_last_row_of_cells`, `the_sketch_b_keeps_the_line_in_each_row_so_that_it_reaches_the_border`, `the_sketch_g_keeps_the_line_in_each_row_so_that_it_reaches_the_frame`, `a_line_between_two_columns_does_not_stand_in_a_row_below_the_last_cell`, and `the_grid_of_the_core_charts_draws_a_line_between_two_columns_of_cells` |
| Related | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) |

## Context

ADR 0125 states that a line between two columns stands in each row of the grid
area, also in a row that holds no cell. The panel `core charts` of the built-in
dashboard is six rows high inside its border. A machine of 8 cores fills 4 of
those rows with 4 rows of cells. The line then ran through the 2 empty rows
below the last cell, and it separated nothing there.

The owner of the project saw the picture of the scene `app`. The owner chose
that the line stops after the last cell.

## Decision

The grid panel stops a line between two columns after the last row that holds a
cell. These rules apply.

1. Take a panel with `columns` true and with `join` and `outer` both false. A
   line between two columns stands in each row from the first row of cells to
   the last row that holds a cell. It stands in no row below that row.
2. The last row that holds a cell can hold fewer cells than there are columns.
   The line stands in that row too.
3. With `rows` also true, the line also stands in each row of a line between
   two rows of cells, where the character `┼` stands. The line ends at the last
   row of cells.
4. With `join` or `outer` true, the line stands in each row of the grid area, as
   ADR 0125 states. It then reaches the border or the frame.
5. Each other rule of ADR 0125 holds.

The function `draw_lines` chooses the last row. It takes the largest bottom of
the rectangles of the cells, so the rule holds in row order and in column order.

This record replaces the rule of ADR 0125 for the rows of a line between two
columns. The status cell of ADR 0125 and the table of the README state this.

## Consequences

- The picture of the scene `app` shows a panel `core charts` whose line stops
  after the last row of cells. The scenes `grid` and `grid_borders` draw the
  same panel with other data, and the project compares each picture again.
- A reader who adds `join` or `outer` to a panel gets the line in each row, as
  before. The two keys state that the line must reach the border or the frame.
- A panel that is taller than its cells shows an empty area below the cells. The
  area now holds no line, so the reader sees where the cells end.
- The planner is not changed. Only the code that draws the line changes.

## Measurements

- The test run before the change failed 4 new tests. The two tests of the keys
  `join` and `outer` passed, because those rules do not change.
- Five mutations of `draw_lines` each failed at least one test:
  - the line in every row;
  - the line that stops one row early;
  - the line that ignores `join`;
  - the line that ignores `outer`;
  - the line that reads the first cell alone.
- The old test `a_line_between_two_columns_stands_in_a_row_that_holds_no_cell`
  held the rule that this record replaces. The project replaced it with
  `a_line_between_two_columns_does_not_stand_in_a_row_below_the_last_cell`.

## Designs that the project rejected

- **The line through every row, as ADR 0125 chose.** Below the last cell the line
  separates nothing. The picture of the panel `core charts` of 8 cores showed
  two rows of a line that no cell stood beside.
