# ADR 0142: A chart can write its time labels in the line of the axis of time

| field | value |
|---|---|
| Status | Accepted. [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `time_labels`. [ADR 0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) replaces rules 1, 2, and 3. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the label column of a chart with the time labels in the line. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `TimeLabelPlace`, `ChartAxis::draws_the_axis_of_time`, the field `Panel::time_labels`, and the two checks of `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`; `TimeSeriesPanel::time_label_place`, `labels_in_the_line`, `parts_with_labels`, `parts_inside`, `ChartParts::chart`, `ChartParts::draw_ends`, `ChartParts::draw_in_the_line`, and `places_in_the_line` in `crates/thunderbox-widgets/src/timeseries.rs`; one line of `crates/thunderbox-dashboard/src/view.rs`; `crates/thunderbox/src/default.toml` |
| Tests | the tests of `crates/thunderbox-widgets/src/timeseries_in_line_tests.rs`; `a_chart_with_the_time_labels_in_the_line_keeps_each_column_of_dots_while_the_window_moves`, `a_line_with_the_time_labels_in_the_line_changes_no_column_but_the_oldest_and_the_newest`, and `the_line_of_the_axis_of_time_and_its_labels_do_not_move_while_the_window_moves` in `crates/thunderbox-widgets/src/timeseries_steady_tests.rs`; `a_time_series_panel_reads_each_text_of_the_field_time_labels_and_writes_it_back`, `a_panel_that_states_no_time_labels_writes_no_field`, `the_reader_rejects_a_text_of_time_labels_that_is_not_one_of_the_two_texts`, `validate_returns_an_error_for_time_labels_on_a_panel_that_is_not_a_time_series`, `validate_returns_an_error_for_time_labels_with_an_axis_that_draws_no_axis_of_time`, `validate_accepts_time_labels_with_each_axis_that_draws_an_axis_of_time`, and `only_the_axis_full_and_the_axis_inside_with_time_draw_an_axis_of_time` in `crates/thunderbox-core/src/dashboard.rs`; `a_chart_with_the_time_labels_in_the_line_asks_for_the_columns_of_the_same_plot` in `crates/thunderbox-dashboard/src/runtime.rs`; `a_chart_with_the_time_labels_in_the_line_keeps_the_width_that_its_stack_gives` in `crates/thunderbox-dashboard/tests/align.rs`; the tests of `crates/thunderbox-dashboard/tests/time_labels_in_line.rs`; `only_the_panel_cpu_states_the_time_labels_in_the_line` and `the_panel_cpu_writes_its_time_labels_in_the_line_of_its_axis_of_time` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0036](0036-each-label-of-the-time-axis-states-its-distance-from-now.md), [ADR 0065](0065-no-panel-cuts-a-number.md), [ADR 0070](0070-each-panel-draws-inside-the-intersection-of-its-area-and-the-buffer.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md) |

## Context

The user wrote these words: `investigate, plan, design, and build option for
x-axis labels to be on the same character line as the x-axis (to save a line)
and opt into that for the cpu panel`.

A chart of the form `full` draws the line of the axis of time in one row. It
draws the time labels in the row below it. The form `inside with time` of ADR 0126
does the same. The two rows cost 2 of the rows of a panel. The panel `cpu` of
the built-in dashboard holds 6 rows inside its border, so its plot holds 4 rows.

ratatui reserves the row of the line and the row of the labels together. It
reserves both rows for an axis that holds a label, and neither row for an axis
that holds no label. It also measures the first time label when it sets the
width of the label column.

The code of today gives each label below the line a place of a fixed width.
ratatui cuts a label that is wider than its place. An exploration at the widths
from 8 to 40 cells measured this order. The middle label loses cells first,
because its place is the narrowest: `-2m    -1now` at 16 cells. The last label
loses cells next: `-2m   1ow` at 12 cells, and `-2m  w` at 8 cells. The first
label stands in the label column, so it stays longest.

## Decision

A time series panel gains the field `time_labels`. It holds one of two texts:

| value | what the chart draws |
|---|---|
| `"below"` | The labels stand in a row below the line of the axis of time. This value is the default value, and it draws the chart of today. |
| `"in the line"` | The labels stand in the line of the axis of time. The row below the line belongs to the plot. |

The type is `TimeLabelPlace` of `thunderbox-core`, and the builder of the widget
is `TimeSeriesPanel::time_label_place`. The method name differs from the field
name, because the method `time_labels` of the widget already selects the text
of a label.

### The rules of the field

