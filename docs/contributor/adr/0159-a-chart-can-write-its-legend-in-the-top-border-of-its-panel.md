# ADR 0159: A chart can write its legend in the top border of its panel

| field | value |
|---|---|
| Status | Accepted. [ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md) replaces the rule for the forms of the legend and the fact of a terminal of 97 columns. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the width of a value. [ADR 0173](0173-a-panel-can-write-its-legend-values-as-whole-numbers-of-at-most-three-digits.md) replaces the rule for the format of a legend value in a panel that states `legend_decimals`. |
| Recorded | 2026-12-07 |
| Source | The owner of the project wrote "these two need a legend" beside a picture of the panels `user+system` and `network` on 2026-12-07. |
| Code | `ChartLegend`, `Panel::legend`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`; `MARK`, `entry_spans`, and `border_legend` in `crates/thunderbox-widgets/src/legend.rs`; `legend_padding_texts` and `padding_spans` in `crates/thunderbox-widgets/src/panel.rs`; `TimeSeriesPanel::legend`, `TimeSeriesPanel::show_legend`, `border_entries`, `draw_border_legend`, `hides_the_legend`, and `newest` in `crates/thunderbox-widgets/src/timeseries.rs`; `header` in `crates/thunderbox-widgets/src/strip.rs`; `DashboardView::time_series` in `crates/thunderbox-dashboard/src/view.rs`; the panels `user+system` and `network` of `crates/thunderbox/src/default.toml` |
| Tests | `a_time_series_panel_reads_each_text_of_the_field_legend_and_writes_it_back`, `a_panel_that_states_no_legend_writes_no_field_and_takes_the_box`, `the_field_legend_of_a_panel_and_the_field_legend_of_a_target_are_two_fields`, `the_reader_rejects_a_text_of_legend_that_is_not_one_of_the_three_texts`, and `validate_returns_an_error_for_legend_on_a_panel_that_is_not_a_time_series` in `crates/thunderbox-core/src/chart_legend_tests.rs`; the tests of `crates/thunderbox-widgets/src/legend.rs` and of `crates/thunderbox-widgets/src/timeseries_legend_tests.rs`; `crates/thunderbox-dashboard/tests/border_legend.rs`; `only_the_panels_user_and_system_and_network_write_their_legend_in_the_border`, `the_panels_user_and_system_and_network_write_their_legend_in_the_top_border`, `the_legend_of_the_panel_user_and_system_needs_a_terminal_of_97_columns`, and `the_default_dashboard_names_each_core_by_its_position` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0112](0112-the-title-of-a-panel-can-have-padding-on-each-side.md), [ADR 0116](0116-a-panel-title-can-stand-between-square-corners-and-the-built-in-dashboard-uses-round-corners.md), [ADR 0125](0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0150](0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md), [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md) |

## Context

A time series panel shows the legend of ratatui: a box in a corner of the
plot, with one row for each series. ratatui hides that box when it needs more
than a quarter of the width or of the height of the plot. The code hides it
also when the panel is under 30 cells wide, and when the chart holds one
series.

The owner looked at the built-in dashboard in a real terminal, and wrote
"these two need a legend" beside the panels `user+system` and `network`. Each
panel draws two colours, and neither panel shows a legend:

- The panel `user+system` is a stacked chart
  ([ADR 0140](0140-a-chart-can-stack-its-series.md),
  [ADR 0150](0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md)).
  Its plot holds 5 rows. The box needs 4 rows, and ratatui gives it a quarter
  of 5 rows.
- The panel `network` is a diverging chart
  ([ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md)) with
  the axis `inside`
  ([ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md)).
  Its plot also holds 5 rows. Its targets stated no name, so the series were
  `network.rx` and `network.tx`.

A larger terminal helps little. The grid scales its 25 rows onto the height of
the terminal, and the panel `user+system` holds 7 of them. Its plot needs 16
rows for a box of 4 rows, and 32 columns for a box of 8 columns. By the
arithmetic of the grid, the box therefore shows only on a terminal of about 70
rows and 120 columns or more.

The top border of a panel holds the title and its padding. ADR 0112 and ADR
0116 state the padding
([ADR 0112](0112-the-title-of-a-panel-can-have-padding-on-each-side.md),
[ADR 0116](0116-a-panel-title-can-stand-between-square-corners-and-the-built-in-dashboard-uses-round-corners.md)).
The rest of the border is an empty line. The header row of a strip chart
already writes a mark, a name, and a value for each series in one row. ADR
0149 and ADR 0154 state that row
([ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md),
[ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md)).

## Decision

### The field

A time series panel can state the field `legend`:

- `"box"`: the legend of today. This value is the default, and a panel that
  states no field draws exactly the panel of before.
- `"border"`: the legend stands in the top border of the panel, at the right
  end.
- `"none"`: no legend.

`Dashboard::validate` rejects the field on each other kind of panel, with the
text `panel "NAME" states the field legend. Only a panel of the kind timeseries
reads that field`. A strip panel keeps its header row, so `Dashboard::validate`
rejects the field on a strip panel too. The reader rejects a text that is not
one of the three texts.

`TimeSeriesPanel::legend` takes the value. `TimeSeriesPanel::show_legend`
stays as a short form: `true` states `"box"`, and `false` states `"none"`. Each
caller of before, the strip panel among them, therefore draws the same panel.

### The form

The legend holds an entry for each series: the mark `■` in the colour of the
series, its name, and its newest value. An example is `■system 5% ■user 12%`.
The function `entry_spans` of `legend.rs` builds the entries, and the header
row of a strip chart calls the same function. A reader therefore meets one
form in both places.

- The value takes the number format of the panel: its unit, its decimals, its
  scale, its short form, and its form in bits. It is the format of the labels
  of the axis of values.
- The newest value is the value of the latest moment of the series, as in the
  header row of a strip chart.
- A stacked chart lists the top band first, as the header row does.
- A diverging chart lists each series above the zero line first, and then each
  series below it. Each side keeps the order of the file. The legend then
  reads in the order of the plot, from the top down. The header row of a strip
  chart keeps the order of the file, because that rule belongs to ADR 0149.
- A chart of one series also shows the legend, because the legend covers no
  part of the plot and it gives the newest value.
- A chart of one series with a gradient draws no cell in the colour of the
  series. Its mark takes the colour of the gradient at the newest value.

**The mark of a side.** Each mark is `■`, also on a diverging chart. The
project examined `▲` above the zero line and `▼` below it, and rejected them.
Beside a number, a triangle reads as a value that rises or falls, and many
dashboards use it for that. The colour already ties each name to its side, and
the order follows the plot from the top down. One mark also keeps one form for
the legend and for the header row.

### The place

The top border reads, from the left: the corner, the title part, the line,
the legend part, and the corner. These rules hold:

1. The title part is the title and its padding, by the rules of ADR 0112 and
   ADR 0116. The legend never changes it, and it never cuts the title.
2. At least one cell of the line stands between the title part and the legend
   part.
3. The legend part ends at the cell before the right corner. The corner stays.
4. The legend takes the padding style of the title. It stands at the other end
   of the border, so the two sides of its padding change places. The forms `corners` and `square` put
   the right corner of the title before the legend. They put the left corner
   of the title and one cell of the line after it:
   `╭─╮user+system╭──╮■system ■user╭─╮`. The forms `none` and `space` take the
   texts of the title. A dashboard that states two texts puts the left text
   before the legend and the right text after it. One cell of the line follows
   the right text, unless that text ends with a space. Each padding character
   takes the style of the border, and the border of a selected panel takes
   the colour of the selection.
5. The legend takes the first form that fits: each entry with its value, then
   each entry with no value. When neither form fits, the whole legend leaves.
   The legend never drops one entry alone, never cuts a name, and never draws
   a mark with no name. The owner rejected a mark with no name for the header
   row in ADR 0154.
6. The legend writes each span over the cells of the border, as ratatui writes
   the title. Each cell of the title keeps each part of the style of the
   border that the title does not state. Each cell of the legend follows the
   same rule. The mark states the colour of its series, and the name and the
   value state the style `text` of the theme. The background and each
   modifier of the border stay under them. The default theme gives the border
   no background. A program that embeds the panel can give the border a
   background, and the title and the legend then stand on that background.

### The order of the parts of the top border

1. `panel_block` draws the border, the title, and the padding of the title.
2. The chart draws inside the border.
3. `draw_border_legend` writes the legend as the last step, into cells of the
   line alone.

No other part writes into the top border of a time series panel. The tees of
a grid border
([ADR 0125](0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md))
belong to a grid panel. A note that counts dropped parts, such as `+3`, stands
in the rows or in the bottom border of its own kind of panel. A time series
panel draws no note. `Dashboard::validate` rejects the field `legend` on a grid
panel and on each other kind, so a legend never meets a tee or a note. The box
of ratatui never shows beside a legend in the border. A chart with no border,
such as a chart of a strip panel, writes no legend in a border.

### The built-in dashboard

The panels `user+system` and `network` state `legend = "border"`. The targets
of the panel `network` state the names `in` and `out`. The project chose these
names over `rx` and `tx`. `in` and `out` are plain words. `rx` and `tx` are
abbreviations of receive and transmit, which the text of the screen does not
define (CLAUDE.md section 1, rule 9). The two pairs differ by one cell.

This record replaces the rule of
[ADR 0150](0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md)
for the legend of the panel `user+system`. Before this record, the title named
the bands, and the key `z` showed the legend on the whole screen. Each other
rule of ADR 0150 holds.

## Consequences

- The scene `app` changes: the top border of the panels `user+system` and
  `network` holds a legend. No other scene states the field, so no other
  picture changes.
- The legend of the panel `user+system` needs a terminal of 97 columns or
  more. That panel takes 8 of the 24 columns of the grid. Its title part
  `─╮user+system╭` takes 14 cells, and the form with the names takes 16
  cells with its padding. With one cell of the line and the two corners, the
  panel needs 33 cells. A terminal of 96 columns gives it 32 cells, and a
  terminal of 80 columns gives it 27 cells. A terminal of fewer than 97
  columns therefore shows the title alone. The panel `network` shows `■in ■out` on a terminal
  of 80 columns. The test
  `the_legend_of_the_panel_user_and_system_needs_a_terminal_of_97_columns`
  holds both facts.
- On a terminal of 110 columns, each of the two panels is 37 cells wide, and
  its border holds 35 cells between the corners. The border of the panel
  `user+system` then holds the names alone: `■system ■user`. Its values need
  at least 2 cells more. The border of the panel `network` holds the values
  while the two values together hold 11 characters or fewer, as in
  `■in 43/s ■out 16/s`. A value such as `1.2Mi/s` leaves the names alone. The
  key `z` shows a panel on the whole screen, and its border then holds the
  values.
- On the whole screen, the two panels show no box. They show the legend in the
  border.
- The names of the series of the panel `network` are now `in` and `out`, in
  each place that shows them.
- A panel that states no field draws the screen of before. The test
  `a_file_that_states_no_legend_draws_the_screen_of_today` holds that screen,
  as the code of commit `26f0004` drew it.
- A change to `entry_spans` changes the legend and the header row of a strip
  chart together. A change to the padding of the title must change
  `legend_padding_texts` too.

## Measurements

**The red run.** The tests came first. A stub let them compile. The stub held
these parts:

- the enum `ChartLegend`, the field `Panel::legend`, and the builder;
- a function `border_legend` that returned `None`;
- a function `legend_padding_texts` that returned two empty texts;
- no check in `validate`.

On that stub, 24 of the 40 new tests and the one changed test failed:

| target | tests that failed |
|---|---|
| `thunderbox-core`, `chart_legend_tests` | 1 of 6 |
| `thunderbox-widgets`, `legend::tests` | 5 of 9 |
| `thunderbox-widgets`, `timeseries::legend_tests` | 12 of 17 |
| `thunderbox-dashboard`, `tests/border_legend.rs` | 4 of 6 |
| `thunderbox`, `tests/default_dashboard.rs` | 2 new tests of 2, and the changed test |

The changed test is `the_default_dashboard_names_each_core_by_its_position`.
It expected the names `network.rx` and `network.tx`, and the targets now name
their series `in` and `out`.

Each test that passed on the stub holds one of two kinds of rule. The first
kind is "the legend draws nothing here". The second kind is "the reader reads
the field", and the stub held the field. The test check below shows that each
of them fails when its rule leaves. The 6 tests of `tests/border_legend.rs`
also ran on the code of commit `26f0004`. 5 of them failed there, because
that code rejects the field `legend`. The sixth test held no screen yet. Its run wrote the screen of that
code, and the test now holds that screen.

**The test check.** A reader took each rule out of the code in turn and ran
`cargo test --no-fail-fast` for the whole workspace. Each rule failed at least
one test:

| rule taken out | tests that failed |
|---|---|
| `validate` rejects the field on another kind | 1 |
| a panel that states no field takes the box (the view takes the border) | 2 |
| the view gives the field to the chart | 5 |
| the default of `TimeSeriesPanel` is the box | 22 |
| the border legend shows no box | 3 |
| `show_legend(false)` states no legend | 3 |
| the form with the values comes first | 14 |
| the form with no value comes second | 6 |
| the form with no value comes before the form with the values | 14 |
| one cell of the line stands after the title | 7 |
| the legend reads the width of the title | 9 |
| the legend never draws a mark with no name | 18 |
| the legend ends at the cell before the corner | 16 |
| the forms `corners` and `square` put one cell of the line after the legend | 6 |
| a stated right text takes one cell of the line unless it ends with a space | 1 |
| a padding character takes the style of the border | 2 |
| a diverging chart lists the upper side first | 4 |
| the mark of a chart of one series takes the colour of the gradient | 1 |
| each value takes the format of the panel | 20 |
| a stacked chart lists the top band first | 14 |
| a chart with no border writes no legend in a border | 1 |
| a panel too small to draw writes no legend | 1 |
| the selected border gives the padding its colour | 1 |
| the panel writes the legend as its last step | 15 |
| a legend with no entry draws nothing | 1 |
| the panel `network` states the field | 2 |
| the panel `user+system` states the field | 2 |
| the targets of the panel `network` state `in` and `out` | 3 |
| a value is the newest value of its series, and not its largest value | 2 |
| the mark of a chart of one series with a gradient takes the colour at the newest value, and not at the largest value | 1 |
| each cell of the legend keeps each part of the style of the border that its span does not state | 1 |

The first run of the rule "a panel too small to draw writes no legend" failed
no test, so the reader added the test
`a_panel_too_small_to_draw_draws_no_legend`.

A review of the commit found that no test held the last three rules of the
table. Each fixture rose to its newest value or held one value, so the newest
value was also the largest value. The reader added the test
`each_value_is_the_newest_value_of_its_series_and_not_its_largest_value` and a
series that falls from 90 to 10 in the test of the gradient. A loop of the
first version reset each cell of the legend before it wrote the legend. A
border with a background then drew the title on that background and the
entries on the default background. The reader removed the loop, and added the
test
`each_cell_of_the_legend_keeps_the_background_and_the_modifier_of_the_border_as_the_title_does`.
That test failed on the first version. The counts of the table come from the
runs after these additions.

Two runs of the check also failed the test
`a_dashboard_that_states_no_marker_draws_the_screen_of_before` of
`crates/thunderbox-dashboard/tests/marker.rs`. Its dashboard states no field
`legend`, and the test passed in five runs alone. It draws two screens of a
window that moves with the clock, and the load of the machine can put a moment
between them.

**The panels in their place.** The test
`the_panels_user_and_system_and_network_write_their_legend_in_the_top_border`
draws the built-in dashboard on 110 by 30 cells, over the data source testdata
and the padding `corners`. The top borders read
`╭─╮user+system╭─────╮■system ■user╭─╮` and
`╭─╮network╭────╮■in 43/s ■out 16/s╭─╮`. The numbers come from testdata.

## Designs that the project rejected

- **The box of ratatui with a smaller limit.** The box would stand over the
  data. The box of the panel `user+system` is 8 cells wide and 4 rows high. The
  plot of that panel holds 30 columns and 5 rows. The box would cover 4 of the
  5 rows of the newest 8 columns, which hold the newest 32 seconds of a window
  of 2 minutes. Those are the values that a reader watches most.
- **A header row inside the plot.** Take a row such as the header row of a
  strip chart. It would take 1 of the 5 rows of the plot of each panel, which
  is a fifth of its height. The plot of a short chart has no row to spare.
- **A legend in the bottom border.** The time labels and the axis stand near
  that border. The panel `user+system` writes its time labels in the line of
  the axis of time. That line is the row above the bottom border
  ([ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md)).
  A legend there would stand directly below `-2m`, `-1m`, and `now`, in text
  of the same size. A strip panel also uses its bottom border for its note of
  the charts that do not fit.
- **A mark that shows the side of a diverging chart.** The section "The mark
  of a side" above states the fault of `▲` and `▼`.
- **A legend that drops one entry at a time.** A reader would count the series
  of the legend and believe that the chart holds no more. The whole legend
  leaves instead.
- **A legend that cuts a long name.** Two names that start with the same
  letters would read as one name. The form with no value comes first, and then
  the whole legend leaves.
