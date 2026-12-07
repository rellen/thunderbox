# ADR 0157: The top of a value axis can follow a percentile of the data

| field | value |
|---|---|
| Status | Accepted. [ADR 0167](0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md) replaces the rule for the top of a chart with state. |
| Recorded | 2026-12-07 |
| Source | new |
| Code | `Panel::max_percentile`, `percentile_is_correct`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`. `StripChart::max_percentile`, `ChartFields::max_percentile`, `StripChart::fields_in`, and `check_chart` in `crates/thunderbox-core/src/strip.rs`. `percentile` and `percentile_ends` in `crates/thunderbox-widgets/src/axis.rs`. `TimeSeriesPanel::max_percentile`, `top_percentile`, `inside_window`, `axis_values`, `clip`, `mark_clipped`, `ends_of`, `Ends::of`, `round_ends`, `plot`, `render_in`, and `render_diverging` in `crates/thunderbox-widgets/src/timeseries.rs`. `Theme::clipped` in `crates/thunderbox-widgets/src/theme.rs`. `StripChart::max_percentile` and `StripChart::from_chart` in `crates/thunderbox-widgets/src/strip.rs`. One line of `crates/thunderbox-dashboard/src/view.rs`. The panel `network` of `crates/thunderbox/src/default.toml`. |
| Tests | `crates/thunderbox-core/src/percentile_tests.rs`. The tests of `crates/thunderbox-widgets/src/axis.rs` whose names hold `percentile`. `crates/thunderbox-widgets/src/timeseries_percentile_tests.rs`. `a_chart_with_a_percentile_keeps_each_column_of_dots_while_the_window_moves` and `the_round_end_holds_the_top_while_the_percentile_changes_with_the_window` in `crates/thunderbox-widgets/src/timeseries_steady_tests.rs`. `a_chart_of_the_file_takes_the_max_percentile_of_the_panel` and `a_chart_of_a_strip_takes_the_top_of_its_percentile_and_marks_a_spike` in `crates/thunderbox-widgets/src/strip_tests.rs`. `the_colour_of_a_clipped_value_differs_from_each_colour_of_a_chart` in `crates/thunderbox-widgets/src/theme.rs`. `crates/thunderbox-dashboard/tests/percentile.rs`. `only_the_panel_of_the_network_states_the_percentile_90_as_the_top_of_its_axis` in `crates/thunderbox/tests/default_dashboard.rs`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md) |

## Context

The user wrote these words: `create an option to autoscale y axes to any
percentile of the range - apply this to the network panel, use 90th
percentile`.

A percentile is the value below which that percent of the values lie. These
facts decided the design:

- Before this record, a chart with no stated limit took a round number as the
  top of its axis. That number was the round number above the largest value of
  its data (ADR 0113, decision 5).
  One spike of a network can be a hundred times the usual rate. The usual
  rate then lies in the bottom row of the plot.
- A limit that a data source declares for a column won over the data until a
  value passed it. The data source `sysinfo` declares no limit for a rate of
  the network. The data source `testdata` declares the range 0 to 100 for the
  queries `ramp` and `sine`. The scene `app` reads those queries for the panel
  `network`.
- The diverging chart gives each side of the zero line a scale of its own
  (ADR 0111). The stacked chart takes its top from the sums of the stack, or
  from a `max` that the columns declare (ADR 0140). A chart of a strip panel
  states the fields of one chart (ADR 0149).
- ratatui-widgets 0.3.2 draws no point outside the axis. `clip_line` cuts a
  line at the edge of the plot, and `FilledLine` draws nothing between two
  points above the top. A filled chart would show a hole where the data holds
  a spike.
- The built-in panel `network` is a diverging chart of 8 grid columns, with
  `axis = "inside"`, `unit = "bytes/s"`, and `short = true`.

## Decision

1. **The field.** A time series panel can state `max_percentile`. A chart of a
   strip panel can state the same field, and a chart that leaves it out takes
   the field of the panel (`StripChart::fields_in`). The value is a number
   more than 0 and not more than 100. The value 100 gives the axis of a chart
   with no field. `TimeSeriesPanel::max_percentile` and
   `StripChart::max_percentile` of `thunderbox-widgets` take the value, and
   `view.rs` passes `Panel::max_percentile`.
2. **The values.** The values are the values of each series whose moment lies
   inside the window, from `from` to `to`. A chart with no window reads each
   value. A hole is no value. A diverging chart takes the percentile of each
   side by itself, from the series of that side. A value below 0 counts as 0,
   as it does for the end of a side. A stacked chart reads the sum of the
   stack at each moment: the largest edge of a band at that moment.
3. **The rule of the percentile.** `percentile` sorts the `n` values and gives
   the smallest the rank 0. The percentile `p` lies at the rank
   `p / 100 * (n - 1)`. A rank between two whole ranks takes the value on the
   straight line between the values of those two ranks. The function
   `quantile` of PromQL uses the same rule. The percentile 100 is the largest
   value.
4. **Too few values.** The field has no effect when `n * (100 - p) / 100` is
   below 1. The values above the percentile must hold one whole value. The
   percentile 90 needs 10 values, the percentile 99 needs 100 values, and the
   percentile 100 never has an effect. The comparison accepts a relative error
   of `1e-9`, so the percentile 99.9 needs 1000 values and not 1001.
5. **The ends.** `percentile_ends` gives the ends of the axis:
   1. The top is the round number of ADR 0113 above the percentile, in the
      unit of the screen.
   2. The bottom is the bottom of `axis_ends` for the smallest value and the
      largest value. The bottom therefore keeps its rule, and it does not
      follow the percentile.
   3. A top that is not above the bottom takes the round number after it.
   4. A percentile at the largest value or above it changes nothing. The
      chart then draws the axis of a chart with no field, and a declared
      limit of a column holds.
   5. The axis takes the smaller of two tops: the top of rule 1, and the top
      of a chart with no percentile. `round_ends` and `Ends::of` apply this
      rule. The percentile can therefore lower the top, and it never raises
      the top. The reason: the field gives room to the usual values, and a
      taller axis removes that room.
6. **The other limits.**
   - A time series panel that states `max` and `max_percentile` is an error at
     load time. A chart of a strip that has both is an error, also when the
     panel states one of them. Each of the two sets the top, and one would hide
     the other with no report. A program that builds the widget itself can pass
     both, and a finite `max` then wins.
   - A largest value that a column declares holds as the top of a chart with
     no percentile, and rule 5 of decision 5 then applies. The percentile can
     therefore lower the top below the declared limit. A share of use, which
     the data source declares from 0 to 100, then ends at 100 or lower. The
     percentile never raises the top above the declared limit.
   - A smallest value that a column declares keeps its rule for the bottom.
   - A gradient runs over the ends of the axis, as ADR 0102 states. A gradient
     with equal parts follows the top of the percentile. A gradient with
     stated levels keeps the colour of each value. The field and a gradient
     are no error.
7. **The clip.** A value above the top draws at the top of the plot. After
   `settle`, `TimeSeriesPanel::clip` replaces each such value in the plot with
   the top, and it keeps the place of the point. A diverging chart clips each
   side at its own end. The frames keep their numbers, so the legend and the
   header of a strip chart show the true value.
8. **The mark.** The top cell of each column that holds a clipped value takes
   the colour `Theme::clipped` in its foreground. The default is white, which
   no series, no threshold, and no default gradient takes. The cell keeps its
   glyph and its dots. The mark of the lower side of a diverging chart stands
   in the last row of the plot. A plot of one row holds the upper side alone
   (ADR 0111). A clipped value of the lower side therefore takes no mark in
   such a plot. A mark in that row would colour a cell of the upper side, and
   the value itself draws in no cell. `mark_clipped` finds the cell of a point with
   the rule of ratatui: the column of dots is
   `round((x - x0) * (dots - 1) / (x1 - x0))`. A cell of the legend keeps its
   colour. A label inside the plot (ADR 0126) replaces the cell of a mark,
   because `draw_ends` writes after the mark. A point outside the axis of time
   takes no mark. The reason for the mark: a reader must not take a clipped
   spike for a value at the top. The reason for the foreground alone: the
   dots stay, so the rule of ADR 0113 holds for the shape.
9. **The labels.** The value labels state the two ends of the axis, as before.
   The labels inside the plot of ADR 0126 and the labels of a short plot of
   ADR 0143 do the same. The header of a strip chart keeps the top of
   ADR 0154, which is a fact of the machine.
10. **The steady axis.** The rule of ADR 0113 holds: the round end holds the
    axis while the percentile changes below one round number. The section
    Measurements gives the numbers.
11. **The built-in dashboard.** The panel `network` states
    `max_percentile = 90`, with a comment.
12. **The errors.** `Dashboard::validate` returns these errors:
    - `panel "NAME" states the field max_percentile. Only a panel of the kind timeseries or strip reads that field`
    - `panel "NAME" states max_percentile = VALUE. The value must be more than 0 and not more than 100`
    - `panel "NAME" states the fields max and max_percentile. Only one of the two can set the top of the axis of values`
    - `chart N of panel "NAME" states max_percentile = VALUE. The value must be more than 0 and not more than 100`
    - `chart N of panel "NAME" has a max and a max_percentile. Only one of the two can set the top of the axis of values`

For a chart that states the field, this record replaces three rules:

- the rule of the top of ADR 0113;
- the rule of the end of a side of ADR 0111;
- the rule of the top of a stack of ADR 0140.

It also adds a field to the fields of one chart of ADR 0149. Each other rule
of those records holds. A chart that states no field draws the cells that it
drew before this record.

## Consequences

- A reader of the built-in panel `network` sees the usual rate across the
  height of each side. A spike draws at the end of its side, and its cell at
  the end is white.
- A side whose values are 0 in more than 90 percent of the window ends at 1,
  for example `1/s`. An idle upload is such a side. Each spike of that side
  then draws at the end with the mark.
- A braille cell and an octant cell hold 2 columns of dots and one colour. The
  mark of one column therefore colours the dots of the column beside it in the
  same cell. A chart of one series moves by one column of dots. The mark can
  therefore colour the dots on its left in one frame, and the dots on its
  right in the next frame. The dots themselves do not change.
- A chart whose percentile has an effect sorts its values on each draw. A
  chart that marks a clipped value under a legend draws 2 more scratch charts
  to find the cells of the legend.
- A `max` of a panel keeps the rule of before: ratatui draws no point above it,
  and the chart draws no mark. This record does not change that rule.
- The scene `app` draws the screen of before. Its panel `network` reads the
  queries `ramp` and `sine` of the data source `testdata`, which declare the
  range 0 to 100. The round number above the percentile is 128, so each end
  keeps the declared 100. No query of `testdata` holds a spike, so no scene
  shows the mark.
- The default theme draws its text in grey, and it expects a dark terminal.
  The white mark is hard to see on a light terminal. A program that embeds the
  widgets can give `Theme::clipped` another colour.
- A later change of the rule of the round numbers changes the top of the
  percentile too. Such a change must keep the test
  `the_round_end_holds_the_top_while_the_percentile_changes_with_the_window`.

## Measurements

**The red runs.** The tests came before the code. The first run did not
compile. The tests of the widgets held 41 errors, and the test file
`default_dashboard.rs` held 2. Each error named a field, a method, or a
function that did not exist yet. The second run held stubs with no
behaviour, and 30 tests failed: 7 of the core, 20 of the widgets, 2 of
`crates/thunderbox-dashboard/tests/percentile.rs`, and 1 of the program.
Three tests came after the code:
`a_value_below_0_counts_as_0_in_the_percentile_of_a_side`,
`the_mark_stands_on_the_cell_that_holds_the_dot_of_the_spike`, and
`a_percentile_at_the_largest_value_keeps_the_largest_value_that_a_column_declares`.
The test check below shows each of them red. A third run came before the code
of rule 5 of decision 5. The test
`the_percentile_never_puts_the_top_above_the_top_of_a_chart_with_no_percentile`
failed: the chart with the field ended at `128B/s`, and the chart with no field
ended at the declared 100.

**The test check.** A reader took each rule out of the code in turn, as
section 4.3 of `CLAUDE.md` states. Each run was
`nix develop -c cargo test --no-fail-fast` on the whole workspace. The test
`a_dashboard_that_states_no_marker_draws_the_screen_of_before` of
`crates/thunderbox-dashboard/tests/marker.rs` failed in 4 runs of 47, under 4
mutations with no relation to it. It compares two screens of a clock that
moves, and it passed alone three times. The table leaves it out. Six runs came
after the others: the four rules that rule 5 of decision 5 changed, and two
rules whose tests changed after their first run. Each of the six gave the
count in the table.

A review of the work found six rules that no test held, and the fault of a
plot of one row of decision 8. A test now holds each of them. Four tests
failed in the runs of the review, and in no earlier run. The last twelve rows
of the table hold the runs of the review. In one of those twelve runs, the
test
`a_dashboard_that_reads_this_machine_shows_the_load_average_in_the_first_row_and_the_footprint_in_the_last_row`
of `crates/thunderbox/tests/cli.rs` failed too. Other builds ran on the
machine at that time. The status row therefore named numbers 13 seconds old,
and the footprint took its short form. The test passed alone, and the table
does not name it.

| rule taken out | tests that failed |
|---|---|
| the value on the line between two ranks (the lower rank alone) | 3 |
| the count rule (any count of 1 or more) | 4 |
| the tolerance of the count rule | 1 |
| the range of the percent | 1 |
| the bottom of the axis of a chart with no field (the bottom of the smallest value and the percentile) | 2 |
| a percentile at the largest value gives the axis of a chart with no field, in `percentile_ends` | 1 |
| a top on the bottom takes the next round number | 1 |
| the unit of the screen (bits) | 1 |
| the round end (the percentile itself is the top) | 15 |
| a `max` wins over the percentile | 1 |
| the values inside the window | 1 |
| the sums of a stack (each edge of each band) | 1 |
| a percentile at the largest value keeps the declared limit, in `round_ends` | 1 |
| the smaller of the two tops, in `round_ends` (the top of the percentile alone) | 1 |
| the smaller of the two ends of a side, in `Ends::of` (the end of the percentile alone) | 1 |
| each side of a diverging chart by itself (no percentile of a side) | 2 |
| a value below 0 counts as 0 on a side | 1 |
| each side reads its own series | 2 |
| the clip (the value stays above the top) | 2 |
| the clip only under a percentile | 1 |
| the mark | 11 |
| the mark of the lower side in the last row | 1 |
| a cell of the legend keeps its colour | 1 |
| the label inside the plot writes after the mark | 1 |
| the column of dots of ratatui (`dots` in place of `dots - 1`) | 3 |
| a point outside the axis of time takes no mark | 1 |
| `view.rs` passes the field | 1 |
| `StripChart::from_chart` passes the field | 2 |
| a chart of a strip passes the field to its chart | 2 |
| a chart takes the field of the panel | 3 |
| the error of the kind of panel | 2 |
| the error of the range of a panel | 1 |
| the error of `max` and `max_percentile` on a panel | 1 |
| the error of the range of a chart | 1 |
| the error of `max` and `max_percentile` in a chart | 1 |
| the upper end of the range (no limit at 100) | 2 |
| the built-in panel `network` states 90 | 1 |
| the colour white of the mark (cyan, the colour of the first series) | 14 |
| a hole is no value (a hole counts as 0) | 21 |
| the values inside the window, for a side of a diverging chart | 1 |
| the values inside the window, for the sums of a stack | 1 |
| every series of a side of a diverging chart (the first series alone) | 1 |
| every series of a chart, in `axis_values` (the first series alone) | 3 |
| the clip of a value below two times the top (a clip above two times the top alone) | 1 |
| the clip of a value above the top alone (a clip of a value at the top too) | 2 |
| the mark of a diverging chart with a line marker | 2 |
| a percentile at the largest value changes nothing, in `Ends::of` | 1 |
| no mark of the lower side in a plot of one row | 1 |
| the writer of the file writes the field of a time series panel | 1 |
| the writer of the file writes the field of a chart of a strip | 1 |
| the percentile 100 is a correct value | 2 |

**The steady axis.** The test
`the_round_end_holds_the_top_while_the_percentile_changes_with_the_window`
moves a window of 90 seconds by one sample in each of 30 frames. The series
rises from 60 to 90 with a wave of 10, and each 17th sample is a spike of 400.
The percentile 90 changed in 14 of the 29 moves, from 89.6 to 96.1. The top
stayed at 100 in each of the 30 frames, and each frame marked a spike. The test
`a_chart_with_a_percentile_keeps_each_column_of_dots_while_the_window_moves`
counts 0 changed units for each of the six markers. It counts 0 with one
series and with two series, for a diverging chart, and for a stack. With no
round end, the same test counted 12 changed units in the chart of braille of
one series.

**The app scene.** The test
`the_percentile_never_puts_the_top_above_the_top_of_a_chart_with_no_percentile`
of `crates/thunderbox-widgets/src/timeseries_percentile_tests.rs` holds the
rule that keeps the scene `app` as it was. The command
`nix develop -c cargo test -p thunderbox-widgets the_percentile_never_puts_the_top_above`
runs it. Its input has the shape of the queries `ramp` and `sine` of the
panel `network` of the scene. The values rise from 0 to 97.5 in the unit
`bytes/s`, and each column declares the range 0 to 100. The test draws one
series and a diverging chart, each with the field and with no field, and it
compares the two buffers. The third red run came before rule 5 of decision 5.
In that run, the chart with the field ended at `128B/s`, and the chart with no
field ended at the declared 100. With rule 5, the two buffers are equal. A probe that the
work did not keep drew the scene itself. This record gives no number of that
probe, because a reader cannot run it again.

## Designs that the project rejected

- **The form `max = "p90"`.** The field `max` is a number that seven kinds of
  panel read. A text in that field would change its type for each of them, and
  a meter would need an error for the new form.
- **A fixed `max`.** A link of 10 Mbit/s and a link of 1 Gbit/s need two
  different numbers. A fixed number of the built-in dashboard fits no machine,
  and it does not follow a machine whose rate changes.
- **A logarithmic axis.** It changes the shape of every chart, the round
  numbers of ADR 0113, and the sense of the height of a fill. A reader then
  compares two heights in another way.
- **The nearest rank.** It gives a value of the data, but it moves from one
  value to the next in one step while the window moves. The rule of the line
  between two ranks moves by a part of that step. It also gives the number of
  the function `quantile` of PromQL.
- **A fixed count of 10 values.** The percentile 99 of 10 values lies at rank
  8.91, which is near the largest value. The count rule of decision 4 ties the
  count to the share of the values above the percentile.
- **No mark.** A clipped spike then looks like a value at the top.
- **A mark with a glyph, such as `▲`.** The glyph replaces the dots of both
  columns of dots of a braille cell. The measurement: a change of
  `mark_clipped` wrote the glyph `▲` into the cell of each mark, with
  `.set_symbol("▲")` before `.set_fg(self.theme.clipped)`. Then
  `nix develop -c cargo test --no-fail-fast` ran the test
  `a_chart_with_a_percentile_keeps_each_column_of_dots_while_the_window_moves`
  of `crates/thunderbox-widgets/src/timeseries_steady_tests.rs`. The test
  counted 52 changed units in the 30 frames of the chart of braille of one
  series. With the colour of the foreground alone, the same test counts 0.
- **A mark in the row above the plot.** That row is the top border, which
  holds the title, or the header of a strip chart, which holds the names. A
  chart with its axis inside the plot writes its top label in the first row.
- **The percentile of each edge of a stack.** The edges of the lower bands
  make the percentile smaller. Three bands of 20 give 40 at the percentile 50,
  and the sums give 60.
- **The percentile of both sides of a diverging chart together.** A small
  upload would then take the end of a large download, and ADR 0111 gives each
  side a scale of its own.
- **The bottom of the smallest value and the percentile.** The bottom would
  then move with the percentile. The data 3 to 80 with the percentile 12 would
  take the bottom 2 in place of 0.
- **A declared limit of a column that wins over the percentile.** The field
  would then have no effect on a share of use of the data source `sysinfo`,
  which declares 0 to 100.
- **A declared limit of a column that does not hold under a percentile.** The
  first form of this record took that rule. The top of the percentile then
  replaced the declared limit, also when it lay above that limit. The field
  then made an axis taller than the axis of a chart with no field. The
  measurement: the panel `network` of the scene `app` read `128/s` in place
  of `100/s` at each end.
- **The clip and the mark for a value above a `max` of a panel.** The request
  named the percentile alone. The change would alter each chart whose `max`
  lies below its data, and no measurement of such a chart exists.
