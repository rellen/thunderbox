# ADR 0146: A bar of a grid that is too thin leaves the cell

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | [ADR 0132](0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md) |
| Code | `Slot::leaves_when_thin`, `SMALLEST_DRAWN_BAR`, and `spread_widths` in `crates/thunderbox-widgets/src/grid.rs`, and the comment of the panel `cores` in `crates/thunderbox/src/default.toml` |
| Tests | `a_bar_with_the_smallest_width_0_draws_at_a_width_of_3_cells`, `a_bar_with_the_smallest_width_0_leaves_the_cell_at_a_width_of_2_cells`, `a_bar_with_the_smallest_width_0_leaves_the_cell_at_a_width_of_1_cell`, `a_bar_with_the_smallest_width_0_draws_nothing_at_a_width_of_0_cells`, `a_bar_that_leaves_the_cell_takes_its_gap_with_it`, `the_other_bars_take_the_room_of_a_bar_that_leaves`, `a_bar_with_a_stated_smallest_width_of_1_or_more_keeps_its_cells`, `a_bar_that_states_no_smallest_width_still_takes_4_cells`, `a_bar_with_the_smallest_width_0_leaves_one_by_one_from_the_narrowest`, `of_two_thin_bars_of_one_width_the_bar_at_the_right_leaves`, `of_two_thin_bars_of_two_widths_the_narrower_bar_leaves_first`, `a_bar_that_states_a_width_keeps_it_even_when_it_also_states_the_smallest_width_0`, and `a_bar_part_takes_at_least_four_cells_unless_it_states_a_smaller_width` in `crates/thunderbox-widgets/src/grid.rs`, and `the_grid_cores_draws_16_cores_as_a_label_and_a_number_with_no_bar` and `the_bars_of_the_grid_cores_stay_where_the_panel_has_room` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0118](0118-a-part-of-a-grid-can-state-its-smallest-width.md), [ADR 0121](0121-a-part-of-a-grid-can-draw-a-bar-and-the-built-in-panel-cores-is-a-grid.md) |

## Context

[ADR 0132](0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md)
gave the bar part of the built-in panel `cores` the key `min_width = 0`. The
report of that change found that the bar shrinks and does not leave. A machine
of 16 cores on a terminal of 110 by 32 cells gives each cell 10 cells. The label
takes 3 cells, the value takes 4 cells, and two gaps take 2 cells, so each bar
was 1 cell wide. A bar of 1 cell shows the load in 8 steps, and a reader cannot
compare two cores by it. The owner of the project answered on 2026-12-03 with
the words "Bar leaves below 3 cells".

## Decision

1. A part of the kind `bar` that states `min_width = 0` and takes a share of the
   room draws only when its width is 3 cells or more. Below that width it
   leaves the cell, and its gap leaves with it.
2. The other parts take the room of that bar by the rules of
   [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md)
   and [ADR 0118](0118-a-part-of-a-grid-can-state-its-smallest-width.md). The
   function `spread_widths` shares the room again without the bar. A bar that
   stays after the other parts took the room keeps its place.
3. The function removes one bar each time. It removes the narrowest bar first.
   Of two bars of the same width, the bar at the right leaves first, as
   ADR 0118 states for the parts of the smallest width 0. A bar can reach 3 cells
   or more after another bar left, and it then stays.
4. The planner does not change. It counts a bar of `min_width = 0` as 0 cells,
   so the count of columns and of rows stays as before. The rule acts where the
   cell draws, in the function `spread_widths`, which is the place where ADR 0118
   decides that a part leaves.
5. A bar that states `min_width` of 1 or more keeps the rule of before. A bar
   that states no `min_width` keeps the smallest width 4. A chart that states
   `min_width = 0` keeps its small widths, because the owner asked for the bar
   alone. A bar that states a `width` ignores `min_width`, so the rule does not
   reach it.
6. The constant `SMALLEST_DRAWN_BAR` holds the number 3. No key of the dashboard
   file changes the number.
7. This record replaces the rule of
   [ADR 0132](0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md)
   that a bar of `min_width = 0` shrinks to the room that remains. Each other
   rule of ADR 0132 holds. The rules for the balance of the columns, and the
   limit `columns = { max = 3 }`, stay as they are.

