# ADR 0117: A chart of one row colours each character by its own value

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | [ADR 0109](0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md) and [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) |
| Code | `crates/thunderbox-widgets/src/cellvalue.rs`, `SmallChart::cell_values` in `crates/thunderbox-widgets/src/smallchart.rs`, `GridPanel::draw_chart` in `crates/thunderbox-widgets/src/grid.rs`, `TimeSeriesPanel::values_of_one_row` and `render_gradient` in `crates/thunderbox-widgets/src/timeseries.rs`, `AxisGradient::color_of_short_plot` in `crates/thunderbox-core/src/gradient.rs` |
| Tests | `two_points_in_one_cell_give_the_larger_value`, `a_cell_with_no_point_has_no_value`, `the_last_cell_with_one_point_takes_the_value_of_that_point`, `the_chart_gives_the_value_of_each_cell_from_its_points`, `a_plot_of_one_row_shows_the_first_colour_at_the_left_the_middle_colour_in_the_middle_and_the_last_colour_at_the_right`, `a_plot_of_one_row_with_a_blend_mixes_the_colours_from_the_left_to_the_right`, `a_plot_of_one_row_takes_the_larger_value_of_the_points_in_a_cell`, `a_hole_in_a_plot_of_one_row_draws_no_colour`, `a_cell_that_holds_a_line_and_no_point_takes_the_colour_of_the_cell_on_its_left`, `a_plot_of_one_row_takes_the_colour_of_each_value_and_not_the_last_colour`, `a_small_chart_with_a_gradient_shows_three_colours_for_a_rise`, `a_small_chart_with_two_thresholds_shows_the_series_colour_and_then_each_threshold`, `a_small_chart_with_no_gradient_and_no_threshold_shows_one_colour`, `the_number_keeps_the_colour_of_the_newest_number_while_the_chart_shows_another_colour`, `each_marker_colours_each_character_by_its_own_value`, `a_bar_takes_the_colour_of_its_own_value`, `a_hole_keeps_its_own_colour_and_changes_the_colour_of_no_other_cell` |
| Related | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md) |

This record supersedes the rule of ADR 0109 for a plot of one row. It also
supersedes the rule of ADR 0106 for the colour of a small chart. Every other
rule of those two records stays.

## Context

Two charts were one row of cells tall, and both took one colour for the whole
chart.

- A plot of a timeseries panel with a gradient can have fewer rows than the
  gradient has colours. It then takes the last colours of the gradient (ADR
  0109). A plot of one row took the last colour. With the default gradient, the plot was
  red at each value.
- A small chart of a grid panel takes the colour of its newest number (ADR 0106).
  A past peak then showed no colour.

The author asked the user what a gradient chart of one row must show.
The user wrote: `it should flip to using the y value to set the colour of the
character`. The author then asked if the small charts of the grid follow
the same rule. The user wrote: `Yes, each character by its own value`.

## Decision

1. The value of a cell is the largest value of the points that the chart draws
   in that cell. A braille cell holds two columns of dots, so it can hold the
   points of two moments. A cell with no point is a hole, and it takes no
   colour of its own.
2. A plot of one row of a timeseries panel with a gradient colours each data
   cell. The cell takes the colour of the gradient at the value of that cell.
   A step gradient gives a step, and a blend gives a mix. The levels of the gradient
   stand on the axis, as `AxisGradient::color_at` gives them. A data cell that
   holds a part of the line and no point takes the colour of the nearest cell
   on its left. A plot of 2 rows or more keeps each rule of ADR 0102 and ADR
   0109.
3. Each cell of a small chart of a grid panel takes the colour that
   `PanelOptions::color_for` gives for the value of that cell. The colour is
   the colour of the gradient of the part, or the colour of the threshold that
   the value reaches. A value that reaches no threshold takes the series colour
   of the chart. A part with no gradient and no threshold draws one colour, as
   before. The number beside the chart keeps its rule: it takes the colour of
   the newest number.
4. `values_of_cells` in `cellvalue.rs` holds the rule of item 1, and it draws
   nothing. `SmallChart::cell_values` and `TimeSeriesPanel::values_of_one_row`
   both call it.
5. Each marker follows the rule. A small chart of one row with the marker
   `Block` draws one bar for each point. Each bar takes the colour of its own
   value.
6. A timeseries chart of two series or more draws no gradient (ADR 0102), and
   that rule stays. A diverging chart rejects a gradient (ADR 0111), so it does
   not change.
7. `AxisGradient::color_of_short_plot` returns `None` for a plot of one row,
   because that plot has its own rule.

## Consequences

- A rise shows the first colour at the left, the middle colour in the middle,
  and the last colour at the right. A chart that is always red no longer reads
  as an alarm.
- A small chart shows a past peak in the colour of that peak. The newest number
  can be lower than the peak. The number beside the chart then shows another
  colour than the peak.
- A plot of one row places each point in a column of dots as ratatui does.
  `values_of_one_row` finds the columns of the plot with a probe chart. A later
  change to the way that the chart places its points in columns must keep the
  tests of the screen above green.
- The draw of a grid panel costs more. The measurement below gives the cost.
- The rule of the stat tile (ADR 0108) does not change.

## Measurements

The author drew a grid panel of 16 cells, 110 cells wide and 8 cells tall, with
a gradient on each chart and on each number. The test ran in a release build
with 3000 draws after 200 draws of warm-up. One draw took about 66 microseconds
before this record, and about 101 microseconds after it.

The author took each rule out of the code in turn, and ran
`nix develop -c cargo test --no-fail-fast`. Each row names one change and the
count of the tests that failed.

| change | tests that failed |
|---|---|
| `values_of_cells` keeps the last point of a cell, not the largest | 4 |
| the plot of one row takes the colour of its rows, as ADR 0109 did | 8 |
| a data cell that holds no point takes no colour | 1 |
| the grid does not colour a cell | 18 |
| `color_of_short_plot` returns a colour for a plot of one row | 2 |

## Designs that the project rejected

- **The last colour for a plot of one row.** A chart that is always red reads
  as an alarm, also at a low value.
- **The colour of the newest number for the whole small chart.** A past peak
  then shows no colour.
- **The same rule for a plot of 2 rows.** The user asked for the rule at one
  row, and two rows can show two bands.
