# ADR 0168: The time axis can stand inside the plot, on the zero line of a diverging chart

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-08 |
| Source | The owner of the project wrote "network needs to have an x axis with labels in line with the axis - I want the labels to occlude the plot at that point (like inside y-axis labels) (this should be an opt-in option)" on 2026-12-08. |
| Code | `TimeLabelPlace::Inside` and the field `Panel::time_labels` in `crates/thunderbox-core/src/dashboard.rs`; `TimeSeriesPanel::reserves_the_rows_of_the_axis_of_time`, `TimeSeriesPanel::draws_the_axis_of_time_inside`, `TimeSeriesPanel::counts_the_first_time_label`, `parts_with_labels`, `render_no_series`, `render_in`, `AxisInside`, `ChartParts::draw_ends`, `ChartParts::row_of_the_axis_inside`, and `ChartParts::draw_the_axis_inside` in `crates/thunderbox-widgets/src/timeseries.rs`; `StripPanel::time_rows` and the render of `StripPanel` in `crates/thunderbox-widgets/src/strip.rs`; the panel `network` in `crates/thunderbox/src/default.toml`; the scene `time_labels` in `scripts/record-demo.py` |
| Tests | the tests of `crates/thunderbox-widgets/src/timeseries_time_inside_tests.rs`; `a_strip_with_the_time_axis_inside_draws_it_on_the_zero_line_of_the_last_chart_alone` and `the_last_chart_draws_the_axis_over_its_last_row_and_keeps_its_text_no_data` in `crates/thunderbox-widgets/src/strip_tests.rs`; the fourth pair of `INSIDE_FORMS` in `crates/thunderbox-widgets/src/timeseries_steady_tests.rs`; `a_time_series_panel_reads_each_text_of_the_field_time_labels_and_writes_it_back`, `the_reader_rejects_a_text_of_time_labels_that_is_not_one_of_the_four_texts`, and `validate_accepts_each_text_of_time_labels_with_each_text_of_axis` in `crates/thunderbox-core/src/dashboard.rs`; `validate_accepts_each_text_of_time_labels_with_an_axis_inside_a_strip` in `crates/thunderbox-core/src/strip_tests.rs`; `a_chart_with_the_time_axis_inside_the_plot_asks_for_the_columns_of_the_place_none` in `crates/thunderbox-dashboard/src/runtime.rs`; `the_place_inside_draws_the_time_axis_over_the_last_row_of_the_plot` in `crates/thunderbox-dashboard/tests/time_labels_in_line.rs`; `only_the_panels_cpu_and_user_and_system_and_memory_state_the_time_labels_in_the_line`, `the_panel_network_draws_its_time_axis_on_its_zero_line_at_the_size_of_the_scene_app`, and `the_full_screen_keeps_the_time_axis_of_the_panel_network_on_its_zero_line` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) |

## Context

The panel `network` of the built-in dashboard states `axis = "inside"` and
`time_labels = "none"`. It draws a diverging chart (ADR 0111): the download
above the zero line, and the upload below it. The panel shows no time axis, so
a reader cannot tell the age of a spike.

The owner asked for a time axis with its labels in the line, as an option. The
labels must hide the plot where they stand, as the value labels of
`axis = "inside"` hide it (ADR 0126 rule 4). The owner then saw two sketches.
The owner chose the time axis on the zero line of the diverging chart:

```text
╭network────────────────────╮
│100/s ⣀⣠⣤⣶⣿⣶⣤⣀      ⣀⣠⣤⣀  │
│⣀⣤⣶⣿⣿⣿⣿⣿⣿⣿⣿⣶⣤⣀⣀⣠⣤⣶⣿⣿⣿⣿⣶⣤│
│-2m ──────── -1m ────── now│
│⠉⠛⠿⣿⣿⣿⠿⠛⠉⠉⠉⠛⠿⣿⠿⠛⠉⠉⠛⠿⣿⣿⠿⠛│
│100/s ⠉⠛⠿⠟⠉        ⠉⠛⠉     │
╰───────────────────────────╯
```

