# ADR 0158: A chart that colours each cell by its value moves by whole cells

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-07 |
| Source | new |
| Code | `Series::placed` in `crates/thunderbox-widgets/src/smallchart.rs`; `TimeSeriesPanel::place` and `TimeSeriesPanel::values_of_one_row` in `crates/thunderbox-widgets/src/timeseries.rs` |
| Tests | the tests of `crates/thunderbox-widgets/src/cell_colour_tests.rs`; `a_small_chart_of_the_normal_size_keeps_the_colour_of_each_cell` and `a_small_chart_on_the_full_screen_keeps_the_colour_of_each_cell` in `crates/thunderbox-dashboard/tests/cell_colour.rs` |
| Related | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md), [ADR 0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md) |

## Context

The owner showed two frames of one place of the panel `core charts` of the
built-in dashboard. The two frames stood one second apart. The owner wrote
`why is the colour changing? to me this is a form of jitter - this is what I
mean, not gaps`. The dots kept their places and their shape. Their colour
changed from one frame to the next. One frame showed the colour of the middle
third of the gradient. The next frame showed the colour of the low third on
some of the same dots.

A small chart of one row colours each cell by the largest value of the points
in that cell (ADR 0117). A braille cell holds 2 columns of dots. ADR 0155 put
each point of a small chart on a grid of time with one column of dots for each
step. The chart moved by one column of dots, as decision 3 of ADR 0113 states
for a chart of one series.

A reader measured the cause on the code of `main` at `26f0004`:

1. The chart of the load on the full screen is 187 cells wide, so it holds 374
   columns of dots. One column holds 120 seconds divided by 374, which is 0.32 seconds. A refresh of
   one second moves the chart by 3 columns of dots in most frames, and by 4
   columns in the other frames.
2. A move by an odd count of columns puts other pairs of columns together in
   each cell. A cell then holds other points, and it takes another value. The
   dots stay in their places, so the shape looks the same, and the colour
   changes.
3. A chart of a panel of the normal size is about 25 cells wide. One column
   holds 2.4 seconds, so the chart moves by 0 or 1 column of dots in a frame.
   Each move of 1 column puts other pairs of columns together.
4. A plot of one row of a time series panel with a gradient colours each cell
   by the same rule (ADR 0117). It moved by one column of dots too, so it had
   the same fault.
5. The plot of one row had a second fault at its left edge.
   `values_of_one_row` put each point before the plot in the first column,
   because a cast of a negative number to an unsigned number gives 0. The
   first cell then took the value of points outside the plot. The cells after
   it took that value, and the value changed with the window.

A stat tile draws its small chart with bars, and one bar holds one column of
dots. Its cells therefore cannot hold other pairs. The tile also gives its
whole chart one colour, the colour of its number (ADR 0108). The stat tile does
not have the fault.

## Decision

A chart that colours each cell by the value of its points moves by whole
cells. A cell then holds the same steps of the grid of time in each frame. It
therefore keeps its value and its colour while the window moves.

1. A small chart always moves by whole cells. `Series::placed` gives
   `TimeColumns::of` the count of the columns of dots of one cell as its group
   (ADR 0113, section "The chart on the grid"). The last column of the plot
   then ends a cell, and the step that holds the end of the window lies in the
   last cell. A bar chart holds one column of dots in each cell, so it moves as
   before.
2. A plot of one row of a time series panel with a gradient also moves by
   whole cells. `TimeSeriesPanel::place` reads the rows of the plot from the
   probe, and it takes the group of one cell for such a plot. Two other plots
   keep the move by one column of dots of ADR 0113:
   - a plot of 2 rows or more, which colours each row by its height
     (ADR 0102);
   - a plot with no gradient, which draws one colour.
3. A point before the plot gives no cell of a plot of one row its value. The
   cells before the first point of the plot take the value of the nearest point
   before the plot. The line from that point crosses those cells. A small chart
   already follows this rule (decision 5 of ADR 0155).
4. The newest cell can hold the end of the window in its first column of dots.
   Its second column then holds time after the end of the window. The chart
   draws the newest step at once, as decision 7 of ADR 0113 states.

Each other rule of ADR 0113, ADR 0117, and ADR 0155 holds. A moment keeps its
column while the window stands still. The shape moves by whole cells when the
window moves. The part of the window before the first point stays empty. ADR
0113 and ADR 0155 now name this record in their status.

## Consequences

- Each cell of a small chart and of a plot of one row with a gradient keeps
  its colour while the window moves. Only the oldest cell and the newest cell
  change, when a point leaves the plot or enters it.
- A small chart of braille or octant moves by 2 columns of dots at the least.
  A chart of 25 cells moves one cell in about 5 seconds. A chart of 187 cells
  moves 1 or 2 cells for each refresh of one second. The motion is not even,
  as ADR 0113 states for the exact step.
- The newest cell can hold no point for a moment. It then stays empty until a
  point of its time arrives. A test that counts the cells of a chart by its
  dots must leave out the newest cell. These tests now do so:
  - `a_wide_grid_chart_on_the_full_screen_draws_the_whole_window_across_its_width`
    and `a_wide_grid_chart_leaves_the_time_before_its_first_point_empty` in
    `crates/thunderbox-dashboard/tests/small_charts.rs`;
  - `the_load_chart_takes_three_quarters_of_the_charts_and_the_temperature_chart_leaves_first`
    in `crates/thunderbox/tests/default_dashboard.rs`. This test reads the
    clock of the machine. It now reads the width of a chart from the value
    after the chart. A count of the braille characters failed in 2 of 5 runs
    of the whole workspace.
