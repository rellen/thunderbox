# Give a chart the room of its axis

This guide gives the room of the axes of a time series panel to its plot. A
chart of the default form keeps four parts:

- a column of cells for the value labels;
- a line for the value axis;
- a line for the time axis;
- a row for the time labels.

A small panel can lose much of its room to those parts.
Two fields remove them, and each field sets one axis:

- The field `axis` sets the value axis. It removes the column of value labels
  and the line of the value axis. The chart then writes the two ends of its
  range over the plot.
- The field `time_labels` sets the time axis. It moves the time labels into the
  line, or it puts the axis inside the plot. It can also remove the line and
  the labels.

The section [Write the time labels in the line](#write-the-time-labels-in-the-line)
shows the first choice of the field `time_labels`. The section
[Put the time axis inside the plot](#put-the-time-axis-inside-the-plot) shows
the second choice. The section [Remove the time axis](#remove-the-time-axis)
shows the third choice.

One spike can also take the room of the plot, because the axis then reaches
the spike. The field `max_percentile` gives that room to the other values
again, and the section
[Let the top of the axis follow a percentile](#let-the-top-of-the-axis-follow-a-percentile)
shows it.

The column of value labels keeps the width that the chart plans before the
data arrives. A chart that cannot know its range plans the widest label of its
unit, and that width can leave empty cells. The field `label_width` states the
width, and the section
[Give the label column a fixed width](#give-the-label-column-a-fixed-width)
shows it.

## Add the field axis

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Remove the field `value_labels` of the panel, if the panel states one. A
   chart with its axis inside the plot has no label column.
3. Add the field `axis` to the panel. Select one of the two values:
   - `"inside"` writes the two ends of the range at the left of the plot.
   - `"inside right"` writes the two ends at the right of the plot.
4. Decide about the time axis. The field `axis` does not set it. A panel that
   states no `time_labels` draws the line and the labels of the time axis
   below the plot, for every value of `axis`. Add the line
   `time_labels = "none"` to remove them.
5. Run the program with your dashboard file.

An older file can state `axis = "inside"` or `axis = "inside right"` and no
`time_labels`. Earlier releases drew no time axis for such a file. The program
now draws the time axis below the plot. Add `time_labels = "none"` to keep the
old screen.

The text `"inside with time"` still loads, as an old name for `"inside"`. The
program writes `"inside"` when it writes a file back.

This dashboard file draws three charts. The first two charts state
`time_labels = "none"`, so they draw no time axis. The third chart states no
`time_labels`, so it draws the time axis below its plot. Its title keeps the
old name of the value:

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
time_labels = "none"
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
time_labels = "none"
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
axis = "inside"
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
- A chart with the axis `"inside"` and its time axis starts the first time
  label at the first column of the plot.
- A chart with its axis inside the plot takes no part in the rule
  `align = "column"`. It gives no width to the stack, and it takes none.

The built-in dashboard of floc states `axis = "inside"` for its panel `network`. That
panel also states `time_labels = "inside"`, so its time axis stands on its zero
line.

## Write the time labels in the line

A chart draws a line for the time axis, and a row of time labels below that
line. This holds for every value of `axis`. The field `time_labels` writes the
labels into the line. The plot then takes the row below the line, so it gains
one row.

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Add the line `time_labels = "in the line"` to the panel.
3. Run the program with your dashboard file.

This dashboard file draws four charts. The first chart keeps the labels below
the line. The second chart and the third chart write them in the line. The
fourth chart puts the time axis inside its plot, as the section
[Put the time axis inside the plot](#put-the-time-axis-inside-the-plot) states:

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
grid = { x = 0, y = 0, w = 6, h = 8 }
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
grid = { x = 6, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside, in the line"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside"
time_labels = "in the line"
grid = { x = 12, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside, inside"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside"
time_labels = "inside"
grid = { x = 18, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
```

![Four charts of one sine. The first chart draws the line of the axis of time and a row of labels below it. The second chart writes the labels into the line, and its plot holds one row more. The third chart writes the labels into the line, and it has the axis inside. The fourth chart writes the line and the labels over the last row of its plot. Its bottom label 0% stands in the row above them.](../../media/time_labels.gif)

What to expect:

- The line of the axis of time stands in the last row inside the border. The
  plot gains the row of the labels.
- The first label stands to the right of the corner, so the label column holds
  the value labels alone. A held window writes a clock time such as
  `14:00:00`, and below the line that label needs 7 cells of the column. In the
  line, the plot keeps those cells.
- The value `"full"` of `axis` keeps the corner of the two axes. One space
  follows the corner, and then the first label. The value `"inside"` starts the
  first label at the first column of the plot.
- A space stands on each side of a label, so a minus sign never touches the
  line.
- A narrow chart shows fewer labels, and it never cuts a label. The middle
  label leaves first, and then the last label.
- The labels hold the same texts as the labels below the line.

The built-in dashboard of floc states `time_labels = "in the line"` for its panels
`cpu`, `user+system`, and `memory`.

## Put the time axis inside the plot

The value `"inside"` of the field `time_labels` gives both rows of the time
axis to the plot. The chart then writes the line of the time axis and its
labels over one row of the plot. That row hides its data, as a value label of
the axis `"inside"` hides the cells below it.

1. Find the panel of the kind `timeseries` or `strip` in your dashboard file.
2. Add the line `time_labels = "inside"` to the panel.
3. Run the program with your dashboard file.

The fourth chart of the picture above states this value. This dashboard file
draws the bytes that the network cards of the machine receive above a zero
line. It draws the bytes that they send below that line. It puts both axes inside the
plot, as the panel `network` of the built-in dashboard of floc does:

```toml
title = "network"
refresh = "1s"

[source.machine]
kind = "sysinfo"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
axis = "inside"
time_labels = "inside"
grid = { x = 0, y = 0, w = 12, h = 7 }
[[panel.target]]
source = "machine"
expr = "network.rx"
legend = "in"
[[panel.target]]
source = "machine"
expr = "network.tx"
legend = "out"
below = true
```

A plot of 5 rows takes the shape of this sketch. The numbers are made up:

```text
╭network────────────────────────────╮
│4Ki/s   ⣀⣤⣶⡇       ⢀⣠⣴⣾        ⣀⣠⣶⣾│
│   ⢀⣠⣴⣾⣿⣿⣿⣿⣧   ⣀⣤⣶⣾⣿⣿⣿⣿⡄  ⢀⣀⣤⣶⣿⣿⣿⣿⣿│
│-2m ─────────── -1m ─────────── now│
│⠿⣿⣿⣿⣿⡿⠉⠛⠛⠛⠿⠿⢿⣿⣿⣿⣿⡏⠙⠛⠛⠻⠿⠿⢿⣿⣿⣿⣿⠏⠛⠛⠛⠿⠿│
│2Ki/s          ⠈⠉⠁         ⠉⠉      │
╰───────────────────────────────────╯
```

What to expect:

- A diverging chart writes the axis over the last row of its upper side, which
  holds its zero line. A plot of 5 rows then shows 2 rows of each side.
- Each other chart writes the axis over the last row of its plot. The fourth
  chart of the picture above shows it.
- The labels follow the rules of the labels in the line. A narrow chart shows
  fewer labels, and it never cuts a label.
- No value label of the axis `"inside"` stands in the row of the time axis. A
  chart that does not diverge writes its bottom label in the row above the
  axis.
- The axis `"full"` writes the tee `├` where the line of the value axis meets
  the time axis. Its label column holds the value labels alone, as with the
  value `"none"`. A held window therefore gives the plot the cells that a
  clock label below the line needs.
- A plot of 1 row draws no time axis. A diverging chart of 1 row or 2 rows
  draws no time axis either, because the axis would hide a whole side.
- A strip panel writes the axis over the plot of its last chart, and it gives
  the axis no row.

The built-in dashboard of floc states `time_labels = "inside"` for its panel `network`.

## Let the top of the axis follow a percentile

The top of the axis of values is the round number above the largest value in
the window. One spike of a network can be a hundred times the usual rate. The
usual rate then lies in the bottom row of the plot, and a reader sees a flat
line. The field `max_percentile` puts the top at 1.2 times a percentile of
the values. A percentile is the value below which that percent of the values
lie. The top then grows at once when the percentile passes it, and it shrinks
only when the percentile falls below half of it. The axis therefore changes
rarely, and by small steps.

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

What to expect:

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

## Remove the time axis

A chart can draw no time axis. The plot then takes the line and the row of
labels.

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Add the line `time_labels = "none"` to the panel.
3. Run the program with your dashboard file.

What to expect:

- The chart draws no line and no label of the time axis. This holds for every
  value of `axis`.
- The value `"full"` of `axis` with `time_labels = "none"` draws a value axis
  and no time axis.
- The label column holds the value labels alone. A held window therefore gives
  the plot the cells that a clock label below the line needs.

The first two charts of the section [Add the field axis](#add-the-field-axis)
state `time_labels = "none"`.

## Give the label column a fixed width

A chart plans the width of its label column before the data arrives, and the
width then never changes while the data changes. A chart that knows both ends
of its axis takes the width of its widest label. A chart that cannot know its
range takes the widest label of its unit, such as the 7 cells of `999.9Gi`.
Such a column can hold empty cells at the left of its labels. The field
`label_width` states the width.

1. Find the panel of the kind `timeseries` or `strip` in your dashboard file.
2. Make sure that the panel states no `axis`, or states `axis = "full"`. A
   chart with its axis inside the plot has no label column.
3. Add the field `label_width` to the panel. The value is a count of cells
   from 1 to 32:

   ```toml
   [[panel]]
   title = "swap"
   kind = "timeseries"
   unit = "bytes"
   short = true
   label_width = 4
   grid = { x = 0, y = 0, w = 12, h = 8 }
   [[panel.target]]
   source = "machine"
   expr = "swap.bytes"
   ```

4. Run the program with your dashboard file.

What to expect:

- Each label of the axis of values stands in a column of exactly that width.
  A strip panel gives the width to each of its charts.
- A label that is wider than the column shows the symbol `—` in place of its
  number. Choose a width that holds the widest label that you expect.
- With the time labels below the line, the column also holds the first time
  label less one cell. A clock time such as `14:00:00` then needs 7 cells.
- The field `align = "column"` can give the chart a wider width, the widest
  width of its stack.

The reference page of the panel lists the order of the rules in its section
[The label column](../reference/panels/timeseries.md#the-label-column).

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
- [Architecture decision record 0168](../../contributor/adr/0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md)
  states why the project added the value `"inside"` of the field
  `time_labels`.
- [The time series panel](../reference/panels/timeseries.md#top-at-a-percentile)
  lists each rule of the field `max_percentile`.
- [Architecture decision record 0161](../../contributor/adr/0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md)
  states why the label column takes a width that the chart plans ahead.
- [Architecture decision record 0157](../../contributor/adr/0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md)
  states why the project added the field `max_percentile`.
- [Architecture decision record 0167](../../contributor/adr/0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md)
  states why the top grows at once and shrinks late.