These facts decided the design:

- A diverging chart splits its rows with `diverging::side_rows`. A plot with
  an odd count of rows gives the row in the middle to the upper side. The
  zero line lies at the bottom of the last row of the upper side.
- The panel `network` holds 5 rows inside its border in the `app` scene, on
  a terminal of 110 by 32 cells. Its upper side holds 3 rows.
- The labels in the line of ADR 0142 already hold the rules of the places,
  the spaces, and the order in which a label leaves (`places_in_the_line`).
- A cell of a terminal holds one symbol. A label therefore replaces whole
  cells, and no dot of the chart stays visible under a label.

## Decision

1. **The value.** The field `time_labels` gains the text `"inside"`. The type
   is `TimeLabelPlace::Inside`. The value is opt-in. A panel that states no
   `time_labels`, or one of the three older texts, draws the screen of today.
2. **The layout.** The chart takes the layout of the value `"none"`. ratatui
   gets no time label, so it reserves no row for the time axis. The plot takes
   every row inside the border. The label column of the form `full` counts no
   time label, as the column of `"none"` and of `"in the line"` does (rule 5
   of ADR 0161). The plot therefore takes the columns of the value `"none"`.
3. **The row of the axis.** The chart writes the line of the time axis and the
   time labels over one row of its plot:
   - A diverging chart takes the last row of its upper side. That row holds
     the zero of the upper side, and the label of the value 0 of the form
     `full`. A plot with an odd count of rows puts the axis in the middle, and
     each side shows the same count of rows. A plot with an even count of rows
     shows one row less on the upper side.
   - Each other chart takes the last row of its plot.
4. **The cells of the row.** Each cell of the row inside the columns of the
   plot takes one of three forms. It is the symbol `─` in the style of the
   axis, a cell of a label, or a space. The cell keeps no dot and no colour of
   the data. A space takes no style, and a label takes the style of a time
   label. The data of that row is hidden.
5. **The labels.** The labels are the labels of `axis_labels`, as for the
   other places. `places_in_the_line` places them, with the rules 7 to 12 of
   ADR 0142. A label never cuts another label. The forms `inside` and
   `inside right` start the first label at the first column of the plot.
6. **The form `full`.** The first label starts one cell after the first column
   of the plot. The line of the value axis takes the tee `├` in the row of the
   axis, so the two axes meet. One space stands between the tee and the first
   label, as rule 5 of ADR 0142 puts one space after the corner.
7. **The value labels.** No value label of the forms `inside` and
   `inside right` stands in the row of the axis. The two ends stand in the
   first row and in the last row of the rows that the axis leaves:
   - A diverging chart keeps its ends in the first row and in the last row of
     the plot.
   - A chart that does not diverge writes its bottom label in the row above
     the axis.
   - ADR 0126 rule 6 applies to the rows that the axis leaves. One such row
     holds the top label alone.

   The form `full` writes its value labels in its label column, so no label
   moves.
8. **Short plots.** The axis never hides the whole plot or a whole side:

   | rows of the plot | a chart that does not diverge | a diverging chart |
   |---|---|---|
   | 1 | no time axis | no time axis |
   | 2 | the axis in row 2, the top label in row 1 | no time axis |
   | 3 | the axis in row 3, the top label in row 1, the bottom label in row 2 | the axis in row 2, the top label in row 1, the bottom label in row 3 |

   A chart with no room for the axis draws the chart of `"none"`.
9. **A strip panel.** The axis takes no row under the last chart
   (`StripPanel::time_rows` returns 0). The last chart writes the axis over its
   own plot, with rule 3. The other charts draw no time axis (ADR 0149).
10. **A chart with no series.** A strip chart with no series writes `no data`
    in the middle row of its plot. When the axis stands in that row, the text
    stands one row higher. Only a plot of 2 rows puts the axis there.
