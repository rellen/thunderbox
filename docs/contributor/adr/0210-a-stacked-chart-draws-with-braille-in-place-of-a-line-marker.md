# ADR 0210: A stacked chart draws with braille in place of a line marker

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-22 |
| Source | A decision of the owner of the project, on 2026-12-22. |
| Code | `Marker::for_chart` in `crates/thunderbox-core/src/marker.rs`. `Dashboard::validate`, `Panel::draws_a_stack`, and `Panel::line_marker` in `crates/thunderbox-core/src/dashboard.rs`. `validate` in `crates/thunderbox-core/src/strip.rs`. `TimeSeriesPanel::marker_of`, `TimeSeriesPanel::grid_marker`, `TimeSeriesPanel::grid_subcells`, `TimeSeriesPanel::moves_by_cells_in`, and `TimeSeriesPanel::render_line` in `crates/thunderbox-widgets/src/timeseries.rs`. `StripPanel::grid_marker` in `crates/thunderbox-widgets/src/strip.rs`. `DashboardRuntime::marker_of` in `crates/thunderbox-dashboard/src/runtime.rs`. The scene `line_markers` in `scripts/record-demo.py`. |
| Tests | `a_stacked_chart_takes_braille_in_place_of_each_line_marker_and_no_other_change`, `validate_returns_an_error_for_stack_series_with_a_line_marker`, `validate_accepts_a_line_marker_of_the_top_level_with_a_panel_that_stacks`, and `validate_returns_an_error_for_a_line_marker_on_a_strip_whose_charts_all_stack` in `thunderbox-core`. `a_stacked_chart_with_a_line_marker_draws_each_cell_of_the_braille_chart`, `a_stacked_chart_with_no_series_names_the_moments_of_the_braille_chart`, `a_band_whose_edge_rounds_to_the_row_of_the_band_below_shows_with_a_line_marker`, `a_diverging_chart_does_not_stack_its_series`, `a_line_marker_reaches_each_chart_of_a_strip_that_does_not_stack`, `a_stack_and_a_line_put_one_moment_in_the_same_cell_and_share_the_time_labels`, `a_line_beside_a_stack_changes_no_column_but_the_oldest_and_the_newest`, and `a_line_of_one_row_beside_a_stack_takes_the_colours_of_the_braille_chart` in `thunderbox-widgets`. The four tests of `crates/thunderbox-dashboard/tests/marker.rs` whose names hold `stack`. `docs/contributor/mutants/0210-stacked-line-markers.toml` holds one mutant for each rule. |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0123](0123-a-chart-can-draw-its-line-with-box-drawing-characters.md), [ADR 0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md), [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md), [ADR 0170](0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md), [ADR 0205](0205-the-program-rejects-a-field-of-a-number-on-a-row-panel-and-the-field-reduce-on-a-panel-that-reduces-no-column.md) |

## Context

The markers `Line` and `HeavyLine` draw a series as one line of box drawing
characters (ADR 0123). A stacked chart drew the upper edge of each band with
them, and a lower edge won each cell that two edges shared (ADR 0140, rule 11).
One row of a line marker holds one level, and two faults followed:

1. **A band disappears.** The edges of two bands can round to one row. The lower
   edge then wins each cell of that row, and the upper band shows nothing.
2. **Corners stand with no join.** The upper band can rise for a short time and
   then fall. Its upper corners stand one row above the lower edge. Its lower
   corners lie in the row of the lower edge, and the lower edge replaces them.
   The two upper corners then stand above an unbroken line, and nothing joins
   them to it.

A reader cannot see the size of a band in either condition. The size of each
band is the purpose of a stack.

## Decision

The project draws each stacked chart with braille while its marker is `Line` or
`HeavyLine`. The decision holds these rules.

1. `Marker::for_chart` holds the rule for every part of the code. It returns
   `Marker::Braille` for a line marker of a chart that stacks. It returns each
   other marker as it is, and it returns the marker of each other chart as it
   is.
2. A stacked chart with a line marker draws each cell of the same chart with
   braille. The panel also asks its data source for the points of braille.
3. The field `stack_series` decides, and not the count of the series. A chart
   then keeps its form when a second series appears. The runtime also knows the
   field before the data source answers.
4. A diverging chart does not stack (ADR 0140), so it keeps its line marker.
5. The key `m` keeps its six steps. The field `marker` of the top level accepts
   its six texts in each dashboard.
6. `Dashboard::validate` returns an error for a time series panel that states
   both `stack_series = true` and a line marker. The panel would ignore the
   marker, and ADR 0205 rejects a field that a panel ignores.
7. The marker of a strip panel belongs to the panel, and the stack belongs to a
   chart. `Dashboard::validate` returns an error for a line marker on a strip
   panel only when each of its charts stacks.
8. The charts of a strip panel share one grid of time (ADR 0170). A strip panel
   that holds a stacked chart gives every chart the grid of braille while its
   marker is a line marker. A chart that does not stack still draws its line. It
   moves by whole cells, and each cell of its line holds the largest value of its
   2 columns of dots. The panel asks for the points of braille for each target.
   `StripPanel::grid_marker` and `Panel::draws_a_stack` read the fields of all
   the charts, and not the charts that fit. The renderer and the runtime then
   agree.

This decision replaces these rules:

- rule 11 of ADR 0140;
- the rules of ADR 0123 and ADR 0138 for the marker that a stacked chart draws
  with, and for the points that it asks for;
- the rule of ADR 0170 for the grid of time, for a strip panel that draws a line
  marker beside a stacked chart.

Each other rule of those records still holds.

## Consequences

- The method `render_line` draws no stacked chart, so it holds no order of the
  edges of a stack.
- A dashboard file that states a line marker on a stacked panel no longer loads.
  The message names the panel and the two fields. No file of the repository
  states the two together.
- A strip panel with a stack and a line asks for two times the points of the
  same panel before this record.
- The line of such a strip panel can differ from the line of the same chart
  alone, because its grid of time differs.
- A program that calls the widget reads `Marker::for_chart` when it counts the
  points of a stacked chart.
- A later change that reads the marker of a chart must read it through
  `Marker::for_chart`.

## Measurements

A test drew the two faults with a plot of 6 rows and an axis from 0 to 100, so
one row holds 20 points. The two line markers gave the same result.

| values | the screen before this record |
|---|---|
| a lower band of 32 and an upper band of 9 | Both edges round to one row. The plot holds the line of the lower band alone. |
| the upper band rises from 9 to 25 for 10 samples | The text `╭─────╮` stands one row above the unbroken line of the lower band. |

With braille, the upper band of the first row of the table fills one row of
cells.

## Designs that the project rejected

- **Characters that join two lines, such as `┴`, in a shared cell.** The corners
  of the second fault then meet the lower edge. The first fault stays: where two
  edges share a row for the whole width, one band still shows nothing.
- **The upper edge moves up one row when two edges share a row.** Each band then
  shows, but the upper edge stands in a row that is not the row of its value. The
  chart then shows a false value.
- **Each chart of a strip panel keeps the grid of its own marker.** The stack has 2
  columns of dots in each cell, and the line has 1. A round step then differs
  between the two charts. In the test of rule 8, the oldest time label read `-4m`
  with the grid of the line and `-3m` with the grid of braille. One axis of time
  cannot name the moments of both.