1. The forms `full` and `inside with time` read the field. The forms `inside`
   and `inside right` draw no axis of time.
2. `Dashboard::validate` returns an error in two new cases:
   - A panel that is not a time series panel states `time_labels`.
   - A panel states `time_labels` and the axis `inside` or `inside right`.
     The value `"below"` gets this error too, because the field changes
     nothing on such a panel. The field `value_labels` follows the same rule.
3. The widget ignores the place for a form that draws no axis of time.

### The rules of the row of the line

4. The line of the axis of time stands in the last row inside the border. The
   plot takes every row above it.
5. The form `full` keeps the corner `└` in the column of the value axis. One
   space stands after the corner, and the first label starts in the second
   column of the plot. A minus sign beside the corner would read as a part of
   the line, and `-2m` would read as `2m`.
6. The form `inside with time` has no corner. Its first label starts in the
   first column of the plot, next to the border. Rule 9 of ADR 0126 gives the
   same place.
7. The last label ends in the last column of the plot, next to the border.
8. The middle label stands in the middle of the plot. The width of the plot
   less the width of the label gives a difference. The label starts at the
   first column of the plot plus half of that difference.
9. One space stands between a label and each cell of the line beside it. The
   space replaces a cell of the line, and it takes no style. A minus sign then
   never touches a cell of the line.
10. A label takes the style of a time label below the line. The line and the
    corner keep the style of the axis, and ratatui draws them.

### The rules of a label that does not fit

11. A label needs its own cells and its spaces inside the columns of the plot.
    A label and its spaces share no cell with another label and its spaces.
12. When the three labels do not fit, the middle label leaves. When the first
    and the last label do not fit, the last label leaves. When the first label
    does not fit alone, it leaves too, and the line stands alone. This order is
    the order of the code of today. No label is cut (ADR 0065).

### The rules of the height

13. The chart lays out its parts as the chart of today lays them out in an area
    that is one row taller:

    | rows inside the border | below the line | in the line |
    |---|---|---|
    | 1 | a plot of 1 row | a plot of 1 row, with no line and no label |
    | 2 | a plot of 1 row, and the labels with no line | a plot of 1 row, and the line with the labels |
    | 3 or more | a plot of the rows less 2, the line, and the labels | a plot of the rows less 1, and the line with the labels |

    A plot never has 0 rows.

### The rules that every part keeps

14. The text of each label comes from `axis_labels`, which the labels below the
    line also use. These rules therefore reach the labels in the line with no
    other code:
    - the distance from the present moment (ADR 0036);
    - the clock labels of a held window;
    - the following mode (ADR 0093);
    - the round step (ADR 0113).
15. The label column keeps the width of the form below the line. It still
    counts the first time label. The plot therefore keeps its columns in each
    mode of the window. `measure_label_width`, `measure_label_width_in`, the
    shared width of a stack in `view.rs`, and `DashboardRuntime::plot_dots_of`
    do not change.
16. A window that moves by one step moves each column of the plot by one step,
    and it changes no other column (ADR 0113). The labels and the line stand in
    fixed cells, so they do not move while the window follows the clock.
17. Take a chart with the labels below the line, in a panel one row taller. The
    plot of the same chart with the labels in the line equals the plot of that
    chart. That rule holds for each marker, the fill, a gradient, several
    series with their legend, a diverging chart, a window, and a round step:
    - The diverging chart puts its zero line in the middle of the taller plot
      (ADR 0111).
    - The gradient colours each row of the taller plot.
    - The legend stands at the top right of the plot. ratatui shows a legend
      that fits a quarter of the plot, so a taller plot can show a legend that
      the form below hides.
    - The ends of ADR 0126 stand in the first row and in the last row of the
      taller plot.
18. A panel that states no field, or the value `"below"`, draws the chart of
    today. Its code takes no new step.
19. The panel draws inside its area (ADR 0070).
20. The panel `cpu` of the built-in dashboard states `time_labels = "in the
    line"`. Its plot holds 5 rows in place of 4.

### How the code holds the rules

`parts_with_labels` decides the place in one step: `labels_in_the_line`.
`ChartParts` then holds the three time labels in its field `in_line`.

- `ChartParts::chart` gives ratatui a copy of the block with no bottom border.
  ratatui then puts its row of time labels on the row of the border, and the
  line on the last row inside the border. ratatui still reads the first time
  label, so the label column keeps its width.
- Every chart of the panel goes through `ChartParts::chart`: the probe of
  `plot_cells`, each scratch buffer, and the real chart. Each part of the code
  that reads the rows of the plot therefore reads the taller plot.