11. **The width.** The plot takes the columns of the value `"none"`. The
    label column of the value `"below"` also holds the first time label less
    one cell, so its plot can be narrower. A held window writes a clock label
    of 8 characters. The column of a share then holds 7 cells below the line,
    and 4 cells with the axis inside the plot.
    `DashboardRuntime::plot_dots_of` reads each place other than `"below"` in
    the same way (rule 13 of ADR 0161). It therefore asks for the columns of the
    place `"none"`, and ADR 0023 holds with no new rule.
12. **The built-in dashboard.** The panel `network` states
    `time_labels = "inside"` in place of `"none"`.
13. **The code.** `TimeSeriesPanel::draws_the_axis_of_time` read "ratatui
    reserves the rows of the time axis". Its name does not fit a value that
    draws a time axis and reserves no row. The method is now
    `TimeSeriesPanel::reserves_the_rows_of_the_axis_of_time`, and the method
    `TimeSeriesPanel::draws_the_axis_of_time_inside` answers for the new
    value.

This record adds a fourth text to rule 2 and rule 6 of ADR 0164. Each other
rule of ADR 0164 holds. This record also replaces rule 3 of ADR 0126 for one
case: the row of the bottom label of a chart that draws the time axis inside
the plot. The case holds only for a chart that does not diverge. Each other
rule of ADR 0126 holds. Each rule of ADR 0142 holds.

## Consequences

- The cost: the row of the axis hides its data. On the panel `network` of the
  `app` scene, that row holds the smallest values of the download. A reader
  who needs that row selects another place.
- A label hides whole cells, so the hidden part of a row is a whole number of
  cells. The value labels of `axis = "inside"` follow the same rule.
- On a chart that does not diverge, the bottom label names the lower end of
  the axis. It stands one row above the row of that end.
- A chart of the form `full` can have more columns than the same chart with
  the labels below the line. This happens when the first time label is the
  widest text of the column, as for the labels in the line (ADR 0161).
- The error text of an unknown text of `time_labels` lists four texts:
  ``expected one of `below`, `in the line`, `none`, `inside` ``.
- The scene `app` changes, because the panel `network` draws a time axis. The
  scene `time_labels` gains a fourth chart, so its terminal holds 107 columns
  in place of 80. Each chart then keeps a width of about 27 cells.
- A later change to the split of `diverging::side_rows` moves the axis with
  it. A later change to `places_in_the_line` changes the labels of both places.
- A later path of `render` must end with `ChartParts::draw_ends`, as ADR 0142
  states, or the chart draws no axis inside its plot.

## Measurements

**The red run.** The stage that wrote the tests first added a stub of three
parts:

- the variant `TimeLabelPlace::Inside`, with no name in the file;
- a strip that gave it 2 rows;
- a widget that drew it as `"below"`.

`cargo test --no-fail-fast` then failed 19 tests. Two tests of the widgets
passed, because the labels below the line met their checks. The stage made
both tests stricter, and both then failed. The red run therefore holds 21
tests:

- 4 tests of the core;
- 12 tests of the widgets;
- 1 test of the runtime;
- 1 test of `time_labels_in_line.rs`;
- 3 tests of the built-in dashboard.

**The test check.** A reader took each rule out of the code in turn, as
section 4.3 of `CLAUDE.md` states, and ran `cargo test --no-fail-fast`:

| rule taken out | tests that failed |
|---|---|
| the value `"inside"` reserves no row | 15 |
| the chart writes the axis | 12 |
| a diverging chart takes the last row of its upper side, and not the first row of its lower side | 6 |
| a diverging chart does not take the last row of its plot | 7 |
| a plot of 1 row draws no axis | 2 |
| a diverging plot of 2 rows draws no axis | 2 |
| the bottom label leaves the row of the axis | 8 |
| a cell of the line keeps no colour of the data | 0, then 1 |
| the form `full` writes a tee | 5 |
| the form `full` keeps one space before the first label | 4 |
| the axis holds the labels | 12 |
| a space stands beside each label | 6 |
| a strip gives the axis no row | 1 |
| the last chart of a strip draws the axis | 2 |
| `no data` leaves the row of the axis | 1 |
| a chart of the form `full` that does not diverge takes the last step | 6 |
| the file accepts the text `"inside"` | 60 |
| the panel `network` states `"inside"` | 3 |
| the tee stays out of the border | 4 |
| a chart with no axis of time ignores the value | 3 |
| the label column of the form `full` counts no time label (ADR 0161) | 1 |
| the runtime reads the value `"inside"` as a place other than `"below"` | 1 |

