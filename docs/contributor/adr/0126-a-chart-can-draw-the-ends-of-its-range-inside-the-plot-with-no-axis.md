# ADR 0126: A chart can draw the ends of its range inside the plot, with no axis

| field | value |
|---|---|
| Status | Accepted. [ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md) replaces the rule for the row of the time labels. [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `axis`. [ADR 0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) replaces rule 2 and the value `"inside with time"`. [ADR 0168](0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md) replaces the rule for the row of the bottom label of a chart that does not diverge and draws the time axis inside the plot. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `ChartAxis` and the field `Panel::axis` in `crates/thunderbox-core/src/dashboard.rs`, `TimeSeriesPanel::axis`, `parts_with_labels`, `parts_inside`, `ChartParts::draw_ends`, `ChartParts::draw_time_labels`, and `Inside` in `crates/thunderbox-widgets/src/timeseries.rs`, `DashboardRuntime::plot_dots_of` in `crates/thunderbox-dashboard/src/runtime.rs`, `crates/thunderbox-dashboard/src/view.rs`, `crates/thunderbox/src/default.toml`, `scripts/record-demo.py`, `CLAUDE.md` |
| Tests | `a_time_series_panel_reads_each_text_of_the_field_axis_and_writes_it_back`, `the_reader_rejects_a_text_of_axis_that_is_not_one_of_the_four_texts`, `validate_returns_an_error_for_axis_on_a_panel_that_is_not_a_time_series`, `validate_returns_an_error_for_value_labels_with_an_axis_inside_the_chart`, `the_form_inside_writes_the_two_ends_of_the_range_at_the_left_of_the_plot`, `the_form_inside_right_writes_the_two_ends_of_the_range_at_the_right_of_the_plot`, `the_form_inside_with_time_keeps_the_line_of_the_time_axis_over_the_whole_width`, `the_plot_takes_the_first_column_and_the_last_column_of_the_inner_area`, `each_end_reads_as_the_top_label_and_the_bottom_label_of_the_chart_full`, `a_label_and_its_space_take_the_place_that_the_form_states`, `a_label_takes_the_style_of_a_value_label_and_its_space_takes_no_style`, `a_diverging_chart_writes_the_two_ends_of_the_chart_full_and_no_label_on_the_zero_line`, `a_plot_of_one_row_draws_the_top_label_only`, `a_plot_that_is_narrower_than_its_widest_label_and_5_cells_draws_no_label`, `the_legend_stands_at_the_top_right_except_for_the_form_inside_right`, `a_panel_that_shows_a_message_draws_it_as_it_does_with_the_form_full`, `the_plot_of_a_form_draws_the_cells_that_the_chart_full_draws_in_a_plot_of_the_same_size`, `the_measurement_of_the_label_column_returns_0_for_each_form_inside_the_plot`, `no_form_writes_a_cell_outside_its_area_or_panics_at_any_size_up_to_120_by_12`, `an_axis_inside_the_plot_keeps_each_column_of_dots_while_the_window_moves`, `an_axis_inside_the_plot_changes_no_column_of_a_line_but_the_oldest_and_the_newest`, `the_two_labels_of_an_axis_inside_the_plot_do_not_move_while_the_window_moves`, `a_chart_with_an_axis_inside_the_plot_asks_for_the_exact_count_of_the_columns`, `a_chart_with_an_axis_inside_the_plot_holds_a_point_in_each_column_of_its_plot`, `a_chart_with_an_axis_inside_the_plot_gives_the_width_of_its_labels_to_no_stack`, `only_the_panel_of_the_network_states_the_axis_inside` |
| Related | [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0123](0123-a-chart-can-draw-its-line-with-box-drawing-characters.md) |

## Context

The user wrote these words: `we need an option that there is no y axis line and
the axis labels are part of the chart, and also that the only labels are range
of the yaxis`. The user then saw three sketches, named A, B, and C, and
answered `want A,B,and C - change the network to A`.

A chart of ADR 0113 keeps a column for the value labels, a line for each axis,
and a row for the time labels. A small panel gives much of its room to those
parts. A label column of 4 cells takes 5 columns of the inner area, with
the line of the value axis. The line and the labels of the axis of time take 2
rows.

## Decision

A time series panel gains the field `axis`. It holds one of four texts:

| value | what the chart draws |
|---|---|
| `"full"` | The chart of ADR 0113. This value is the default value. |
| `"inside"` | Sketch A. No axis line and no time label. The two ends stand at the left of the plot. |
| `"inside right"` | Sketch C. The same parts as sketch A. The two ends stand at the right of the plot. |
| `"inside with time"` | Sketch B. The ends of sketch A, and the line and the labels of the axis of time. |

The rules of a form other than `full`:

1. The chart draws no line of the value axis and no column of value labels.
   The plot starts at the first column inside the border, and it ends at the
   last column.
2. The forms `inside` and `inside right` draw no line and no label of the time
   axis. The plot takes every row inside the border. The form `inside with
   time` keeps the line, which runs the whole width, and the time labels.
3. The top label is the text that the top label of the label column holds in
   the form `full`. It stands in the first row of the plot. The bottom label is
   the text of the smallest value of the axis, and it stands in the last row.
   The chart draws no other value label.
4. A label starts at the first column of the plot, and one space follows it.
   The form `inside right` ends the label at the last column, and one space
   stands before it. A label and its space replace the cells of the chart, with
   their symbol and their style. The label takes the style of a value label of
   the form `full`, and the space takes no style.
5. A diverging chart writes the text of the end of the upper side at the top.
   It writes the text of the end of the lower side at the bottom. The zero line
   gets no label. Suppose that no series draws above the zero line. The upper
   side then has no end, so the chart draws no top label on a plot of 2 rows or
   more.
6. A plot of one row draws the top label only. A plot that is narrower than its
   widest label and 5 more cells draws no label.
7. The form `inside right` puts the legend at the top left. A label wins in a
   cell that a label and the legend share.
8. A panel that shows a message draws it as before.
9. The form `inside with time` writes its own time labels. ratatui puts the
   first time label at the left of the plot, and the plot now starts at the
   border. The chart therefore starts the first label at the first column of
   the plot. The other two labels keep the places that ratatui gives them.

The rules that every form keeps:

- The form `full`, and a panel that states no `axis`, draw the chart of today.
- The limits, the round ends, the gradient, the fill, the markers, and the
  rule of several series apply to the plot of the form. The grid of time takes
  the count of the columns of that plot, so the shape of ADR 0113 holds. The
  cells of the two labels do not move.
- `DashboardRuntime::plot_dots_of` gives the exact count of columns for a form
  other than `full`: the width of the panel less the border, times the columns
  of dots of one cell, for both ends of the range.
- A chart of such a form measures a label width of 0, and it reads no width
  from a stack. It therefore takes no part in the shared label width of a stack.
- `Dashboard::validate` returns an error in two cases. A panel that is not a
  time series panel states the field. A panel states `value_labels` together
  with a form other than `full`.
- The panel `network` of the built-in dashboard states `axis = "inside"`.

The project decided each label place in the code of `parts_with_labels`, which
gives ratatui no label of the value axis. ratatui then reserves no column and
draws no line for that axis. `ChartParts::draw_ends` writes the two labels
after the chart, at the cells that `plot_cells` reports.

## Consequences

- The plot gains the label column, the axis line, and for two forms two rows.
- A label hides the cells of the chart below it. A reader who needs those
  cells selects the form `full`.
- A reader gets no time label with the forms `inside` and `inside right`.
- The chart draws a diverging chart with no series above the zero line with no
  top label.
- A later change to `parts_with_labels` must keep the one place that decides
  the form. The two guards that return a label width of 0 each hold the rule of
  a stack alone. Each has its own test.
- A new picture of the scene `app` follows from the default dashboard. The
  picture of `demo.gif` grew from 194,651 bytes to 198,278 bytes, and the limit
  is 200,000 bytes. Five runs of the scene `app` gave 202,841, 201,022,
  198,278, 200,597, and 198,845 bytes. The project kept the third
  run and changed no step of the scene.

## Measurements

- The tests above, and the 4.3 mutations of the stage that wrote the code.
  A reader took each numbered rule out in turn and ran `cargo test
  --no-fail-fast`. Every rule failed at least one test. A first mutation of the
  rule of several series failed no test, and the test
  `the_plot_of_a_form_draws_the_cells_that_the_chart_full_draws_in_a_plot_of_the_same_size`
  now holds it. A guard of `view.rs` that returned the width 0 was redundant,
  because two other guards already return 0, so the project removed it.
- The sweep of widths from 0 to 120 and of heights from 0 to 12 draws each form
  with no panic, and it writes no cell outside the area.
- `cargo test --no-fail-fast` passes. The oldest release 1.88 passes with
  `--locked`.
- The scene `axis_inside` records a picture of 14,073 bytes. The picture
  `demo.gif` holds 198,278 bytes.

## Designs that the project rejected

- Two fields, one for each axis. The form with a label column and no time axis
  would be a fourth form that nobody asked for.
- The labels in the border of the panel. The title and the tees of a grid
  already use the border.
- A label that gives way to the dots of the chart. A full chart would then hide
  its range, and the reader would lose the label where it matters.
