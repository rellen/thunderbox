# ADR 0149: A panel of the kind strip draws several charts in one border, with one column for each value axis

| field | value |
|---|---|
| Status | Accepted. [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md) replaces the rule for the short forms of the header. [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the fields of one chart. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the label column. [ADR 0170](0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md) replaces the rule for the grid of time of the charts. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `crates/thunderbox-core/src/strip.rs`; `PanelKind::Strip`, `Panel::charts`, `Panel::empty_chart`, `Panel::draws_charts`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`; `crates/thunderbox-widgets/src/strip.rs`; `TimeSeriesPanel::border`, `TimeSeriesPanel::time_axis`, `TimeSeriesPanel::axes_with_no_series`, `TimeSeriesPanel::legend_entries`, and `render_with_a_row_below` in `crates/thunderbox-widgets/src/timeseries.rs`; `Counted::Chart` in `crates/thunderbox-widgets/src/table.rs`; `DashboardView::strip`, `label_widths`, and `render_panel` in `crates/thunderbox-dashboard/src/view.rs`; `DashboardRuntime::plot_dots_of` in `crates/thunderbox-dashboard/src/runtime.rs` |
| Tests | the tests of `crates/thunderbox-core/src/strip_tests.rs`, of `crates/thunderbox-widgets/src/timeseries_bare_tests.rs`, of `crates/thunderbox-widgets/src/strip_tests.rs`, and of `crates/thunderbox-dashboard/tests/strip.rs`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0030](0030-a-set-of-queries-holds-one-job-for-each-panel.md), [ADR 0032](0032-each-rule-of-the-path-of-an-area-holds-a-test.md), [ADR 0039](0039-a-stack-of-charts-can-share-one-width.md), [ADR 0089](0089-the-labels-of-the-axis-of-values-stand-at-the-right.md), [ADR 0105](0105-a-target-can-state-a-name-and-the-runtime-writes-it-on-each-frame.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0107](0107-a-cell-of-a-grid-does-not-hold-a-whole-panel.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md), [ADR 0143](0143-a-short-plot-writes-the-ends-of-its-value-axis.md) |

## Context

The user wrote these words: `investigate what memory categories to trend on
linux and macos and show in stacked charts inside a single panel - make sure
the y axis of each chart is aligned in the same character column regardless of
the size of the y axis labels`.

The investigation compared three designs, and the owner chose a new kind of
panel and its name, `strip`. These facts decided the design:

- ratatui puts the line of the value axis at the left edge plus the widest
  label of the value axis. The first time label, less one cell, also counts. A
  chart of a share writes `100%`, and a chart of a rate writes `1.2Ki/s`. Two
  such charts put their value axes in two columns.
- `NumberFormat::widest_label` gives each unit a fixed width (ADR 0113), and
  `TimeSeriesPanel::label_width` takes a width from outside (ADR 0039). One
  width for every chart therefore puts every value axis in one column.
- Several time series panels in one column of the grid, with
  `align = "column"`, already start at one column. Their borders and their
  axes of time take most of the rows: in a prototype of 16 rows, 4 rows held
  data. The user asked for one panel.
- A chart of today draws a border, a title, a legend, and an axis of time.
  Each part takes rows that a stack of charts needs for its plots.
- The grid panel joins targets to parts by the name of a target (ADR 0105 and
  ADR 0106). ADR 0107 rejected a cell that holds a whole panel, for three
  reasons: a nested panel is a job of the runtime, asks for its own points,
  and needs its own rule for the key `Tab`.

## Decision

### The file

1. A panel of the kind `strip` lists its charts in the table
   `[[panel.chart]]`. A chart holds `title`, `targets` (a list of names of
   targets of the panel), `weight` (default 1), and the fields of one chart:
   `unit`, `decimals`, `scale`, `short`, `bits`, `min`, `max`, `gradient`, and
   `stack_series`.
2. A field that a chart leaves out takes the field of the panel, and then the
   configuration of the column (ADR 0007). `StripChart::fields_in` holds the
   rule. The value `false` of `stack_series` in a chart wins over `true` of the
   panel.
3. The panel alone states `axis`, `value_labels`, `time_labels`, `step`, and
   `marker`. Every chart then draws the same form. The reader rejects these
   fields in a chart.
4. The field `empty_chart` states what a chart with no series does. The value
   `"stays"` is the default: the chart keeps its rows and writes `no data`. The
   value `"leaves"` gives its rows to the other charts.
5. `Dashboard::validate` returns an error in each of these conditions:
   - a panel of another kind states `[[panel.chart]]` or `empty_chart`;
   - a strip holds no chart;
   - a target of a strip states no name, or no chart names it;
   - a chart names no target, a target that the panel does not hold, or one
     target two times;
   - a chart states the weight 0, or a unit that no rule knows;
   - a chart states `scale`, `short`, or `bits`, and its unit is not a count
     of bytes;
   - a chart has a `min` that is not smaller than its `max`;
   - a chart states a gradient that the check of a gradient rejects;
   - a chart draws below the zero line, and it has a `min`, a gradient, or a
     stack;
   - a chart has a stack and a gradient;
   - a chart has the unit `percent`, `seconds`, or `celsius`, and a target of
     it states an input unit.

   A chart "has" a field when the chart states it, or when the panel states it
   and the chart does not. The section "The errors" of the reference page of
   the dashboard file gives each text.
6. The fields `value_labels`, `axis`, `time_labels`, `step`, `marker`,
   `stack_series`, and the field `below` of a target now pass on a strip panel
   too. Their errors on a panel of another kind name both kinds:
   `Only a panel of the kind timeseries or strip reads that field`.
7. The fields `scale`, `short`, and `bits` of a strip panel are the defaults of
   its charts. The check of those fields against the unit of the panel does not
   apply to a strip, and a chart of a share ignores them.

### The options of a chart

8. `TimeSeriesPanel::border(false)` draws no border and no title. The chart
   fills its area, and it draws in one row. The label column takes no more than
   a third of the whole area.
9. `TimeSeriesPanel::time_axis(false)` draws no axis of time, and its plot
   takes those rows. The label column still counts the first time label, so
   the plot keeps its columns.
10. A chart with no border that writes its time labels in the line draws into
    a scratch buffer one row taller than its area. It copies each cell of its
    area. The line of the axis of time then stands in the last row of the area.

### The panel

11. **The label column.** The panel measures every chart that holds a series,
    shown or not, with `measure_label_width_in`. It gives the widest width W to
    every chart through `label_width`. The line of each value axis then stands
    in the column `min(W, inner width / 3)` after the border.
12. **The header row.** Each chart takes one row above its plot. The label
    column of the row stays blank, and the line of the value axis runs through
    it. The text starts at the first column of the plot: the title, then for
    each series a mark `■` in the colour of the series, its name, and its
    newest value. The value takes the format of the axis of the chart. A
    header that does not fit drops the values, then the names, then the marks.
    A title that does not fit alone takes the cut of `clip`. No chart draws a
    legend.
13. **The axis of time.** Only the last chart that the panel shows draws it,
    in the place that `time_labels` states.
14. **The rows.** Each chart needs 2 rows. The axis of time needs 2 rows, 1 row
    in the line, or 0 rows. The panel shows the first k charts, for the largest
    k that fits. The rows that remain go to the charts by weight, with the
    largest remainder, and the first chart wins a tie. When one chart and the
    axis of time do not fit, the axis of time leaves first. One row inside the
    border holds the header row of the first chart, and no plot. The owner
    chose that form on 2026-12-03: the header names the chart and the newest
    value of each series, so the row holds more facts than one row of plot.
15. **The note.** `dropped_text` of `table.rs` counts the charts that do not fit
    at the right of the bottom border: `1 chart does not fit.`,
    `2 charts do not fit.`, or `+2`. A chart that leaves by rule 4 counts in no
    note.
16. **A chart with no series.** A chart that stays draws its axes, blank value
    labels, and the time labels of the window. It writes `no data` in the
    middle of its plot. A last chart with no series therefore still draws the
    axis of time. A panel in which no chart holds a series writes `no data` in
    its middle, as each other panel does.
17. **The rules of a chart.** Each chart is a `TimeSeriesPanel`, so each rule
    of a chart applies with no new code. These rules include the grid of time,
    the round step, the gradient, the stack, the diverging chart, the markers,
    and the short plot. One marker serves every chart, and the key `m` changes
    them together. The panel gives the clock of the dashboard (ADR 0137) to
    every chart, so the clock labels under the last chart take that clock.

### The dashboard

18. The runtime runs one job for the panel with all its targets (ADR 0030).
    `DashboardRuntime::plot_dots_of` gives a strip with `step = "round"` the
    count of a time series panel of the same width. Every chart has the same
    plot width, so one count serves all of them.
19. `DashboardView::label_widths` measures a strip panel with
    `StripPanel::measure_label_width_in`. With `align = "column"`, the panel
    takes the widest width of its stack (ADR 0039).
20. The key `z` shows a strip panel on the whole screen (ADR 0139). The layout
    runs again at that size, so the panel shows more charts and gives them
    more rows.

Each other rule of ADR 0007, ADR 0030, ADR 0039, ADR 0089, ADR 0111, ADR 0113,
ADR 0126, ADR 0138, ADR 0139, ADR 0140, ADR 0142, and ADR 0143 holds. A time
series panel draws the cells that it drew before this record.

## Consequences

- A person reads one moment in one column of every chart. The value axes read
  as one line from the top of the panel to the corner of the axis of time.
- A strip of three charts in 16 rows holds 9 rows of plot. In the prototype of
  the investigation, four time series panels in 16 rows held 4 rows of data.
- A draw of the panel costs the sum of the draws of its charts, and one more
  measure of each chart.
- The header row replaces the legend of each chart. A chart of many series
  shows its names in the header row while they fit, and its marks alone after
  that.
- The box of a legend of a chart with no border takes the plain style. No
  strip draws such a box.
- A later change to `TimeSeriesPanel::render` must keep the path of a chart
  with no border and the labels in the line. That path draws into a scratch
  buffer, and it copies the cells of the area alone.
- Seven records state the error of a field on a panel that is not a time
  series panel. Each of them now carries a note in its status. This record
  replaces the rule of the kinds of panel that read each field. Each other rule
  of those records holds.
- The built-in dashboard shows its memory in a strip panel.
  [ADR 0152](0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md)
  records that panel.

## Measurements

**The red runs.** Each stage wrote its tests first and ran them against stubs:

| stage | tests that failed in the red run |
|---|---|
| the file (`thunderbox-core`) | 44 of 472 tests of the library, and the new doctest |
| the options of a chart | 5 of 8 new tests |
| the panel (`thunderbox-widgets`) | 35 of 39 new tests |
| the dashboard | 6 of 7 new tests |

**The test check.** A reader took each rule out of the code in turn, as
section 4.3 of `CLAUDE.md` states. The reader then ran the tests of the crate
that holds the rule. The reports of the four stages list each rule and its
count. Every rule failed at least one test. Eight rules failed no test at first, and each
now has a test:

- the fields `scale`, `short`, and `bits` of a strip panel are defaults
  (`a_strip_panel_of_percent_can_state_short_for_a_chart_of_bytes`);
- the rule of the legend reads the width inside the border (a legend of
  names of one letter at 28 and 29 cells);
- a chart with no border that draws a message draws it in its area alone
  (`a_chart_with_no_border_writes_a_message_in_the_middle_of_its_area`);
- a header row holds the line only where the charts hold it
  (`a_header_row_holds_the_line_of_the_value_axis_where_the_charts_hold_it`);
- the header writes the newest value
  (`the_header_writes_the_newest_value_of_each_series`);
- the time labels in the line take 1 row
  (`the_time_labels_in_the_line_give_one_more_row_to_the_plots`);
- the strip takes the width of its stack (a rate in bits below the strip);
- the strip takes the marker of the panel (the test reads every glyph).

**The comparison with the chart of today.** A test draws 19 charts in 4 forms
of the axes, 2 places of the time labels, and 7 sizes. Each chart with no
border draws the cells inside the border of the same chart of today, as a
person sees them. A second test holds the same rule for each chart with no axis
of time, for plots of 1 to 9 rows.

**The text of the panel.** The test
`the_text_of_a_strip_of_three_charts_shows_one_column_for_the_value_axes` draws
three charts with the formats `percent` (4 cells), `bytes` with the short form
(7 cells), and `bytes/s` with the short form (9 cells). At 60 by 16 cells, the
line of each value axis stands in column 10:

```
╭memory────────────────────────────────────────────────────╮
│         │pressure ■share 10%                             │
│     100%│      ⣀⡀                          ⣀             │
│      52%│⣠⣴⣶⣿⣿⣿⣿⣿⣿⣿⣶⣦⣤⣄⡀            ⣀⣤⣶⣶⣿⣿⣿⣿⣿⣿⣿⣶⣦⣤⣀      │
│       5%│⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣶⣦⣤⣤⣤⣤⣤⣤⣶⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣶⣤⣤⣤│
│         │swap ■swap 1Gi                                  │
│      4Gi│                                                │
│    2.2Gi│                                                │
│    512Mi│⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶│
│         │swap in and out ■in 75/s ■out 2/s               │
│   64Ki/s│   ⣀⣀⣀⣀⣀⣀⣀⡀                   ⢀⣀⣀⣀⣀⣀⣀⣀⡀         │
│      0/s│⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣶⣶⣤⣤⣄⣀⣀⣀⣀⣀⣠⣤⣤⣶⣶⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣶⣦⣤⣤⣄⣀⣀│
│    2Ki/s│⠛⠛⠛⠿⠿⠿⠿⠿⠿⠿⠛⠛⠛⠛⠛⠋⠉⠉⠉⠉⠉⠉⠉⠉⠉⠙⠛⠛⠛⠛⠛⠿⠿⠿⠿⠿⠿⠿⠛⠛⠛⠛⠛⠋⠉⠉⠉⠉│
│         └────────────────────────────────────────────────│
│       -2m                       -1m                   now│
╰──────────────────────────────────────────────────────────╯
```

At 36 by 7 cells the first chart fits alone, and the line keeps its column:

```
╭memory────────────────────────────╮
│         │pressure ■share 10%     │
│     100%│⢀⣀⣤⣤⣄⡀        ⣀⣠⣤⣤⣄⡀    │
│       5%│⣿⣿⣿⣿⣿⣿⣷⣶⣤⣄⣠⣤⣶⣿⣿⣿⣿⣿⣿⣿⣷⣦⣤⣄│
│         └────────────────────────│
│       -2m           -1m       now│
╰──────────────2 charts do not fit.╯
```

**The time of one draw.** A release build drew the memory panel of three
charts 200 times, after 20 draws to warm up. The table gives the best of 5
loops. The machine had a load average of 10 to 14 from other builds.

| area | strip panel of 3 charts | one stacked chart of 2 series on the whole area |
|---|---|---|
| 110 by 32 cells | 0.66 ms | 0.93 ms |
| 60 by 16 cells | 0.23 ms | 0.28 ms |
| 36 by 7 cells | 0.09 ms | 0.10 ms |

Each chart of a strip is smaller than the whole area, so the panel costs about
the time of one chart of the whole area. The limit of ADR 0096 is 2 ms.

**The picture.** The scene `strip` records `dashboards/strip.toml` at 100 by 24
cells. The picture `docs/media/strip.gif` holds 74,475 bytes, and the
limit of ADR 0130 is 250,000 bytes.

## Designs that the project rejected

- **Several time series panels in one column of the grid, with
  `align = "column"`.** It needs no code, and the value axes already stand in
  one column. Each panel draws a border and an axis of time, so 4 of 16 rows
  held data in the prototype. The field `align` belongs to the whole
  dashboard, the key `z` shows one of the panels, and a short terminal drops
  each panel by itself. The user asked for one panel.
- **An option of the time series panel that draws one small chart for each
  target.** A stack of the memory in use and the cache needs two targets in
  one chart, and so does the pair of a diverging chart.
- **A list `[[panel.chart]]` inside the time series panel.** The fields of a
  time series panel would then mean "the one chart" in one form and "the
  default of each chart" in the other. Each check of a time series panel would
  need a second case, and the layout would join `timeseries.rs`.
- **The legend box of ratatui in each chart.** ratatui hides a legend that takes more than a quarter of the height of a
  chart. A chart of a strip is often 2 to 5 rows high. The header row names each series in every height.
- **An axis of time under each chart.** Each axis takes 2 rows, and every axis
  names the same window.
- **A width of the label column from the charts that fit alone.** A chart that
  does not fit would then move the column when the height of the panel
  changes, as on the full screen.
- **The text `no data` in place of the whole chart with no series.** The line of the value axis would then break in the rows of that chart.
  A last chart with no series would then draw no axis of time.
- **The names `empty = "show"` and `no_series = "hide"` for the option of a
  chart with no series.** Each value of `empty_chart` reads as a sentence about
  the chart: the empty chart stays, or it leaves. The word `leave` is the word
  of the project for a part that gives its room away (ADR 0132).
- **The plot of the first chart in a panel of one row, with no header.** A
  plot of one row shows the shape of one series and its top label, and it
  names neither the chart nor a series. The header names the chart and the
  newest value of each series. The first form of this branch drew the plot,
  and the owner chose the header.
- **The field `fill` in a chart.** The section 5.3 of the investigation named
  it. ADR 0140 states that the dashboard file holds no field for the fill.
