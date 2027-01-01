# Repair a chart that one spike makes flat

This guide gives the plot of a chart to the usual values when one spike takes
the whole height.

The top of the axis of values is the round number above the largest value in
the window. One spike of a network can be a hundred times the usual rate. The
usual rate then lies in the bottom row of the plot, and a reader sees a flat
line. The field `max_percentile` puts the top at 1.2 times a percentile of
the values. A percentile is the value below which that percent of the values
lie. The axis then changes rarely.

## Set the top by a percentile

1. Find the panel of the kind `timeseries` or `strip` in your dashboard file.
2. Remove the field `max` of the panel, if the panel states one. The field
   `max` also sets the top, and the program rejects the pair.
3. Add the line `max_percentile = 90` to the panel. A larger number keeps more
   values below the top. A smaller number gives more room to the usual values.
4. Run the program with your dashboard file.

This dashboard file draws the bytes that the network cards of the machine
receive, two times. The left chart takes the top of the largest value. The
right chart takes the top of the 90th percentile:

```toml
title = "network"
refresh = "1s"

[source.machine]
kind = "sysinfo"
history = "24h"

[[panel]]
title = "the largest value"
kind = "timeseries"
unit = "bytes/s"
short = true
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "machine"
expr = "network.rx"

[[panel]]
title = "the 90th percentile"
kind = "timeseries"
unit = "bytes/s"
short = true
max_percentile = 90
grid = { x = 12, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "machine"
expr = "network.rx"
```

![Two charts of one rate in a fixed window of two minutes. The chart the largest value ends its axis at 16Mi/s, and its spike reaches the top row. The chart the 90th percentile ends its axis at 8.3Mi/s. Its usual values fill the plot, its spike stops at the top, and the top cells of the spike are white.](../../media/max_percentile.gif)

The picture draws two such panels over the data source testdata, in a window
that stands still. The axis of the left chart ends at `16Mi/s`, the round number
above the spike. The axis of the right chart ends at `8.3Mi/s`, which is 1.2
times the 90th percentile with two significant digits. Look at the top of the
right chart. The spike stops there, and the top cells of the spike are white.

## Know how the top moves

- The first top of the right chart is 1.2 times the 90th percentile of the
  values in the window. The program rounds it up to two significant digits of
  the label, so a label reads `520Ki/s`, and not a round number. The labels
  state that top.
- The top grows at once when the percentile passes it. The top shrinks only
  when the percentile falls below half of it. In each other frame, the top
  stays.
- A new time range, a new value of a variable, and a new dashboard file
  start the top again at 1.2 times the percentile.
- A value above the top draws at the top of the plot. The top cell of its
  column takes the colour white, so a reader sees that the value passes the
  top. Read the left chart for the size of such a value.
- The field has no effect until the window holds enough values. The percentile
  90 needs 10 values.
- The field never raises the top. A chart keeps the top of a panel with no
  field when that top is lower.
- A diverging chart takes the percentile of each side by itself. The built-in
  dashboard of floc states `max_percentile = 90` for its panel `network`.
- A stacked chart takes the percentile of the sum of the stack.
- The value `100` gives the axis of a panel that states no field.

## Pages for the facts and the reasons

- [The time series panel](../reference/panels/timeseries.md#top-at-a-percentile)
  lists each rule of the field `max_percentile`.
- [Give a chart the room of its axis](give-a-chart-the-room-of-its-axis.md)
  gives the cells of the labels and of the axes to the plot.
- [Architecture decision record 0157](../../contributor/adr/0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md)
  states why the project added the field `max_percentile`.
- [Architecture decision record 0167](../../contributor/adr/0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md)
  states why the top grows at once and shrinks late.
