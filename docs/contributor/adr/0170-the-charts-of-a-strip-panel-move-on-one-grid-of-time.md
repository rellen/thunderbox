# ADR 0170: The charts of a strip panel move on one grid of time

| field | value |
|---|---|
| Status | Accepted. [ADR 0210](0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md) replaces the rule for the grid of time of a strip panel that draws a line marker beside a stacked chart. |
| Recorded | 2026-12-08 |
| Source | The owner of the project wrote "ram and swap were not aligned, seems like they update at an offset" on 2026-12-08. |
| Code | `TimeSeriesPanel::whole_cells`, `TimeSeriesPanel::moves_by_cells_in`, and `TimeSeriesPanel::place` in `crates/thunderbox-widgets/src/timeseries.rs`; `StripPanel::charts_on_one_grid` and `chart_areas` in `crates/thunderbox-widgets/src/strip.rs` |
| Tests | `a_stack_and_a_chart_of_one_series_end_in_the_same_column_of_dots_in_every_frame`, `a_chart_of_one_row_with_a_gradient_and_a_chart_of_one_series_end_in_the_same_column`, `a_strip_of_charts_of_one_series_keeps_its_buffer`, and `a_time_series_panel_that_stands_alone_keeps_its_buffer` in `crates/thunderbox-widgets/src/strip_tests.rs`; `the_charts_ram_and_swap_of_the_built_in_panel_end_in_the_same_column_of_dots` in `crates/thunderbox-dashboard/tests/strip_grid.rs` |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md), [ADR 0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md), [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) |

## Context

The owner looked at the right end of the panel `memory` of the built-in
dashboard in a terminal. The owner wrote "ram and swap were not aligned, seems
like they update at an offset".

A reader found the cause in the code of `main` at `207b1d0`:

1. Each chart of a strip panel is a time series panel. It puts its points on a
   grid of time of its own (`settle` and `place`, decision 3 of ADR 0113).
2. A chart of two series or more moves by whole cells, because two series can
   draw in one cell. A cell of the braille marker holds 2 columns of dots. ADR
   0158 adds a plot of one row with a gradient to the charts that move by whole
   cells.
3. A chart of one series moves by one column of dots.
4. The chart `ram` of the built-in dashboard stacks four series, so it moves by
   whole cells. The chart `swap` holds one series, so it moves by one column of
   dots. In about half of the frames, the newest points of the two charts stand
   one column of dots apart. The two charts move at different moments.
5. A strip panel already gives its charts one label column and one axis of
   time (ADR 0149 and ADR 0161). It did not give them one grid of time.

## Decision

Charts that share one axis of time share one grid of time.

1. A strip panel gives every chart that it draws the same group. The group is
   the coarsest group of those charts. When one chart moves by whole cells,
   every chart of the strip moves by whole cells. `StripPanel::charts_on_one_grid`
   asks each chart that the panel draws whether it moves by whole cells in its
   own area (`TimeSeriesPanel::moves_by_cells_in`). It then gives the answer
   `any` to each chart (`TimeSeriesPanel::whole_cells`).
2. Every chart of the strip then puts one moment in one column of dots in each
   frame, and the charts move at the same moments. The newest column of dots of
   each chart is the same column.
3. A strip panel whose charts all move by one column of dots keeps that step.
   Its screen does not change.
4. A time series panel that stands alone keeps the rule of ADR 0113 and ADR
   0158.
5. The runtime asks the data source for the points of the width of the plot
   (ADR 0023). This record changes no width, so ADR 0023 holds.
6. The label measurement of the strip panel
   (`StripPanel::measure_label_width_in`) uses the same rule. A round step then
   names the same first moment in the measurement and in the draw.

The charts that a strip panel does not draw take no part in the answer. A chart
that leaves for lack of rows does not make the other charts move by whole
cells.

Each other rule of ADR 0113, ADR 0149, ADR 0158, and ADR 0161 holds.

## Other places with several charts on one axis of time

- The grid panel and the stat tile draw small charts. A small chart always moves
  by whole cells (decision 1 of ADR 0158), so every small chart of a grid
  already shares one rule of the group. The small charts of a grid hold no
  common axis of time, and their widths can differ. This record does not
  change them.
- A stack of time series panels that share one width (ADR 0039) draws each
  panel on its own grid. Those panels hold one axis of time each, and a person
  reads them as separate charts. This record does not change them. The question
  stays open for a later record.

## Consequences

- A strip panel with a stack and a chart of one series moves the chart of one
  series by whole cells. That chart loses half of its steps. It moves one cell
  at a time, as the stack does.
- A strip panel whose charts all hold one series keeps its screen.
- The cost of a draw rises a little. The panel asks each chart that it draws
  for the rule, and a chart of one row with a gradient draws one probe for it.

## Measurements

The test `a_stack_and_a_chart_of_one_series_end_in_the_same_column_of_dots_in_every_frame`
draws 20 frames one second apart. Before this record, the two charts ended in
two columns of dots in frame 2, and the test failed. The panel `memory` of the
built-in dashboard, at 110 by 30 cells, failed in the same way in
`the_charts_ram_and_swap_of_the_built_in_panel_end_in_the_same_column_of_dots`.

The author took each rule out of the code in turn and ran
`nix develop -c cargo test --no-fail-fast -p thunderbox-widgets -p thunderbox-dashboard`.

| change | tests that failed |
|---|---|
| the strip never asks for whole cells | 3: the stack test, the gradient test, and the test of the panel `memory` |
| a chart of two series does not count as a chart that moves by whole cells | 2: the stack test and the test of the panel `memory` |
| a plot of one row with a gradient does not count | 1: the gradient test |
| `place` ignores the rule that the strip gives | 3: the stack test, the gradient test, and the test of the panel `memory` |
| the strip gives the rule to the measurement and not to the drawn chart | 3: the stack test, the gradient test, and the test of the panel `memory` |
| every strip moves by whole cells | 1: `a_strip_of_charts_of_one_series_keeps_its_buffer` |
| every time series panel moves by whole cells | 9, among them `a_time_series_panel_that_stands_alone_keeps_its_buffer` |

## Designs that the project rejected

- **Every chart of every kind moves by whole cells.** A chart of one series
  alone would lose half of its steps, and its motion would be coarser. The
  fault shows on a time series panel that stands alone, which has no second
  chart to align with. A strip of charts of one series has no fault to repair.
  The test `a_time_series_panel_that_stands_alone_keeps_its_buffer` holds this
  rule.
- **Every chart of every strip moves by one column of dots.** A stacked chart
  and a chart with a gradient need whole cells, so that each cell keeps its
  shape and its colour (ADR 0113 and ADR 0158). The stack would jitter again.
