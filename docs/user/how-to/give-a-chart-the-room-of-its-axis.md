# Give a chart the room of its axis

This guide gives the room of the axes of a time series panel to its plot. A
chart of the default form keeps three parts. It keeps a column of cells for the
value labels, a line for each axis, and a row for the time labels. A small panel can lose much of
its room to those parts. The field `axis` removes them. The chart then writes
the two ends of its range over the plot. The field `time_labels` gives the row of
the time labels to the plot, and the section
[Write the time labels in the line](#write-the-time-labels-in-the-line) shows
it.

## Add the field axis

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Remove the field `value_labels` of the panel, if the panel states one. A
   chart with its axis inside the plot has no label column.
3. Add the field `axis` to the panel. Select one of the three values:
   - `"inside"` writes the two ends of the range at the left of the plot, and
     it draws no time label.
   - `"inside right"` writes the two ends at the right of the plot, and it
     draws no time label.
   - `"inside with time"` writes the two ends at the left of the plot, and it
     keeps the line and the labels of the axis of time.
4. Run the program with your dashboard file.

This dashboard file draws three charts, one for each value:

```toml
title = "axes"
refresh = "1s"

[source.test]
kind = "testdata"

[[panel]]
title = "inside"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside"
grid = { x = 0, y = 0, w = 8, h = 6 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside right"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside right"
grid = { x = 8, y = 0, w = 8, h = 6 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside with time"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside with time"
grid = { x = 16, y = 0, w = 8, h = 6 }
[[panel.target]]
source = "test"
expr = "sine"
```

![Three charts with the axis inside the plot. The chart inside writes 100% and 0% at the left of the plot. The chart inside right writes them at the right. The chart inside with time writes them at the left, and it keeps a line and the labels of the axis of time.](../../media/axis_inside.gif)

## What to expect

- The top label is the largest value of the axis, and it stands in the first
  row of the plot. The bottom label is the smallest value, and it stands in the
  last row.
- A label hides the cells of the chart below it. Select the form `"full"` when
  you need those cells.
- A chart that is narrower than its widest label and 5 more cells draws no
  label.
- A diverging chart writes the end of each side, and it writes no label on the
  zero line. A diverging chart with no series above the zero line draws no top
  label.
- The form `"inside with time"` writes its own time labels. The first label
  starts at the first column of the plot.
- A chart with its axis inside the plot takes no part in the rule
  `align = "column"`. It gives no width to the stack, and it takes none.

The built-in dashboard states `axis = "inside"` for its panel `network`.

## Write the time labels in the line

The forms `"full"` and `"inside with time"` draw a line for the axis of time.
They draw a row of time labels below that line. The field
`time_labels` writes the labels into the line. The plot then takes the row
below the line, so it gains one row.

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Check the field `axis` of the panel. The panel must state no `axis`, or the
   value `"full"` or `"inside with time"`. The other two forms draw no axis of
   time, and the program rejects the field on them.
3. Add the line `time_labels = "in the line"` to the panel.
4. Run the program with your dashboard file.

This dashboard file draws three charts. The first chart keeps the labels below
the line. The second chart and the third chart write them in the line:

```toml
title = "time labels"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "full, below"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "full, in the line"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
time_labels = "in the line"
grid = { x = 8, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside, in the line"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside with time"
time_labels = "in the line"
grid = { x = 16, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
```

![Three charts of one sine. The first chart draws the line of the axis of time and a row of labels below it. The second chart writes the labels into the line, and its plot holds one row more. The third chart writes the labels into the line of the form inside with time.](../../media/time_labels.gif)

What to expect:

- The line of the axis of time stands in the last row inside the border. The
  plot keeps its columns, and it gains the row of the labels.
- The form `"full"` keeps the corner of the two axes. One space follows the
  corner, and then the first label. The form `"inside with time"` starts the
  first label at the first column of the plot.
- A space stands on each side of a label, so a minus sign never touches the
  line.
- A narrow chart shows fewer labels, and it never cuts a label. The middle
  label leaves first, and then the last label.
- The labels hold the same texts as the labels below the line.

The built-in dashboard states `time_labels = "in the line"` for its panels
`cpu`, `user+system`, and `memory`.

## Pages for the facts and the reasons

- [The time series panel](../reference/panels/timeseries.md#axes-inside-the-plot)
  lists each rule. Its section
  [Time labels in the line](../reference/panels/timeseries.md#time-labels-in-the-line)
  lists the rules of the field `time_labels`.
- [The dashboard file](../reference/dashboard-file.md) lists the field and its
  errors.
- [Architecture decision record 0126](../../contributor/adr/0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md)
  states why the project added the field `axis`.
- [Architecture decision record 0142](../../contributor/adr/0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md)
  states why the project added the field `time_labels`.
