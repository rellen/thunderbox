# Show several charts in one panel

This guide makes one panel draw several charts, one above the other, inside
one border. A panel of the kind `strip` does this. The labels of the charts
can differ in width, as `100%`, `100°C`, and `800b/s` do. The line of the value
axis of every chart still stands in the same column. One moment then stands in
the same column of every chart.

![Three strip panels. The panel machine at the left holds the charts cpu, heat, and traffic, with the labels 100%, 100°C, and 800b/s. The line of each value axis stands in one column, from the first header down to the corner of the axis of time. The panel small at the top right shows its first chart, and its bottom border reads 1 chart does not fit. The panel inside at the bottom right draws its charts with the axis inside the plot. The key z then shows the panel small on the whole screen with both of its charts.](../../media/strip.gif)

The panel `machine` at the left holds three charts. Look at the line of each
value axis: it stands in one column, from the header of the first chart down to
the corner of the axis of time. The panel `small` shows its first chart alone,
and the key `z` then shows it on the whole screen with both charts.

## Draw several charts in one panel

1. Add a table `[[panel]]` with `kind = "strip"`.
2. Add a table `[[panel.target]]` for each query, and give each target a
   `name`.
3. Add a table `[[panel.chart]]` for each chart, from the top of the panel to
   the bottom.
4. Give each chart a `title`, and the list `targets` of the names of its
   targets.
5. Give each chart the fields of one chart, such as `unit`, `min`, and `max`.
6. Run the program with your dashboard file.

This dashboard file reads the test data, so it needs no server and it shows no
data of the machine:

```toml
title = "strip"
refresh = "1s"

[time]
from = "now-2m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "machine"
kind = "strip"
grid = { x = 0, y = 0, w = 24, h = 18 }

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

The file `dashboards/strip.toml` of the repository holds this panel and a
second, smaller panel. Run it with this command:

```
thunderbox dashboards/strip.toml
```

## Give a chart more rows

Each chart takes one header row and one row of plot at the least. The rows
that remain go to the charts in the ratio of their weights. Add the field
`weight` to a chart:

```toml
[[panel.chart]]
title = "cpu"
targets = ["user", "system"]
unit = "percent"
weight = 2
```

The chart `cpu` then takes two rows for each row of a chart that states no
weight.

## State a field for every chart

A chart that leaves out a field takes the field of the panel. Write a field
that every chart shares on the panel, and write the field of one chart on
that chart:

```toml
[[panel]]
title = "memory"
kind = "strip"
short = true
grid = { x = 0, y = 0, w = 12, h = 16 }
```

Each chart of a count of bytes then writes the short form, as `15.5Gi`. A chart
of a share ignores the field.

## Choose what a chart with no series does

A data source can give no series for a target. A machine with no swap area
gives no series of swap, for example. By default, such a chart keeps its rows
and writes `no data`. Add the field `empty_chart = "leaves"` to the panel to
give the rows of such a chart to the other charts:

```toml
[[panel]]
title = "memory"
kind = "strip"
empty_chart = "leaves"
grid = { x = 0, y = 0, w = 12, h = 16 }
```

## Read the panel

- The header row of each chart names each series, with its newest value. A
  chart with no room for the names shows its total, for example
  `ram 34.9Gi of 64Gi`. The page [Strip panel](../reference/panels/strip.md#total-in-the-header)
  states the forms.
- Only the last chart draws the axis of time. Its labels name the window of
  every chart.
- A short panel shows the first charts that fit. A note on the bottom border
  counts the others, as `2 charts do not fit.` or `+2`. Press `Tab` to select
  the panel, and press `z` to show it on the whole screen with every chart.
  Press `Esc` to return.

## The rules

The page [Strip panel](../reference/panels/strip.md) states each rule. The page
[The dashboard file](../reference/dashboard-file.md#second-step-dashboardvalidate)
gives the text of each error.