- The first column of the plot is the first column of a cell. A test that puts
  a point in a known column needs a window that ends in the last column of a
  cell. The tests of the small chart in `smallchart.rs` and two tests in
  `grid.rs` now end their window one second sooner.
- Each chart of a strip panel is a time series panel. A chart of one row with
  a gradient in a strip panel therefore also moves by whole cells.
- The repair gives each moment the same dots as before. A wide chart can show
  separate columns of dots, and the owner said that those gaps are not the
  point of this request. They stay as they are.

## Measurements

The tests of `crates/thunderbox-widgets/src/cell_colour_tests.rs` draw 20
frames one second apart, with a window of 2 minutes. The made-up data holds
one point on each whole second, as the data source `sysinfo` does, with values
from 5 to 95. The chart runs from 0 to 100 with the default gradient. Each test
finds the move between two frames that changes the fewest columns of dots. It
then counts the cells whose dots stay and whose colour changes. It leaves out
the oldest cell and the newest cell.

| chart | `26f0004` | this record |
|---|---|---|
| small chart, 25 cells | 95 cells in 19 pairs: 11 or 12 in each pair with a move of 1 column, 0 in each other pair | 0 |
| small chart, 187 cells | 868 cells in 19 pairs: 49 to 54 in each pair with a move of 3 columns, 0 in each pair with a move of 4 | 0 |
| small chart, 187 cells, one point each 5 seconds | 281 cells in 19 pairs | 0 |
| plot of one row, panel of 40 cells | 136 cells in 19 pairs: 13 to 15 in each pair with a move of 1 column | 0 |

In each pair of frames before this record, the best move changed 0 columns of
dots. The dots therefore kept their places, and only the colour changed.

The plot of one row of a panel of 196 cells shows the second fault. With
decision 2 alone, it changed 3 cells in 19 pairs, each in the second cell. With
one point each 5 seconds it changed 11 cells in 19 pairs, in the cells 1 to
6. With decision 3 it changes 0 in both.

The tests of `crates/thunderbox-dashboard/tests/cell_colour.rs` drive the
runtime and the view. They draw 12 frames one second apart on an area of 266
by 43 cells, with 10 cores. They count each chart of the panel `core charts`.

| place | widest chart | `26f0004` | this record |
|---|---|---|---|
| the whole dashboard | 29 cells | 760 cells in 11 pairs | 0 |
| the full screen | 187 cells | 9,008 cells in 11 pairs | 0 |

The author took each rule out of the code in turn and ran
`nix develop -c cargo test --no-fail-fast`. Each row names one change and the
tests that failed.

| change | tests that failed |
|---|---|
| a small chart moves by one column of dots | 6: `a_small_chart_of_a_panel_of_the_normal_size_keeps_the_colour_of_each_cell`, `a_small_chart_on_the_full_screen_keeps_the_colour_of_each_cell`, `a_small_chart_moves_by_whole_cells_and_keeps_its_dots`, `a_chart_of_one_row_over_sparse_points_keeps_the_colour_of_each_cell`, and the two tests of `cell_colour.rs` |
| a plot of one row with a gradient moves by one column of dots | 2: `a_plot_of_one_row_with_a_gradient_keeps_the_colour_of_each_cell`, `a_chart_of_one_row_over_sparse_points_keeps_the_colour_of_each_cell` |
| each plot with a gradient moves by whole cells | 1: `a_plot_that_colours_no_cell_by_its_value_moves_by_one_column_of_dots` |
| each plot of one row moves by whole cells | 1: `a_plot_that_colours_no_cell_by_its_value_moves_by_one_column_of_dots` |
| a point before the plot goes in the first column | 2: `a_plot_of_one_row_with_a_gradient_keeps_the_colour_of_each_cell`, `a_chart_of_one_row_over_sparse_points_keeps_the_colour_of_each_cell` |
| the cells before the first point take the value on their right | 1: `a_chart_of_one_row_over_sparse_points_keeps_the_colour_of_each_cell` |

One mutation left no failure. The code reads the nearest point before the plot
only when that point holds a number. A hole there gives the first cells no
value. Without that check, a hole gives those cells a value that is not a
number. No line crosses a hole, so those cells hold no dot, and the panel
colours no cell that holds no dot. The two forms of the code therefore draw
the same screen.

## Designs that the project rejected

- **A round step for each cell, as the request for this work proposed.** The cell
  would take a round time, for example 5 seconds, and the chart would move by
  a whole count of steps for each refresh (ADR 0113). Fault: the step does not
  fix the pairs of columns. A refresh of one second moves a chart of 25 cells
  by 0.4 columns, so the chart still moves by an odd count of columns. A test
  of this design counted 79 changed cells for 25 cells, against 95 before. It
  counted 0 for 187 cells only because one second is 2 whole columns there,
  and only while each refresh is exactly 1,000 milliseconds. The plot would
  also show more time than the window. ADR 0155 asks for the window across the
  width, and the runtime would need to ask for more points.
- **Another value for a cell: the newest point, or the mean of the points.**
  Fault: each such value depends on the set of points in the cell, and an odd
  move still changes that set.
- **One colour for each column of dots.** Fault: a terminal cell holds one
  colour for its foreground. A braille cell draws its 2 columns in that one
  colour.
- **A small chart that moves by whole cells only when it states a gradient or
  a threshold.** Fault: the grid panel would tell the chart which rule its
  colours follow, and one key of the dashboard file would change the motion. A
  chart of one colour gains a finer motion of one column of dots, and nothing
  else.
- **A plot that hides the newest step until its cell is whole.** The newest
  cell would then never hold time after the end of the window. Fault: decision
  7 of ADR 0113 asks for the newest step at once. The chart would hide the
  newest point for up to 2.4 seconds on a chart of 25 cells.
