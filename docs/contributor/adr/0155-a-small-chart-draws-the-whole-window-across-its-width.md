# ADR 0155: A small chart draws the whole window across its width

| field | value |
|---|---|
| Status | Accepted. [ADR 0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md) replaces the rule for the move of the small chart. |
| Recorded | 2026-12-04 |
| Source | new |
| Code | `Series`, `Shown`, `draw_bars`, and `SmallChart::window` in `crates/thunderbox-widgets/src/smallchart.rs`; `GridPanel::window` and `Joined` in `crates/thunderbox-widgets/src/grid.rs`; `StatPanel::window` and `series_points` in `crates/thunderbox-widgets/src/stat.rs`; `DashboardView::render_panel` in `crates/thunderbox-dashboard/src/view.rs` |
| Tests | `a_wide_grid_chart_on_the_full_screen_draws_the_whole_window_across_its_width`, `a_wide_grid_chart_leaves_the_time_before_its_first_point_empty`, `a_wide_grid_chart_with_more_points_than_columns_draws_the_whole_window`, `a_wide_stat_tile_draws_the_whole_window_across_its_width`, `a_wide_stat_tile_leaves_the_time_before_its_first_point_empty` in `crates/thunderbox-dashboard/tests/small_charts.rs`; the tests in `crates/thunderbox-widgets/src/smallchart.rs` whose names hold `window` or `between_two_points`; `a_chart_with_a_window_draws_the_whole_window_across_its_width` and `a_chart_with_a_window_leaves_the_time_before_its_first_point_empty` in `crates/thunderbox-widgets/src/grid.rs`; `the_small_chart_with_a_window_draws_the_whole_window_across_its_width` and `the_small_chart_with_a_window_leaves_the_time_before_its_first_point_empty` in `crates/thunderbox-widgets/src/stat.rs` |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) |

## Context

The owner showed the built-in panel `core charts` on the full screen, on a
terminal of about 266 columns. Each row read `C0`, then about 75 empty cells,
then the dots of the chart of the load. The owner wrote "too much flex given to
the labels, they only need 3 chars".

A small chart is the chart of a part of a grid panel, or the chart under the
number of a stat tile. Before this record, a small chart drew one point in
each column of dots. It drew the most recent point in the last column, and it
read no moment. The count of points therefore set the time that the chart
showed, and the width of the window did not.

A reader measured the panel on an area of 266 by 43 cells, on the full screen,
through the runtime and the view:

| part of a cell | columns | width in cells |
|---|---|---|
| the label `C0` | 1 to 2 | 2 |
| the chart of the load | 4 to 190 | 187 |
| the value of the load | 192 to 195 | 4 |
| the chart of the temperature | 197 to 258 | 62 |
| the value of the temperature | 260 to 264 | 5 |

The label takes the width of its text. The empty cells therefore belong to the
chart of the load, and not to the label.

The chart of the load holds 374 columns of dots. The point limit of the panel
is 532, which is 266 cells times 2 columns of dots. The data sources give these
counts of points for a window of 2 minutes:

- The data source `sysinfo` holds one sample for each refresh. A run of 130
  seconds on one machine gave 121 points for each core. The samples stood 928
  to 1,051 milliseconds apart. The chart drew them in its last 61 cells, and
  it left the first 126 cells empty. The chart of the temperature holds 124
  columns of dots, so the same 121 points filled it.
- The data source `testdata` gives as many points as the point limit: 532. The
  chart drew the most recent 374 of them, so it showed the last 84 seconds of
  the window of 120 seconds. Nothing on the screen showed that the chart left
  out the first 36 seconds.
- The picture of the owner shows about 106 cells of dots, which is about 212
  points. The machine of the measurement gave one sample each second, on the
  full screen and on the whole dashboard. The cause of the higher count in the
  picture is not confirmed. Each count below 374 leaves the left part empty.

A stat tile had the same fault. It drew one bar for each point. A tile of 264
cells over 121 points drew bars in its last 121 cells alone.

The time series panel and each chart of a strip panel already put each point on
the column of its moment (ADR 0113 and ADR 0149). ADR 0113 left the two small
charts out. Its stage 5 tested that they keep their shape while the window
moves, and those tests passed. Those tests did not read the left edge of a
chart.

## Decision

A small chart puts each point on the column of its moment. The project gives
the chart of a grid part and the chart of a stat tile the window of the
dashboard.

1. `DashboardView` gives `Snapshot::window` to each grid panel and to each stat
   panel. `GridPanel::window` and `StatPanel::window` take it.
2. The chart takes the moment of each point from the time field of its frame.
   `TimeColumns::of` builds the exact grid of ADR 0113, with one column of dots
   for each step. The step is the width of the window divided by the count of
   the columns of dots. The step that holds the end of the window is the last
   column. The chart of one series moves by one column of dots, as decision 3
   of ADR 0113 states.
