# Stack the series of a chart

This guide makes a time series panel draw a stacked chart. A stacked chart
draws each series on top of the sum of the series before it. The upper edge of
the last series is then the sum of all the series. The share of the processor
that user code takes and the share that system code takes are an example: the
two bands show the two parts, and the top of the stack shows the whole share.

![A stacked chart of the share of user code and the share of system code. The share of user code fills the bottom band, and the share of system code fills the band on top of it. At the right, the same two series with no stack start at the bottom and lie one behind the other. Below them, three series fill three bands.](../../media/stacked_chart.gif)

The panel `cpu` at the left stacks the series `user` and `system`. Look at the
top of its stack: it is the whole share of the processor. The panel at the top
right draws the same two series with no stack, and each area there starts at
the bottom of the axis.

## Stack the series of one panel

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Give the panel one target for each part of the whole. The first target
   lies at the bottom of the stack.
3. Add the field `stack_series = true` to the panel.
4. Remove the field `gradient` of the panel, if the panel states one. Each band
   keeps the colour of its series.
5. Remove the field `below` of each target, if a target states one. A stack
   starts at the bottom of the axis.
6. Remove the field `marker` of the panel, if it states `"line"` or
   `"heavy line"`. A stacked chart draws with no line.
7. Run the program with your dashboard file.

This dashboard file reads the test data, so it needs no server and it shows no
data of the machine. The queries `cpu.user` and `cpu.system` of the data
source `testdata` give two shares whose sum stays inside 0 to 100 percent:

```toml
title = "cpu"
refresh = "1s"

[time]
from = "now-2m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
stack_series = true
grid = { x = 0, y = 0, w = 24, h = 16 }

[[panel.target]]
source = "test"
expr = "cpu.user"
legend = "user"

[[panel.target]]
source = "test"
expr = "cpu.system"
legend = "system"
```

The file `dashboards/stacked.toml` of the repository holds this panel and the
two other panels of the picture. Run it with this command:

```
thunderbox dashboards/stacked.toml
```

## Read the bands

- The band of a series lies between the upper edge of the series below it and
  its own upper edge. Read the height of a band, and not the height of its
  upper edge, for the value of its series.
- The upper edge of the last band is the sum of all the series.
- The legend names the top band first, in the order of the bands on the
  screen. Each name has the colour of its band. A short panel hides the legend
  box. Add the line `legend = "border"` to the panel. The panel then writes the
  legend in its top border, where it takes no row of the plot. The page
  [Time series panel](../reference/panels/timeseries.md#field-legend) states
  the rules.
- A cell of braille shows one colour. In each column, a band of one row of
  dots or more keeps a cell of its own colour where the column has room. A
  thin band can therefore look a little thicker than it is.
- A cell of half blocks can show two bands, one in each half. Press the key
  `m` two times to select the half blocks.
- The key `m` also selects the glyphs `line` and `heavy line`. A stacked chart
  draws with braille while one of those glyphs is on, so each band still shows.
- A hole in one series leaves a hole in its band and in each band above it.

## Choose the top of the axis

The axis of a stacked chart starts at 0. Its top comes from the first of these
rules that applies:

1. The field `max` of the panel.
2. The largest value that the data source attaches to the columns, while the
   sum stays at or below it. A share of use has the largest value 100.
3. The round number above the largest sum.

The field `max_percentile` can lower that top to a top that follows a
percentile of the sums. The section
[Top at a percentile](../reference/panels/timeseries.md#top-at-a-percentile)
states the rule.

State the field `max` when the whole is a fixed number, and the data source
attaches no such value.

## The rules

The page [Time series panel](../reference/panels/timeseries.md#stacked-chart)
states each rule of a stacked chart. The page
[The dashboard file](../reference/dashboard-file.md#second-step-dashboardvalidate)
gives the text of each error.
