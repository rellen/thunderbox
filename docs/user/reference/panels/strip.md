# Strip panel

The kind `strip` draws several charts of values against time, one above the
other, inside one border. The line of the value axis of every chart stands in
the same column of the terminal, whatever the widths of the labels. One moment
then stands in the same column of every chart. Only the last chart draws the
axis of time.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.test]` of the kind
`testdata`. The file `dashboards/strip.toml` of the repository holds the whole
dashboard.

```toml
[[panel]]
title = "machine"
kind = "strip"
grid = { x = 0, y = 0, w = 14, h = 18 }

[[panel.target]]
name = "user"
source = "test"
expr = "cpu.user"
legend = "user"
[[panel.target]]
name = "system"
source = "test"
expr = "cpu.system"
legend = "system"
[[panel.target]]
name = "heat"
source = "test"
expr = "temperature.cores"
legend = "core {{core}}"
[[panel.target]]
name = "in"
source = "test"
expr = "sine"
legend = "in"
[[panel.target]]
name = "out"
source = "test"
expr = "ramp"
legend = "out"
below = true

[[panel.chart]]
title = "cpu"
targets = ["user", "system"]
unit = "percent"
min = 0
max = 100
stack_series = true
weight = 2

[[panel.chart]]
title = "heat"
targets = ["heat"]
unit = "celsius"

