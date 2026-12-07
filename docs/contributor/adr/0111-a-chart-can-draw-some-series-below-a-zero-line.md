# ADR 0111: A chart can draw some series below a zero line

| field | value |
|---|---|
| Status | Accepted. [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `below`. [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the end of a side of a chart that states the field `max_percentile`. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `Target::below`, `Panel::diverges`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`, `FieldConfig::below` in `crates/thunderbox-core/src/frame.rs`, `mark_below` in `crates/thunderbox-dashboard/src/query.rs`, `crates/thunderbox-widgets/src/diverging.rs`, `render_diverging`, `diverge`, `Ends`, and `Drawn::paint_owners` in `crates/thunderbox-widgets/src/timeseries.rs`, `crates/thunderbox-dashboard/src/view.rs`, `crates/thunderbox/src/default.toml` |
| Tests | the tests of `diverging.rs`; the tests of `timeseries.rs` whose names hold `diverging`, `zero_line`, or `below`; `crates/thunderbox-dashboard/tests/diverging.rs`; the tests of `mark_below` in `query.rs`; `from_toml_reads_the_field_below_of_a_target` and the three load-time tests in `dashboard.rs`; `only_the_panel_of_the_network_diverges_with_the_upload_below_the_zero_line`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md), [ADR 0097](0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md), [ADR 0098](0098-a-target-can-state-an-input-unit.md), [ADR 0100](0100-a-panel-can-show-a-count-of-bytes-in-bits.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |

## Context

The user asked for a chart that diverges. The user wrote these words: `design,
plan, and implement diverging line charts, and make the network panel use it,
with download as the positive and upload as the negative`. The user then wrote
a correction: `I mean diverging braille chart, not line chart`. The chart is
therefore the filled chart of dots that the panels `cpu` and `network` draw,
and not a thin line.

A diverging chart holds a zero line inside its plot. The plot is the part of a
chart between the axes. Some series grow up from the zero line, and the others
grow down from it. The side above the line is the upper side, and the side
below the line is the lower side.

Before this record, the panel `network` drew the download and the upload on
one axis from the bottom of the plot. Both series lie near 0 for most of the
time, so both lie in the bottom row of cells, and a cell holds one colour. ADR
0096 chooses one series for each cell, so one series hides the other series in
a shared cell.

These facts decided the design:

- A panel takes one flat list of frames. Nothing states which target a frame
  answers. The runtime already changes the columns of one answer in one place:
  `run_panel` applies the input unit of a target there (ADR 0098).
- The chart of ratatui puts the upper end of its axis of values on the first
  row of dots of the plot. It puts the lower end on the last row, and it
  rounds each value to the nearest row of dots. A reader of the pinned crate
  `ratatui-widgets` 0.3.2 found this rule in `Painter::get_point`.
- The same chart spreads the labels of its axis of values in equal steps. A
  list of one label for each row of the plot therefore puts each label on its
  own row.
- The chart of ratatui tells no caller where its plot lies. The panel already
  finds the rows of the plot with a probe chart (`plot_rows`, ADR 0102).

## Decision

1. **A target states the side of its series.** A target of the dashboard file
   can state `below = true`. Each series of that target then draws below the
   zero line. A target that states no value, or `false`, draws above the line.
   A panel diverges when one of its targets states `below = true`, and
   `Panel::diverges` tells that fact. The panel states no field of its own.
2. **The data does not change.** The runtime writes the fact into
   `FieldConfig::below` of each series of the answer, in `mark_below`, beside
   the input unit. It changes no number. The chart mirrors the series when it
   draws. A table or a stat panel of the same query therefore shows the same
   positive number. A program that gives frames to the panel directly states
   the same field of a column. `TimeSeriesPanel::diverging` states that the
   chart diverges while no column states it.
3. **The zero line lies in the middle of the plot.** The upper side takes half
   of the rows, and the lower side takes the other half. A plot with an odd
   count of rows gives the row in the middle to the upper side. A plot of one
   row holds the upper side alone, and it draws no series of the lower side.
   The line keeps its place while one side holds no series.
4. **Each side has a scale of its own.** The end of a side is the largest
   value that the side shows. `diverging::side_end` finds it from the series of
   that side alone, with the rules of each other chart: the limit that a data
   source declares, moved by a value that passes it, or the largest value and 5
   percent more. A small upload therefore keeps its shape beside a large
   download.
5. **The field `max` of the panel is the end of both sides.** A panel that
   states it gives both sides one scale. A panel that diverges cannot state the
   field `min`, because the zero line is the lower end of each side.
   `Dashboard::validate` returns an error for it.
6. **The labels state sizes.** The axis of values holds three labels:
   - the end of the upper side, in the top row;
   - the value 0, in the last row of the upper side;
   - the end of the lower side, in the bottom row.

   No label holds a minus sign. Each label uses the format of the panel. The
   unit, the scale, the short form, and the form in bits therefore apply with
   no new rule. A side that holds no series has no label. The end of a side
   wins over the label of the value 0 on a plot of two rows.
7. **The fill goes from the zero line outward, and the two sides share no
   cell.** The axis of such a chart counts in rows of dots (`DotAxis`). Each
   side holds a row of dots of its own for the value 0. On the upper side it
   is the last row of dots of the upper cells. On the lower side it is the
   first row of dots of the lower cells. Each place is a whole row of dots,
   and both sides round in the same way. The same share therefore gives the
   same height on both sides.
8. **Several series of one side follow ADR 0096.** The rule of that record
   gives a cell to the series whose fill starts lowest. A fill of the lower
   side grows down, so `Drawn::paint_owners` reads the rows of that side as a
   mirror at the zero line shows them. The series whose line is nearest to the
   zero line is then in front, on both sides.
9. **A number below 0 has no size.** The chart draws it on the zero line of its
   side. A chart that does not diverge keeps its axis through 0, as before.
10. **A diverging chart draws no gradient.** A gradient colours a chart of one
    series by the height of each row (ADR 0102). A diverging chart keeps the
    colour of each series, because a reader tells the two directions apart by
    those colours. `Dashboard::validate` returns an error for a panel that
    states both.
11. **Only a time series panel diverges.** `Dashboard::validate` returns an
    error for a target that states `below = true` on a panel of another kind.
12. **Each other rule of a chart stays.** The legend, the colour of each
    series, the marker, a hole, `loading…`, `no data`, and an error follow the
    code of each other chart. A chart with no fill mirrors its lines with no
    rule of its own. A chart that does not diverge draws the cells that it drew
    before this record.
13. **The panel `network` of the built-in dashboard diverges.** The download
    `network.rx` draws above the line, and the upload `network.tx` states
    `below = true`.

The three errors of `Dashboard::validate` have these texts:

- `panel "NAME" states the field below for a target. Only a panel of the kind
  timeseries draws a series below a zero line`
- `panel "NAME" states the field min, and a target of it draws below the zero
  line. Each side of that chart starts at the zero line`
- `panel "NAME" states a gradient, and a target of it draws below the zero
  line. That chart keeps the colour of each series`

## Consequences

- The download and the upload of the panel `network` share no cell, so no
  series hides the other.
- The heights of the two sides do not compare, unless the panel states `max`.
  A reader must read the two end labels. The reference page and the how-to
  page say so.
- The value 0 of each side draws a row of dots next to the zero line. A side
  whose series holds 0 therefore shows a thin row, and not an empty side.
- A diverging chart draws 2 charts more than the same chart with no zero
  line: the reference and the probe of the rows. The section Measurements
  gives the time.
- The arithmetic relies on the rule that ratatui uses to turn a value into a
  row of dots. The test
  `the_two_sides_of_a_diverging_chart_share_no_cell_when_both_series_hold_0`
  fails for each marker when a later release of ratatui changes that rule.
- `FieldConfig` holds one more field. A data source can state it, and no data
  source of this repository does.
- The words `diverging chart` are a technical name, which this record
  defines. Rule 3 of `CLAUDE.md` permits an -ing form inside such a name. The
  script `scripts/ste-lint.py` accepts the word before the noun `chart` alone,
  and its self test holds both cases.
- The work on a fixed grid of time changes `timeseries.rs` later. The mirror
  changes the place of a value on the axis of values alone, and it changes no
  time of a point. That work must keep the tests of this record green.
- Each picture that draws the built-in dashboard changes. The scene `app`
  draws it, and a new scene `diverging_chart` draws one such chart alone.

## Measurements

**The test check.** A reader took each rule out of the code in turn, as
section 4.3 of `CLAUDE.md` states. Each run was
`nix develop -c cargo test --no-fail-fast --lib --bins --tests --examples`, on
release 1.100.0. The doctests did not run in this check. The table gives the
count of the tests that failed, and one of them.

| rule taken out | tests that failed | one of them |
|---|---|---|
| the check of the kind of the panel | 1 | `validate_returns_an_error_for_a_target_below_the_zero_line_on_a_panel_that_is_not_a_chart` |
| the check of the field `min` | 1 | `validate_returns_an_error_for_a_min_on_a_panel_that_diverges` |
| the check of the gradient | 1 | `validate_returns_an_error_for_a_gradient_on_a_panel_that_diverges` |
| `below = false` makes a panel diverge | 3 | `a_panel_diverges_when_one_of_its_targets_draws_below_the_zero_line` |
| the runtime writes no mark | 4 | `a_target_that_draws_below_the_zero_line_marks_each_series_and_keeps_each_number` |
| `below = false` writes the mark | 2 | `a_target_that_does_not_draw_below_the_zero_line_marks_no_series` |
| the mark goes on each column | 1 | `a_target_that_draws_below_the_zero_line_marks_each_series_and_keeps_each_number` |
| the view does not state that the panel diverges | 1 | `the_zero_line_stays_in_the_middle_while_the_target_below_it_holds_no_series` |
| the lower side takes the row in the middle | 9 | `the_upper_side_takes_the_row_in_the_middle_of_an_odd_count_of_rows` |
| the end of a side ignores `max` | 7 | `the_max_of_the_panel_is_the_end_of_a_side` |
| a `max` that is not more than 0 is an end | 1 | `a_max_of_the_panel_that_is_not_more_than_0_is_not_an_end` |
| the end of a side ignores the limit of the data source | 4 | `the_limit_of_the_data_source_is_the_end_until_a_value_passes_it` |
| the data does not move a declared limit | 1 | `the_limit_of_the_data_source_is_the_end_until_a_value_passes_it` |
| no 5 percent above the largest value | 1 | `a_side_with_no_limit_ends_5_percent_above_its_largest_value` |
| an end of 0 stays 0 | 1 | `a_side_whose_values_are_all_0_ends_at_1` |
| the two sides share one row of dots for the value 0 | 10 | `the_two_sides_of_a_diverging_chart_share_no_cell_when_both_series_hold_0` |
| a value below 0 keeps its sign on the axis | 2 | `a_number_below_0_draws_on_the_zero_line_of_its_side` |
| a place is not a whole row of dots | 3 | `the_same_share_gives_the_same_count_of_rows_of_dots_on_both_sides` |
| an axis of one row of dots has no distance | 2 | `a_diverging_chart_of_one_row_draws_the_upper_side_alone` |
| the label of the value 0 stands one row lower | 6 | `the_labels_stand_on_the_top_row_the_zero_row_and_the_bottom_row` |
| the label of the value 0 wins over the end of a side | 1 | `the_end_of_a_side_wins_over_the_zero_label_on_a_plot_of_two_rows` |
| a plot of one row returns one label | 1 | `a_plot_of_one_row_writes_the_label_of_the_upper_side_two_times` |
| a series below the line does not make the chart diverge | 15 | `a_diverging_chart_draws_the_download_above_the_zero_line_and_the_upload_below_it` |
| the method `diverging` does not make the chart diverge | 4 | `a_diverging_chart_with_no_series_below_the_line_keeps_the_zero_line_in_the_middle` |
| both sides share one scale | 3 | `each_side_of_a_diverging_chart_has_a_scale_of_its_own` |
| a value below 0 counts for the end of a side | 1 | `a_number_below_0_does_not_move_the_end_of_its_side` |
| the fill of the lower side starts at the base of the upper side | 5 | `a_diverging_chart_of_one_series_below_the_line_fills_down_from_the_zero_line` |
| the fill goes to the bottom of the axis | 14 | `the_fill_of_each_side_goes_from_the_zero_line_outward` |
| no mirror below the zero line | 1 | `below_the_zero_line_the_fill_of_the_series_whose_line_is_nearer_to_that_line_is_in_front` |
| the mirror also above the zero line | 1 | `above_the_zero_line_the_fill_of_the_series_whose_line_is_nearer_to_that_line_is_in_front` |
| the label of the lower side holds a minus sign | 4 | `the_labels_of_the_chart_read_the_end_of_each_side_with_no_minus_sign` |
| the width of the labels ignores the sides | 1 | `the_label_width_of_a_diverging_chart_covers_the_end_of_each_side` |
| three labels for a plot of any height | 3 | `the_labels_of_a_diverging_chart_name_the_two_ends_and_the_zero_line_with_no_minus_sign` |
| a chart of several series skips the choice of ADR 0096 | 1 | `below_the_zero_line_the_fill_of_the_series_whose_line_is_nearer_to_that_line_is_in_front` |
| the upload of the built-in dashboard is not below the line | 1 | `only_the_panel_of_the_network_diverges_with_the_upload_below_the_zero_line` |

Two rules had no test at first: the value below 0 in the end of a side, and
the mirror above the zero line. The change added one test for each rule, and
each test fails when its rule goes.

**The time of one draw.** A release build drew a filled chart of two series of
240 points with braille, 500 times, on macOS arm64. The table gives the best
mean of 7 such runs, in microseconds. The first column draws both series from
the bottom of one axis, as the panel `network` did before this record.

| area in cells | both series on one axis | diverging chart |
|---|---|---|
| 38 by 9 | 84 | 101 |
| 110 by 32 | 638 | 695 |

**The pictures.** `docs/media/diverging_chart.gif` holds 17,410 bytes. Three
recordings of the scene `app` held 193,231 bytes, 189,351 bytes, and 189,596
bytes. `docs/media/demo.gif` is the second one. Both are under the limit of
200 kilobytes.

## Designs that the project rejected

- **One scale for both sides, by default.** The heights of the two sides then
  compare. A download is often 10 to 100 times the upload. The lower side of a
  plot of 3 rows would then hold a part of one row of dots, and the upload
  would lose its shape. The field `max` gives one scale to a person who wants
  it. A field that selects one scale with no fixed end stays possible.
- **A zero line that moves with the data.** One axis runs from the end of the
  lower side, as a negative number, to the end of the upper side. Each side
  takes the rows that its data needs. The zero line then moves when one side
  grows, and the whole chart changes its shape. The labels in equal steps would also name
  values that are not the two ends.
- **The data source negates the upload.** A table or a stat panel of the same
  query would then show a negative rate. Each label would also need a rule
  that removes the minus sign again.
- **A field of the panel that lists the names of the series below the line.**
  A name comes from a legend pattern, so a change of the pattern would move a
  series to the other side with no error.
- **A panel field such as `diverging = true`, beside the field of the target.**
  The targets already state the fact, and two fields could contradict each
  other.
- **The mirror in the widget alone, by the order of the series.** For example
  each second series below the line. A data source that returns one more
  series would move each later series to the other side.
- **One row of dots for the value 0 that both sides share.** The line of a
  series of the lower side then lies in a cell of the upper side. ADR 0096
  gives such a cell to the series with the line, and the fill of the upper
  side loses its dots there. The user reported that fault for an earlier
  chart.
- **Two charts of ratatui, one above the other.** Each chart draws a border
  and axes of its own, so the panel would draw the frame two times and remove
  one part again.
- **A gradient by the distance from the zero line.** The two sides would take
  the same colours, and a reader could not tell the download from the upload.
- **The lower side on a plot of one row.** One row of cells holds one colour
  for each cell, so two sides in one row share each cell.
- **A value below 0 that crosses the zero line.** Each side has a scale of its
  own, so the value would cross into the scale of the other side.

## The question that remains

This record is Accepted. One question stays open. Does a panel need a field
that gives both sides one scale with no fixed end? The next design must state
the name of that field, and what the two end labels show.