## Consequences

- A machine of 14 or 16 cores on a terminal of 110 by 32 cells shows its
  cores as a label and a number, with no bar. The bar needs a cell of 12 cells
  for a label of 3 cells.
- A cell that holds no bar leaves 2 cells empty at its right end, because the
  gap of the bar leaves with it. The cell keeps its width, and the other parts
  do not move to fill the cell.
- A program that embeds `GridPanel` with `GridPart::Bar { min_width: Some(0), .. }`
  sees the new rule at once. A program that wants the old rule states
  `min_width: Some(1)`.
- The scene `app` holds 8 cores. The cells there are 16 cells wide and the bars
  keep 8 cells, so the picture of that scene does not change by this record.

## Measurements

The command ran the default dashboard over the data source testdata, through
`DashboardView`. The panel `cores` has 6 rows inside its border on a terminal of
110 by 32 cells. It has 8 rows on a terminal of 160 by 45 cells. A bar width is
the count of cells of one bar, and `none` means that no bar stands in the cell.
The columns `before` hold the result of the same code with the rule switched off.

| terminal | cores | before: bar width | after: bar width |
|---|---|---|---|
| 110 by 32 | 8 | 8 | 8 |
| 110 by 32 | 10 | 8 | 8 |
| 110 by 32 | 12 | 7 | 7 |
| 110 by 32 | 14 | 1 | none |
| 110 by 32 | 16 | 1 | none |
| 160 by 45 | 8 | 43 | 43 |
| 160 by 45 | 10 | 16 | 16 |
| 160 by 45 | 12 | 15 | 15 |
| 160 by 45 | 16 | 15 | 15 |
| 160 by 45 | 32 | 6 | 6 |

- A cell of 16 cores on 110 by 32 cells is 10 cells wide. The label takes 3
  cells, the gap takes 1 cell, and the value takes 4 cells. The bar and its gap
  are absent, so 2 cells stay empty at the right.
- A cell of 8 cores on 110 by 32 cells is 16 cells wide. The label takes 2
  cells, the bar takes 8 cells, the value takes 4 cells, and two gaps take 2
  cells.
- 14 cores and 16 cores both take three columns on 110 by 32 cells, so the cell
  is 10 cells wide for both.
- The tests of this record failed against the code of before. The first run of
  the tests of `grid.rs` that start with `a_bar` failed 5 tests.
- Seven mutations each failed at least one test. The counts of the failed tests
  were:
  - no bar leaves, which is the code of before: 9;
  - the limit 2 in place of 3: 5;
  - the limit 4 in place of 3: 3;
  - every bar leaves, and not only a bar of `min_width = 0`: 2;
  - the bar at the left leaves first when two bars have one width: 1;
  - a bar with a stated `width` also leaves: 1;
  - the widest bar leaves first in place of the narrowest: 1.
  The mutations of the order and of the stated `width` first failed no test. The
  project then wrote the tests `of_two_thin_bars_of_one_width_the_bar_at_the_right_leaves`
  and `a_bar_that_states_a_width_keeps_it_even_when_it_also_states_the_smallest_width_0`.
  The counts above are the counts after that change.
- The old test `a_bar_part_takes_at_least_four_cells_unless_it_states_a_smaller_width`
  held the width 1 for a bar of `min_width = 0`. It now holds the whole cell for
  the other bar, and it holds the width 1 for a bar that states `min_width = 1`.
- The old test `the_bars_of_the_grid_cores_stay_where_the_panel_has_room` now
  holds the case of 12 cores as well.

## Designs that the project rejected

- **A key for the width where a bar leaves.** The owner chose the number 3, and
  no dashboard asked for another number. A key can come later, with its own
  record.
- **The rule in the planner.** The planner counts the smallest cell before the
  cell shares its room. It cannot tell a bar of 2 cells from a bar of 3 cells. The rule belongs where the cell shares its room.
- **The same rule for a chart.** A chart of 1 or 2 cells still shows a trend,
  and ADR 0118 states it as a result that a person wants. The owner asked for
  the bar alone.
