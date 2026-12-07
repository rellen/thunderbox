# ADR 0143: A short plot writes the ends of its value axis

| field | value |
|---|---|
| Status | Accepted. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the width of the column of labels. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `value_labels_for_rows` and `write_the_ends_of_a_short_plot` in `crates/thunderbox-widgets/src/timeseries.rs` |
| Tests | `a_plot_of_1_row_writes_the_top_label_alone`, `a_plot_of_2_rows_writes_the_bottom_label_and_the_top_label`, `a_plot_of_3_rows_writes_three_labels`, `a_plot_of_4_rows_writes_three_labels_and_leaves_one_row_empty`, `a_plot_of_2_rows_that_holds_four_gibibytes_writes_both_ends`, `a_plot_of_2_rows_that_holds_a_min_and_a_max_writes_both_limits`, `a_chart_of_two_series_follows_the_same_rule`, `a_diverging_plot_of_1_row_writes_the_end_of_the_upper_side_alone`, `a_diverging_plot_of_2_rows_writes_the_end_of_each_side`, `a_diverging_plot_of_3_rows_writes_the_zero_line_between_the_ends`, `the_column_of_labels_keeps_its_width_when_the_height_of_the_plot_changes`, `a_chart_with_an_axis_inside_the_plot_keeps_its_two_ends`, `a_plot_of_3_rows_draws_the_cells_of_the_chart_before_the_change`, `a_plot_of_4_rows_draws_the_cells_of_the_chart_before_the_change`, and `a_plot_of_6_rows_draws_the_cells_of_the_chart_before_the_change` in `crates/thunderbox-widgets/src/timeseries_short_tests.rs` |
| Related | [ADR 0089](0089-the-labels-of-the-axis-of-values-stand-at-the-right.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md) |

## Context

A time series panel gave ratatui three labels for its axis of values: the
value at the bottom, the value in the middle, and the value at the top. The
plot is the part of the chart that holds the data. ratatui puts the label of
index `i` of `n` labels at the row `i * (rows - 1) / (n - 1)`, counted from the
bottom row of the plot. The function `render_y_labels` of the crate
`ratatui-widgets` 0.3.2 holds that rule.

A plot of 2 rows therefore puts the label of index 1 at the row
`1 * (2 - 1) / 2 = 0`. That row is the bottom row. The middle label replaced
the bottom label, and no row held the bottom value.

The measurement: a chart of 40 by 6 cells holds a plot of 2 rows. The axis
ran from 0 to 4Gi. The top row held `4Gi`, and the bottom row held `2Gi`. No
row held `0`. A reader could not tell where the axis started.

A plot of 1 row puts all three labels in one row. The labels are drawn in
order, so the top label is the last label, and it stays. That result was
already correct. [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md)
also draws the top label alone in a plot of one row.

A diverging chart ([ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md))
already writes one label for each row of its plot with `diverging::label_rows`,
so it never had this fault. Each side of such a chart has a scale of its own,
and the zero line lies between the sides.

## Decision

The project makes these rules for the labels of the axis of values of a chart
with the axis in its full form:

1. A plot of 3 rows or more writes a label at its bottom, at its middle, and
   at its top, as before.
2. A plot of 2 rows writes the bottom label in its bottom row and the top
   label in its top row. It writes no middle label.
3. A plot of 1 row writes the top label alone. The panel gives ratatui the top
   label two times, because ratatui draws no label for a list of one label.
4. The rules hold for each kind of chart that writes this column of labels:
   a chart of one series, a chart of several series, and a chart with the
   fields `min` and `max`.
5. A diverging chart keeps the rules of ADR 0111. A plot of 1 row writes the
   end of the upper side alone. A plot of 2 rows writes two labels. The end of
   the lower side stands in the bottom row, and the end of the upper side
   stands in the top row. It writes no value 0. A plot of 3 rows writes the end
   of the lower side, the value 0, and the end of the upper side. No code
   changed for this rule, because `label_rows` held it. The tests now state it.
6. The width of the column of labels does not change with the height of the
   plot ([ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md)).
   The column takes the width of the widest of the three labels at each height.
   The panel pads the labels of a short plot to that width.
7. A chart with an axis inside the plot ([ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md))
   writes its two ends itself, and this record does not reach it. The form
   `inside with time` shares that code, so it keeps its labels.
8. A chart whose plot holds 3 rows or more draws the same cells as before.

The count of the rows of a plot does not depend on the labels of the axis of
values. The panel therefore settles the chart with three labels, as before. It
reads the rows of the plot, and it builds the parts of the chart again with the
labels for that count of rows. A chart that holds a window already holds the
cells of its plot. A chart with no window draws one probe more, and only when
its area holds 8 rows or less. The block, the axis line, and the labels of time
take at most 4 rows, so a taller area holds a plot of 3 rows or more.

## Consequences

- A person who reads a short chart sees both ends of the axis. The bottom
  value no longer disappears.
- Each other chart draws the same cells as before. Three tests hold the text of
  the chart before this change, for plots of 3, 4, and 6 rows.
- The chart of 1 row draws the same cells as before, because ratatui already
  kept the top label there.
- A later change to the number of rows that the block or the axes take must
  change the limit of 8 rows of `write_the_ends_of_a_short_plot`. The limit
  holds a margin of 2 rows.

## Measurements

- On 2026-12-03, a chart of 40 by 6 cells had an axis from 0 to 4Gi. The draw
  wrote `4Gi` in the top row and `2Gi` in the bottom row. The test
  `a_plot_of_2_rows_that_holds_four_gibibytes_writes_both_ends` failed on that
  draw. The same draw now writes `4Gi` and `0`.
- The scenes that draw a plot of 1 or 2 rows: the scene `gradient` is the only
  one. The program wrote one line for each such chart into a log during a
  record of every scene of `scripts/record-demo.py`. Only `gradient` wrote a
  line. Its panels `steps on one row` (area 40 by 4) and `steps on two rows`
  (area 40 by 6) hold the short plots. The picture `docs/media/gradient.gif`
  changed: the low chart at the left now writes `0%` in its bottom row, and it
  wrote `50%` there before.