- `ChartParts::draw_ends` is the last step of each such chart. It first calls
  `ChartParts::draw_in_the_line`. That method writes the cells that the block
  draws into the last row of a blank buffer. It then writes each label that
  `places_in_the_line` places.

## Consequences

- The plot gains one row in each panel with 3 rows or more inside its border.
- A held window gives the label column the width of a clock label less 1
  cell, as the form below does. That column holds blank cells beside the
  value labels, because the clock label now stands in the line. Rule 15 keeps
  the columns of the plot the same in both forms.
- The labels in the line show fewer labels than the labels below the line in
  a narrow panel, because no label is cut. The form below cuts a label.
- The bottom row of the panel holds the cells that the block draws into a blank
  buffer. A program that draws into a buffer that holds old cells gets the
  bottom border of a blank buffer there.
- A later change to `ChartParts::chart` must keep the one place that removes
  the bottom border. A later change to a path of `render` must end that path
  with `ChartParts::draw_ends`, or the panel draws no bottom border.
- ADR 0126 states that the form `full` and a panel that states no `axis` draw
  the chart of today. It also places the time labels of the form `inside with
  time` below the line. This record replaces that rule for the row of the time
  labels. Each other rule of ADR 0126 holds.
- The pictures of the scene `app` change, because the panel `cpu` states the
  field. The new scene `time_labels` shows the field.

## Measurements

- The red run: the stage that wrote the tests first added the type and a
  builder that did nothing. 9 of the 17 tests of
  `timeseries_in_line_tests.rs`, 3 steady tests, 2 tests of the core, 1 test of
  `time_labels_in_line.rs`, and 2 tests of the built-in dashboard failed. The
  other tests held rules that the code already kept.
- The 4.3 mutations of CLAUDE.md: a reader took each rule out in turn and ran
  `cargo test --no-fail-fast`. Every rule failed at least one test, with two
  findings:
  - A middle label that shared a cell with the last label, and no cell with
    the first label, failed no test. The test
    `the_places_of_the_labels_follow_the_widths_that_the_rule_states` now
    holds a wide last label.
  - The value `"below"` that drew the labels in the line failed 58 tests of
    the code of today, and it did not fail
    `a_panel_that_states_the_labels_below_the_line_draws_the_chart_of_today`.
    That test compared two panels that took the same path. It now compares
    the exact rows of today too.
- The branch of `render_diverging` for a chart with no plot calls
  `ChartParts::draw_ends`, and no test reaches it. A temporary panic in that
  branch passed every test of `thunderbox-widgets`, with two sweeps of every
  width from 0 to 120 and every height from 0 to 12. The project keeps the
  call, so that such a chart draws its bottom border.
- A sweep draws each form with the labels in the line at each width from 0 to
  120 and at each height from 0 to 12. It draws with no panic, and it writes no
  cell outside the area.

## Designs that the project rejected

- **New values of `axis`.** Two values, such as `"full, time in the line"` and
  `"inside with time in the line"`, would double each form that draws an axis
  of time. A later form with an axis of time would need another value.
- **The labels in the bottom border of the panel.** The border is the frame of
  the panel, and it holds no part of the chart today. A label in the bottom
  border stands in the row above the title of the next panel of a stack. A
  reader can then read it as a part of that panel. A panel that a person selects
  draws its border in another colour, and the labels would change colour with
  it. ADR 0126 rejected the border for the ends of the range for a reason of
  the same kind: other parts already use the border.
- **A first label that touches the corner (`└-2m──`).** The minus sign stands
  beside the arm of the corner, and it reads as a part of the line.
- **A first label that ends at the corner and replaces it.** That place keeps
  the columns of the labels of today. The value axis then ends with no corner,
  and the two lines of the axes do not meet.
- **Labels with no space beside the line (`──-1m──`).** The minus sign of
  `-1m` joins the line, and a reader reads `1m`.
- **The places of ratatui, with a cut label.** The form below cuts a label in a
  narrow panel, as `-1now` shows. ADR 0065 forbids a cut number.
- **A label column that counts the value labels alone.** A held window would
  give the plot of the form in the line 3 more columns than the form below. The
  shared width of a stack, `measure_label_width`, and the request of
  `plot_dots_of` would then need a rule of their own for the place.
- **A plot that ratatui draws with no labels of the axis of time, and a line
  that the panel draws itself.** ratatui then measures no first time label, so
  the label column changes width. The panel would also need its own corner and
  its own line, which ratatui already draws.