A reader measured the last two rows after the change of ADR 0161. That record
gives the label column a rule for each place of the time labels.

One rule failed no test at first. A cell of the line that kept the colour of
the data looked the same with the marker braille, because braille sets no
background. The test
`the_axis_hides_one_row_of_the_plot_and_changes_no_other_cell` now compares
each cell of the line with the cell of a blank line for each marker. The half
block marker sets a background, so the test fails when the rule goes.

**The rows.** The panel `network` of the `app` scene draws these rows with
made-up data. Each row but the third row is the row that the value `"none"`
draws:

```text
╭─╮network╭───╮■in 50/s ■out 610/s╭─╮
│4Ki/s   ⣀⣤⣶⡇       ⢀⣠⣴⣾        ⣀⣠⣶⣾│
│   ⢀⣠⣴⣾⣿⣿⣿⣿⣧   ⣀⣤⣶⣾⣿⣿⣿⣿⡄  ⢀⣀⣤⣶⣿⣿⣿⣿⣿│
│-2m ─────────── -1m ─────────── now│
│⠿⣿⣿⣿⣿⡿⠉⠛⠛⠛⠿⠿⢿⣿⣿⣿⣿⡏⠙⠛⠛⠻⠿⠿⢿⣿⣿⣿⣿⠏⠛⠛⠛⠿⠿│
│2Ki/s          ⠈⠉⠁         ⠉⠉      │
╰───────────────────────────────────╯
```

**The sweep.** Each form with the axis inside draws four kinds of chart at
each width from 0 to 90 and at each height from 0 to 14. It draws with no
panic, and it writes no cell outside its area.

**The pictures.** `docs/media/demo.gif` of the scene `app` holds 210,788
bytes, and it held 224,431 bytes before this record. The size depends on
the data that the scene draws. The panel `network` of its frames writes `-2m`,
`-1m`, and `now` in the middle row of its 5 rows.
`docs/media/time_labels.gif` holds 20,456 bytes, and it held 18,812 bytes.
Both pictures are under the limit of 250,000 bytes (ADR 0130).

## Designs that the project rejected

- **The axis over the bottom row of a diverging chart.** The owner saw this
  sketch and chose the zero line. The bottom row holds the largest values of
  the lower side, so the axis would hide the end of the upload.
- **A label that keeps the data visible.** A cell holds one symbol. A
  label cell cannot also hold the dots of the chart, so a label replaces whole
  cells. The value labels of ADR 0126 work in the same way.
- **A row of its own for the axis, with each side scaled to the rows that
  remain.** No data would be hidden. The plot would then lose a row to the
  axis, as it does for the labels in the line. The owner asked for an axis
  that hides the plot. The split of `side_rows` and the arithmetic of
  `DotAxis` would also need a rule for the row of the axis.
- **The first row of the lower side for an even count of rows.** The
  upper side would then keep every row. The choice has no better reason, and
  it needs a second rule for the count of rows. The last row of the upper side
  is also the row of the label of the value 0 of the form `full`.
- **A value label in the row of the axis.** The bottom label of a chart that
  does not diverge would stand at the start of the axis, as `0% ─── -1m`. The
  label would take the place of the first time label. It could also stand
  next to that label, as `0% -2m`, which reads as one text.
- **An axis on a diverging chart of 2 rows.** The axis would hide the whole
  upper side.
- **A new value of `axis`.** ADR 0164 gives the time axis to the field
  `time_labels` alone.