3. The oldest moment of the window stands at the left edge, and the newest
   moment stands at the right edge. A part of the window that holds no point
   stays empty. The chart of a program that started 30 seconds ago therefore
   fills only the last quarter of a window of 2 minutes.
4. A column of dots can hold several points. A chart of dots draws each of
   them, and its fill reaches the largest. A bar chart draws the largest number
   of the cell.
5. A cell with no point between two numbers that follow each other shows the
   number of the cell on its left. A chart of dots draws the line of ratatui
   across such a cell. The colour of the cell reads that number. The time
   series panel gives a cell of a plot of one row its colour by the same rule
   (ADR 0117). A bar chart draws a bar of that number. The bars then show each
   sample until the next sample.
6. No line crosses a hole. A bar chart draws the light shade `░` from the last
   number before a hole to the first number after it.
7. The chart also keeps the nearest point on each side of the row, so a line
   can enter the row and leave it. The limits of a chart that states no `min`
   or `max` read the points inside the row alone.
8. A chart keeps the rule of before in each of these conditions:
   - the panel has no window, because a program that embeds it states none;
   - the frame holds another count of moments than of points, or no time field;
   - the chart holds fewer than 2 columns of dots, so `TimeColumns::of` gives
     no grid.

   The rule of before draws the most recent points that fit, one in each
   column of dots. The most recent point then stands at the right edge.
9. The label part keeps its fixed width: the width of its widest text.

Each other rule of ADR 0113 holds. ADR 0113 now names this record in its
status for the two small charts.

## Consequences

- The count of points that a data source gives no longer sets the time that a
  small chart shows. A chart of a window of 2 minutes shows 2 minutes at any
  width and at any rate of samples.
- The point limit of a panel stays as ADR 0023 states it. The runtime asks for
  nothing new.
- The tests of stage 5 of ADR 0113 in
  `crates/thunderbox-dashboard/tests/chart_shape.rs` still pass. A chart on the
  grid keeps its shape while the window moves.
- A bar chart over sparse samples draws steps of several cells. A chart of dots
  over the same samples draws a slope between two samples.
- A frame whose moments lie outside the window draws an empty chart. The data
  source `Machine` of `crates/thunderbox-dashboard/tests/grid.rs` answered the
  moments 0 to 3,000 milliseconds after the Unix epoch for each window. It now
  answers 4 moments across the range of the request.
- A program that draws a grid panel or a stat panel with its own data calls
  `window` for this rule. A program that does not call it keeps the rule of
  before.
- The strip panel needs no change. Each of its charts is a time series panel
  with the window of the dashboard.

## Measurements

The reader drew the dashboard of
`crates/thunderbox-dashboard/tests/small_charts.rs` and the built-in dashboard
through the runtime and the view, on an area of 266 by 43 cells. The window was
2 minutes. A data source of the test gave one point each second, as `sysinfo`
does.

| case | first column of dots of the chart of the load, before | after |
|---|---|---|
| one point each second, the full screen | 130 | 4 |
| one point each second, the whole dashboard (2 columns of cells) | 30 | 4 |
| the data source `testdata`, 532 points, the full screen | 4, with the last 84 seconds alone | 4, with the whole window |
| points in the last 30 seconds alone | 176 | 144 |

The last row tells the two cases apart. The chart of 187 cells leaves
187 × 90 / 120 = 140.25 cells empty for 90 seconds with no point. The test
`a_wide_grid_chart_leaves_the_time_before_its_first_point_empty` reads 140
cells.

The test `a_wide_grid_chart_with_more_points_than_columns_draws_the_whole_window`
counts the cells that reach the top row for a load that is high in the older
half of the window. Before this record it counted 54 cells. It now counts 94,
and half of 187 is 93.5.

The test `a_wide_stat_tile_draws_the_whole_window_across_its_width` found the
first bar at column 145 before this record. It now finds it at column 1 or 2.

## Designs that the project rejected

- **Give the label less room.** The words of the owner pointed at the label.
  The label already takes the width of its text, 2 cells for `C0`. The empty
  cells belong to the chart.
- **Ask the data source for one point for each column of dots.** The data
  source `sysinfo` holds one sample for each refresh. It cannot answer more
  points than it holds. A chart that draws by the index of a point would still
  leave the left part empty.
- **Spread the points by their index across the width.** The samples stand at
  an uneven distance in time: 928 to 1,051 milliseconds. A window that the data
  covers in part would also fill the whole chart. A person could then not tell
  the start of the program from the start of the window. Each new point would
  also move every other point, so the shape would change on each refresh.
