# ADR 0140: A chart can stack its series

| field | value |
|---|---|
| Status | Accepted. [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `stack_series`. [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the top of a stack that states the field `max_percentile`. [ADR 0210](0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md) replaces the rule for the line markers of a stacked chart. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `Panel::stack_series`, `Panel::stacks`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`. `crates/thunderbox-widgets/src/bands.rs`. `TimeSeriesPanel::stack_series`, `stack_plot`, `padded_bounds`, `render_stacked`, `Stack`, `legend_datasets`, `render_line`, `gradient_of`, and `Plot::base_of` in `crates/thunderbox-widgets/src/timeseries.rs`. One line of `crates/thunderbox-dashboard/src/view.rs`. |
| Tests | The tests of `crates/thunderbox-widgets/src/bands.rs` and of `crates/thunderbox-widgets/src/timeseries_stack_tests.rs`. The four tests of `timeseries_steady_tests.rs` whose names start with `a_stacked_chart`. `crates/thunderbox-dashboard/tests/stacked.rs`. The six tests of `dashboard.rs` whose names hold `stack_series`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0069](0069-a-chart-cuts-its-line-at-each-hole.md), [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0123](0123-a-chart-can-draw-its-line-with-box-drawing-characters.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0141](0141-testdata-gives-the-share-of-user-code-and-of-system-code-and-sysinfo-waits-for-a-decision.md) |

## Context

The user wrote these words: `investigate, plan, design, and build stacked
charts where multiple series stack together on one chart - as an example make
a panel that shows total CPU broken down into user and system %`.

A stacked chart draws each series on top of the sum of the series before it.
The band of a series is the part of the plot between the upper edge of the
series below it and its own upper edge. The word `band`
replaces the word `layer`, because `Layer` of `timeseries.rs` and ADR 0096
already name a dataset that ratatui draws as one layer.

These facts decided the design:

- Before this record, a filled chart of several series drew each area from the
  bottom of the axis. The areas lay one behind the other, and they did not add
  (ADR 0096).
- The fill of ratatui goes from each dot of a line down to one fixed value
  (`FilledLine` of ratatui-widgets 0.3.2). No dataset can fill from one line
  down to another line.
- A cell of braille, of octants, or of blocks holds one colour. A cell of half
  blocks holds a colour in the foreground and one in the background.
- The dashboard file holds no field for the fill and no field for the legend.
  `TimeSeriesPanel::filled` and `TimeSeriesPanel::show_legend` exist, and no
  field of a panel sets them.
- The word `stack` already names a column of panels: ADR 0039, the field
  `align`, and the scenes `stack_none` and `stack_column`.
- A prototype of the memory investigation drew a stack as a chart of sums under
  the rule of ADR 0096. In plots of 4 rows and of 5 rows, the band of the cache
  owned no cell. The line of the lower band owned the cell below, and the later
  series owned the top cell that the two bands shared. A later panel of
  several charts will draw stacked charts of 2 to 6 rows, so a short plot is
  the common case.
- The total of the memory of a machine is no round number, for example 15.5
  GiB. A chart can stack the memory in use and the cache under that total. The
  round end of ADR 0113 is then the wrong top, and so is the sum of the bands.

## Decision

1. **The field.** A time series panel can state `stack_series = true`. The
   chart then draws each series on top of the sum of the series before it. A
   panel that states no value, or `false`, draws the chart of ADR 0096. The
   field joins the word `stack` to the word `series`, so it names the series of
   one chart, and not a column of panels. `Panel::stacks` tells the fact, and
   `view.rs` passes it to `TimeSeriesPanel::stack_series`.
2. **The order.** The first series lies at the bottom: the first target, and
   inside one answer the first column. Each series keeps the colour of its
   place, as in a chart that does not stack.
3. **The sum.** `bands::stack` adds the series at each moment where one series
   holds a point. A series with no point at such a moment adds the value of its
   own line there, inside one of its runs. The line is the straight line that
   ratatui draws between two points. The stack adds the series before the grid
   of time of ADR 0113. `on_columns` then puts each point of each band on its
   column, as for each other chart. Two points of one series at one moment
   add the larger value.
4. **A hole.** A moment outside every run of a series is a hole of that series.
   The bands of that series and of each later series then have a hole there.
   The bands below keep their values. An edge joins two moments only when each
   series up to its own holds both moments in one run.
5. **A value below 0** adds nothing. It counts as 0, as a number below 0 has no
   size on a diverging chart (ADR 0111, decision 9).
6. **The axis.** The data of the axis runs from 0 to the largest sum. The top of
   the axis comes from the first of these rules that applies:
   1. the field `max` of the panel;
   2. the largest `max` that the columns of the stack declare, while the
      largest sum stays at or below it;
   3. the round end of the largest sum (ADR 0113, decision 5).

   The field `min` of the panel sets the bottom. The base of the stack is 0,
   or the bottom of the axis when that bottom lies above 0.
7. **The areas.** The panel draws the area of each band into a scratch buffer:
   the upper edge of the band, filled down to the base of the stack. The areas
   therefore lie one inside the other. The draw holds `n + 3` charts for `n`
   series: the reference, the frame of the legend, one area for each band, and
   the real frame. A stack draws no chart of the lines and applies no rule of
   lines of ADR 0096.
8. **The dots of a cell.** A cell holds the dots of the last area that holds a
   dot there. A column with no hole then holds the dots of the chart of the
   sum. Each dot belongs to the band of the first series whose area holds it.
9. **The colour of a cell.**
   1. A cell of half blocks takes the band of each half: the upper half in the
      foreground and the lower half in the background.
   2. A cell of blocks holds one dot, and it takes the band of that dot.
   3. A cell of braille or of octants first takes the band that owns the most
      of its dots. A tie goes to the later band.
   4. In each column of such cells, a band that owns one row of dots or more
      (2 dots) needs a cell of its own colour. Such a band that holds no cell
      takes a cell where it owns dots, from a band that keeps another cell.
      The search can move the one cell of another band to a further cell where
      that band owns dots. `bands::column_owners` holds the rule.
   5. A band thinner than one row of dots needs no cell, and it can show no
      colour.
   6. Two bands that lie inside the same cells, where each cell already holds
      the one cell of another band, cannot both show. The band of rule 3
      keeps the cell.
10. **The fill.** A stacked chart is a filled chart. The widget draws the bands
    also when a caller states `filled(false)`. No field of the file states the
    fill, so no error is possible there.
11. **The line markers.** The markers `Line` and `HeavyLine` draw no fill
    (ADR 0123, rule 6). On a stacked chart they draw the upper edge of each
    band, from the top band down. A lower edge therefore wins a cell that two
    edges share. This decision replaces rule 5 of ADR 0123 for a stacked
    chart. A band of 0 then hides no edge below it.
12. **The legend** names the top band first. Its order is then the order of the
    bands on the screen. Each name keeps the colour of its band, and a cell of
    the legend keeps the legend.
13. **One series** follows the same rules: the axis starts at 0, and a value
    below 0 counts as 0. It draws the filled chart of that series.
14. **The other options.**
    - The fields `axis`, `value_labels`, `step`, `min`, and `max` apply as for
      each other chart.
    - A stacked chart draws no gradient. A widget that gets both draws the
      stack.
    - A diverging chart does not stack. A widget that gets both draws the
      diverging chart.
    - A stacked chart of two series or more moves by whole cells, because its
      bands share cells (ADR 0113, decision 3). A stack of one series moves by
      one column of dots.
15. **The errors.** `Dashboard::validate` returns these errors:
    - `panel "NAME" states the field stack_series. Only a panel of the kind timeseries reads that field`
    - `panel "NAME" states the field stack_series, and a target of it draws below the zero line. A stack starts at the bottom of the axis`
    - `panel "NAME" states the field stack_series and a gradient. Each band of a stack keeps the colour of its series`

Each other rule of ADR 0096, ADR 0111, ADR 0113, ADR 0123, and ADR 0126 holds.
A chart that states no stack draws the cells that it drew before this record.

## Consequences

- A reader reads the height of a band for the value of its series, and the top
  of the stack for the sum.
- A band of braille that is thinner than one cell can take a whole cell in a
  column. It can then look thicker than it is. The glyph of the cell still holds
  the true dots, and the top of the stack keeps its true height.
- In a plot of 2 or 3 rows, a band of 10 percent can lie in one cell with the
  band below it. It then shows no colour in that column. The marker of half
  blocks shows it.
- A data source that declares the `max` of a column sets the top of a stack of
  that column. A memory data source can therefore draw the free memory as the
  space above the stack.
- `bands.rs` reads the dots of a symbol for the four markers that draw dots. A
  later release of ratatui that changes a table of symbols breaks the test
  `the_dots_of_a_symbol_are_the_dots_of_the_table_of_ratatui`.
- A stacked chart costs less than the chart of ADR 0096 for the same series,
  because it draws no chart of the lines.
- Rule 5 of ADR 0123 no longer holds for a stacked chart. Each other rule of
  ADR 0123 holds.

## Measurements

**The red runs.** The tests came before the code. The first red run failed 37
tests of the widgets and of the core, and 1 test of `view.rs`. The red run of
the rule of a short plot failed 3 tests. The section "The tests, red then
green" of the stage 2 report holds the list.

**The test check.** A reader took each rule out of the code in turn, as
section 4.3 of `CLAUDE.md` states. Each run was
`nix develop -c cargo test --no-fail-fast` on the whole workspace.

| rule taken out | tests that failed |
|---|---|
| a band adds the series below it | 22 |
| a hole is a hole of each band above (a value of 0 in place of the hole) | 5 |
| a series adds the value of its line at another moment | 2 |
| an edge breaks where a series below breaks between two moments | 2 |
| a value below 0 adds nothing | 3 |
| two points at one moment add the larger value | 1 |
| the first series lies at the bottom | 15 |
| a dot belongs to the first area that holds it | 18 |
| a tie goes to the later band | 4 |
| a cell takes the band of the most dots | 3 |
| the dots of a cell are the dots of the outer area | 8 |
| a half block shows the band of each half | 2 |
| a band of one row of dots takes a cell | 3 |
| the search moves the cell of another band | 2 |
| a band never takes the only cell of another band | 3 |
| a band thinner than one row of dots needs no cell | 1 |
| the legend names the top band first | 1 |
| no band replaces a cell of the legend | 1 |
| a line marker draws the edges from the top band down | 1 |
| a stack is filled with `filled(false)` (one series, several series) | 1 and 1 |
| a stack draws no gradient | 1 |
| a diverging chart does not stack | 1 |
| the axis starts at 0 | 1 |
| the base of the fill is 0 | 1 |
| a declared `max` holds the top | 2 |
| a stack of two series moves by whole cells | 3 |
| the three errors of `Dashboard::validate` | 1 each |
| `stack_series = false` does not stack | 4 |
| `view.rs` passes the field | 1 |

**A short plot.** A stack of three bands of 60, 25, and 10 percent, on an axis
of 0 to 100, with the marker braille. Each row gives the band of each cell of
a column, from the top cell down. The test
`a_band_of_one_row_of_dots_or_more_keeps_a_cell_of_its_own_colour_in_a_short_plot`
holds these cells.

| rows of the plot | rule of the most dots alone | this record |
|---|---|---|
| 2 | 1, 0 | 1, 0 |
| 3 | 1, 0, 0 | 1, 0, 0 |
| 4 | 1, 1, 0, 0 | 2, 1, 0, 0 |
| 5 | 2, 1, 0, 0, 0 | 2, 1, 0, 0, 0 |

In plots of 2 and 3 rows, the third band shares its one cell with the second
band. That cell is the only cell of the second band. The marker of half
blocks shows the third band in the upper half of that cell in a plot of 3
rows.

**The time of one draw.** A release build drew a chart on 110 by 32 cells. Each
series was a random walk of 300 points. Each loop drew 1000 times into a new
buffer after 50 draws to warm up, and the table gives the best of 5 loops. The
machine had a load average of 125 from other builds, and the chart of ADR 0096
of 8 series took 3.5 to 3.9 ms, against 1.81 ms in ADR 0096.

| series | the chart of ADR 0096 | the stacked chart |
|---|---|---|
| 2 | 1.32 to 1.35 ms | 0.98 to 1.14 ms |
| 4 | 2.09 to 2.22 ms | 1.44 to 1.63 ms |
| 8 | 3.54 to 3.88 ms | 2.19 to 2.53 ms |

A stacked chart took 0.6 to 0.9 of the time of the chart of ADR 0096 in each
pair of the same run. On a machine with no such load, a stack of 8 series
therefore takes about 1.2 to 1.4 ms. This number is inferred, and nobody
measured it. It is under the limit of 2 ms of ADR 0096.

## Designs that the project rejected

- **The name `stacked = true`.** A reader can read "this panel is part of a
  stack of panels".
- **The name `stacking = "normal"`, the form of Grafana.** The word is an -ing
  form, and section 1 of `CLAUDE.md` forbids it outside a technical name.
- **A value of 0 for a hole.** The top of the stack falls by the value that is
  not there, and a reader sees a fall that did not happen. ADR 0069 forbids a
  fall at a hole for the same reason.
- **The sum with the sign of a value below 0.** The band of such a series lies
  inside the band below it. The areas then do not lie one inside the other, and
  a cell cannot show both bands.
- **One value for each series in each column of the grid, and then the sum.**
  The axis needs the sum before the panel knows its columns, because the width
  of the label column follows the labels. A sum of the largest value of each
  series in a column can also pass the largest sum of one moment. The top band
  then passes the axis. The two orders give the same points when the
  series share their moments.
- **The rule of ADR 0096 on a chart of sums.** The line of each band lies on
  the upper edge of that band. A rise of the sum paints the column of the rise
  in the colour of the top band. The prototype of the memory investigation
  also lost the band of the cache in plots of 4 and 5 rows.
- **The first band that reaches a cell takes the cell.** A thin top band never
  shows in the cell of the edge below it.
- **The last band that adds dots to a cell takes the cell.** Each lower band
  loses the cell of its edge, and a thin band takes a whole cell in every
  column.
- **The most dots alone, with no rule of a short plot.** A band of one row of
  dots loses each cell that it shares with a band of more dots. In a plot of 4
  rows the third band of the table above shows no colour.
- **A stack with no fill for `filled(false)`.** Each line then lies at a sum,
  and a reader takes the line for the value of its own series.
- **A stack on each side of a diverging chart.** The two rules give one series
  two bases. The pair is an error, and a later record can add it.
- **A field with the value `percent`, which draws each band as a share of the
  sum.** No use needs it now. A later value or field can add it.