[[panel.chart]]
title = "traffic"
targets = ["in", "out"]
unit = "bytes/s"
bits = true
short = true
```

![Three strip panels. The panel machine at the left holds the charts cpu, heat, and traffic, with the labels 100%, 100°C, and 800b/s. The line of each value axis stands in one column, from the first header down to the corner of the axis of time. The panel small at the top right shows its first chart, and its bottom border reads 1 chart does not fit. The panel inside at the bottom right draws its charts with the axis inside the plot. The key z then shows the panel small on the whole screen with both of its charts.](../../../media/strip.gif)

The line of each value axis of the panel `machine` stands in one column. Look
at the labels `100%`, `100°C`, and `800b/s`: they differ in width, and each
one ends at the same line.

## Fields of the panel

A strip panel reads these fields of the table `[[panel]]`:

| field | what it states |
|---|---|
| `title`, `kind`, `grid` | The fields of every panel. |
| `[[panel.target]]` | The queries of the panel. Each target needs a `name`, and a chart names it. |
| `[[panel.chart]]` | The charts, from the top of the panel to the bottom. The panel needs one chart or more. |
| `axis` | The form of the value axis of every chart. It does not set the time axis. The page [Time series panel](timeseries.md#axes-inside-the-plot) states the forms. |
| `value_labels` | The side of the label column where the value labels of every chart stand. |
| `label_width` | The width of the label column of every chart, as a count of cells from 1 to 32. A chart cannot state this field. The section [Label column](#label-column) states the rules. |
| `time_labels` | The time axis of the last chart: `"below"`, `"in the line"`, `"none"`, or `"inside"`. The default is `"below"` for every value of `axis`. The value `"inside"` writes the axis over a row of the plot of the last chart. |
| `step` | The width of one step of the grid of time of every chart. |
| `marker` | The marker of every chart. The key `m` does not change a marker that the panel states. A chart that stacks its series draws with braille in place of `line` and `heavy line`. The section [Line glyph beside a stack](#line-glyph-beside-a-stack) states the rules. |
| `empty_chart` | What a chart with no series does: `"stays"` or `"leaves"`. The section [Chart with no series](#chart-with-no-series) states the rule. |
| `unit`, `decimals`, `scale`, `short`, `bits`, `min`, `max`, `max_percentile`, `gradient`, `stack_series` | The default of each chart. A chart that leaves out one of these fields takes the field of the panel. |

## Fields of a chart

The table `[[panel.chart]]` holds these fields:

| field | type | default | what it states |
|---|---|---|---|
| `title` | text | required | The text at the start of the header row of the chart. An empty text is correct. |
| `targets` | array of text | required | The names of the targets that the chart draws. The order of the list is the order of the series. The first target lies at the bottom of a stack. |
| `weight` | whole number from 1 to 65535 | 1 | The share of the spare rows that the chart takes. |
| `unit`, `decimals`, `scale`, `short`, `bits`, `min`, `max`, `max_percentile`, `gradient`, `stack_series` | as for a time series panel | the field of the panel | The fields of one chart. The page [Time series panel](timeseries.md) states each rule. |

A field that a chart leaves out takes the field of the panel. A field that
neither states takes the value that the data source attaches to the column.
The panel alone states `axis`, `value_labels`, `time_labels`, `step`, and
`marker`, so every chart draws the same form. A stacked chart is the one
exception, as the section
[Line glyph beside a stack](#line-glyph-beside-a-stack) states. The program
rejects those fields in a chart.

The program rejects a `[[panel.threshold]]` table on a strip panel, because a
chart colours no number by a threshold. A chart takes the colour of its series,
or of its gradient.

The program rejects the field `reduce` on a strip panel, because a chart reduces
no column to one number.

Two charts can name the same target.

A chart has a field when the chart states it, or when the panel states it and
the chart does not. A chart that has both `max` and `max_percentile` is an
error, because each of the two sets the top of the axis. A chart can state
`max_percentile = 100` to draw the axis of a chart with no percentile, while
the panel states another percentile.

## Header row

Each chart takes one row above its plot. The row holds the title of the chart.
For each series it then holds a mark `■` in the colour of the series, the name
of the series, and its newest value:

```
│      │ram ■used  9.6Gi ■cache  3.7Gi
```

- The label column of the row stays blank, and the line of the value axis
  runs through it. The lines of the value axes then read as one line from the
  top of the panel to the corner of the axis of time.
- The text starts at the first column of the plot. A form of the axes inside
  the plot starts the text at the first column inside the border.
- The value takes the unit and the format of the labels of the axis of values
  of the chart.
- Each value and the total take one width, which the chart plans before the
  data arrives. A value that is shorter takes spaces at its left. The example
  above declares 64 Gi as the total, so each value takes the 6 cells of
  `63.9Gi`. The names and the marks therefore never move when a value changes,
  and the header keeps one form at each refresh. The page
  [Time series panel](timeseries.md#width-of-each-value) states the rule.
- A stacked chart names the top band first.
- A header that does not fit takes the shorter names that the targets state,
  first with the values and then without them. It then drops the names, then
  the top of the axis, and then the total. The section
  [Total in the header](#total-in-the-header) states the forms. A title that
  does not fit alone loses its end, and a full stop marks the cut.
- The header is the legend of the chart, so no chart draws a legend box. The
  program rejects the field `legend` of a time series panel on a strip panel.
- The legend in the top border of a time series panel writes each entry in
  the same form. Two rules of that legend differ from the rules of the header
  row:
  - That legend lists the upper side of a diverging chart first. The header
    row keeps the order of the file.
  - That legend gives the mark of a chart of one series with a gradient the
    colour of the gradient at the newest value. The header row gives the mark
    the colour of the series.

  The page [Time series panel](timeseries.md#field-legend) states that legend.

## Total in the header

A header that has no room for the names of the series shows the title and the
total. The header takes the first of these forms that fits its row:

| form | example |
|---|---|
| The title, and for each series its mark, its name, and its value. | `ram ■cache  9.1Gi ■wired  5.5Gi ■apps 20.3Gi` |
| The title, and for each series its mark, each shorter level of its name, and its value. | `ram ■cache  9.1Gi ■w  5.5Gi ■apps 20.3Gi` |
| The title, and for each series its mark and its name. | `ram ■cache ■wired ■apps` |
| The title, and for each series its mark and each shorter level of its name. | `ram ■cache ■w ■apps` |
| The title, the total, and the top of the axis. | `ram 34.9Gi of 64Gi` |
| The title and the total. | `ram 34.9Gi` |
| The title alone. | `ram` |

The second form and the fourth form appear only when a target states shorter
names in its field `legend`. The example states `legend = ["wired", "w"]` for
the band `wired`, and one name for each other band. A level of the names
changes every name of the header at once. A series whose list is shorter keeps
its last name. The page [Legend patterns](../legend-patterns.md#shorter-names)
states the rules of the list.

A header never draws the marks with no names. The rules of the total:

- The total of a stacked chart is the sum of the newest values of its series.
  That sum is the top edge of the stack. A value below 0 adds 0. A series with
  a hole in its newest column adds its newest value that exists. The full form
  shows that value beside the name of the series.
- The total of a chart that does not stack is the newest value of its first
  series. A diverging chart takes the first series above the zero line.
- A chart that holds no value shows no total. Its header then skips the two
  forms with the total.
- The top is the `max` that the chart states, or else the `max` of the panel.
  When neither states a `max`, the top is the `max` that the columns of the
  data source declare. A diverging chart reads the columns above the zero
  line. A chart with no `max` of any kind shows no top. The round end of the
  data is not a top, because it is not a fact of the machine.
- The field `max_percentile` changes no top of a header. The top of the axis
  of such a chart can lie below the top of the header.
- The total and the top take the unit and the format of the labels of the axis
  of values of the chart. The header of every chart of the panel follows these
  rules.
- The total takes the planned width of the values of the chart, as each value
  does. The top is one number that a limit states, so it takes the width of
  its own text. Each form therefore takes the same width at each refresh, and
  the header measures that width before it selects a form.

## Label column

Each chart plans the width of its labels before the data arrives, by the rules
of the time series panel. The page
[Time series panel](timeseries.md#the-label-column) states them: the field
`label_width`, then a known range of the axis, then the widest label of the
unit. The panel takes the widest planned width of the charts that it draws, and
it gives that width to every chart. The line of each value axis then stands in
the same column, and the widest label starts in the first cell inside the
border. No width comes from the values that a chart holds now, so the line
never moves while the data changes.

These rules hold for the panel:

- A chart that does not fit gives no width. The set of the charts that the
  panel draws depends on the height of the panel, and not on the data. A panel
  that grows by some rows can show one more chart, and the column can then
  take the width of that chart.
- A panel that states `label_width` gives that width to every chart that it
  draws. A label that is wider shows the symbol `—` in place of its number.
- With the time labels below the line, the column also holds the first time
  label under the last chart, less one cell. With the time labels in the line,
  or with no time labels, it holds no time label.
- A chart with no series that stays writes blank labels. It gives the column
  no width of its own.

The table below gives the planned width of the charts of the built-in panel
`memory` over the data source `testdata`. That data source declares the
smallest value 0 for each signal.

| chart | known range | widest label | cells |
|---|---|---|---|
| `ram` | 0 to the total memory of 16 Gi | `16Gi` | 4 |
| `swap` | 0 to the swap total of 4 Gi | `4Gi` | 3 |
| `pressure` | 0 to 100 | `100%` | 4 |

A chart with no known range takes the widest label of its unit:

| unit of the chart | widest label | cells |
|---|---|---|
| `percent` | `100%` | 4 |
| `celsius` | `100°C` | 5 |
| `duration` | `999:59:59` | 9 |
| `bytes` with `short = true` | `999.9Gi` | 7 |
| `bytes/s` with `short = true` | `999.9Gi/s` | 9 |
| `bytes/s` with `bits = true` and `short = true` | `999.9Gib/s` | 10 |

A chart gives no more than a third of the width inside the border to the
labels. Every chart of a strip has the same width, so each one keeps the same
third.

A dashboard that states `align = "column"` gives one width to a stack of
panels. A strip panel then takes the widest width of its stack, as a time
series panel does. The page
[Start each chart of a stack at the same cell](../../how-to/start-each-chart-of-a-stack-at-the-same-cell.md)
states the rule.

## Rows of the charts

- Each chart needs 2 rows: its header row and 1 row of plot.
- The axis of time under the last chart needs 2 rows, or 1 row with
  `time_labels = "in the line"`. It needs no row with `time_labels = "none"`.
  It needs no row with `time_labels = "inside"` either, because the last chart
  writes the axis over a row of its own plot. A last chart that diverges takes
  the last row of its upper side, and each other last chart takes the last row
  of its plot. The page
  [Time series panel](timeseries.md#time-axis-inside-the-plot) states the
  rules. The field `axis` does not change this count. The default of `time_labels` is
  `"below"` for every value of `axis`, so a panel that states
  `axis = "inside"` and no `time_labels` draws the axis of time.
- The panel shows the first charts in the order of the file, as many as fit.
- The rows that remain go to the charts in the ratio of their weights. Each
  chart takes the whole part of its share, and each row that is left goes to
  the chart with the largest remainder. Of two equal remainders, the first
  chart takes the row.
- When one chart and the axis of time do not fit, the axis of time leaves
  first. When one chart does not fit alone, the one row holds the header row
  of the first chart, and no plot.
- A note at the right of the bottom border counts the charts that do not fit:
  `1 chart does not fit.`, `2 charts do not fit.`, or the short form `+2`.

Press `z` to show the selected panel on the whole screen. The panel then holds
more rows, so it shows more charts, and each chart takes more rows by its
weight. The page
[Show one panel on the whole screen](../../how-to/show-one-panel-on-the-whole-screen.md)
states the keys.

## Chart with no series

A chart holds no series when no target of the chart gives a series with a
value. The field `empty_chart` of the panel states what such a chart does:

| value | what the chart does |
|---|---|
| `"stays"` | The chart keeps its rows. Its header holds the title alone. Its plot holds the line of the value axis and the text `no data`. This value is the default. |
| `"leaves"` | The chart takes no row, and the other charts take its rows. The note on the bottom border does not count it. |

A panel in which no chart holds a series writes `no data` in its middle, in
both forms.

## Grid of time

The charts of a strip panel share one axis of time, so they share one grid of
time. Each chart puts a moment in the same column of dots in every frame, and
the charts move at the same moments.

- A chart of two series or more moves by whole cells. A plot of one row with a
  gradient also moves by whole cells. A chart of one series moves by one column
  of dots.
- When one chart of the panel moves by whole cells, every chart that the panel
  draws moves by whole cells. The newest point of each chart then stands in the
  same column of dots.
- A panel whose charts all move by one column of dots keeps that step.
- A chart that leaves for lack of rows does not change the step of the others.

[Architecture decision record 0170](../../../contributor/adr/0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md)
states the rule.

## Line glyph beside a stack

A strip panel can hold a chart that stacks its series beside a chart that does
not. These rules hold while the marker of the panel is `line` or `heavy line`:

- The chart that stacks draws with braille, as a stacked
  [time series panel](timeseries.md#stacked-chart) does.
- Each other chart draws its line.
- Every chart takes the grid of time of braille, which holds 2 columns of dots
  in each cell. One moment then stands in the same cell of every chart. The
  charts move by whole cells, and a cell of a line holds the largest value of
  its 2 columns of dots.
- Each target of the panel asks its data source for the points of braille.
- The program rejects a strip panel that states one of the two markers while
  each of its charts stacks. No chart would draw with that marker.

A panel with no stacked chart keeps the grid of the line, which holds 1 column in
each cell.
[Architecture decision record 0210](../../../contributor/adr/0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md)
states the reason.

## Rules that each chart keeps

Each chart is a time series chart, so each rule of that chart applies:

- the grid of time, so one moment stands in the same column of every chart. The section [Grid of time](#grid-of-time) states the move;
- the round step of the field `step`;
- the field `gradient` for a chart of one series;
- the stacked chart of the field `stack_series`;
- the top at a percentile of the field `max_percentile`. The program keeps
  the top of each chart by itself;
- the diverging chart of a target that states `below = true`;
- each marker, and the key `m`. The section [Line glyph beside a stack](#line-glyph-beside-a-stack) states the rule for a stacked chart;
- the field `clock` of the dashboard, which writes the clock labels of a held
  window under the last chart;
- the short plot, which writes the two ends of its axis.

The page [Time series panel](timeseries.md) states each of these rules.

## Errors

The program checks a strip panel and each chart when it reads the file. The
page [The dashboard file](../dashboard-file.md#second-step-dashboardvalidate)
gives the text of each error.

## Pages that give the reason

- [Show several charts in one panel](../../how-to/show-several-charts-in-one-panel.md)
  shows the steps.
- [Architecture decision record 0149](../../../contributor/adr/0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md)
  states each rule, and the designs that the project rejected.
- [Architecture decision record 0165](../../../contributor/adr/0165-a-series-can-state-shorter-forms-of-its-legend-name.md)
  states the rules of the shorter names in the header.
