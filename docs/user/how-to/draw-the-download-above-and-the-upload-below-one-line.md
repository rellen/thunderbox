# Draw the download above and the upload below one line

This guide makes a time series panel draw a diverging chart. A diverging chart
holds a zero line in the middle of its plot. Some series fill up from that
line, and the others fill down from it. The download and the upload of a
network are an example: a reader sees both directions in one panel, and no
series hides the other.

![One chart with a zero line in its middle. The series download fills the rows above the line in one colour, and the series upload fills the rows below the line in another colour. The labels of the axis read 100/s at the top, 0/s at the zero line, and 100/s at the bottom.](../../media/diverging_chart.gif)

The series `download` fills up from the zero line, and the series `upload`
fills down from it. Look at the three labels at the left: the label at the
bottom reads `100/s`, with no minus sign.

## Put one target below the zero line

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Give the panel one target for each direction.
3. Add the field `below = true` to the target that must draw below the zero
   line. Each target that states no such field draws above the line.
4. Remove the field `min` of the panel, if the panel states one. Each side of
   the chart starts at the zero line.
5. Run the program with your dashboard file.

This dashboard file reads the network cards of the machine:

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
grid = { x = 0, y = 0, w = 24, h = 10 }

[[panel.target]]
source = "machine"
expr = "network.rx"

[[panel.target]]
source = "machine"
expr = "network.tx"
below = true
```

The chart fills the download up from the zero line, and it fills the upload
down from that line. The chart mirrors the upload, and the numbers stay as the
data source gave them.

## Read the labels

The axis of values holds three labels:

- The top row holds the largest value that the upper side shows.
- The row at the zero line holds the value 0.
- The bottom row holds the largest value that the lower side shows.

Each label states the size of a value, so no label holds a minus sign. An
upload of `1.2Mi/s` reads `1.2Mi/s`.

Each side has a scale of its own. A small upload therefore keeps its shape
beside a large download, and the two labels state the two scales. Read the
labels before you compare the height of the two sides.

One spike can make the end of a side tall. The field `max_percentile` puts
the end of each side at 1.2 times a percentile of the values of that side, and
the end then changes rarely. The guide
[Give a chart the room of its axis](give-a-chart-the-room-of-its-axis.md#let-the-top-of-the-axis-follow-a-percentile)
shows the steps.

A panel that states `legend = "border"` writes the name and the newest value of
each series in its top border. The legend names the side above the zero line
first. The guide [Name each series](name-each-series.md#show-the-names-in-the-top-border)
gives an example.

## Give both sides one scale

1. Add the field `max` to the panel. The value is the largest value that each
   side shows.
2. Run the program with your dashboard file.

This dashboard file reads the test data, so it needs no server and it shows no
data of the machine. Both sides end at 100, and the heights of the two sides
compare:

```toml
title = "diverging"
refresh = "1s"

[source.test]
kind = "testdata"

[[panel]]
title = "download above, upload below"
kind = "timeseries"
unit = "bytes/s"
short = true
max = 100
grid = { x = 0, y = 0, w = 24, h = 10 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "download"

[[panel.target]]
source = "test"
expr = "sine"
legend = "upload"
below = true
```

## Faults that the program reports

The program rejects each of these files, and it names the panel:

- a panel that is not a time series panel, with a target that states
  `below = true`;
- a panel that states the field `min`, with a target that states
  `below = true`;
- a panel that states a gradient, with a target that states `below = true`.

The page
[The dashboard file](../reference/dashboard-file.md#second-step-dashboardvalidate)
gives the text of each error.

## Pages that state the rules

- [Time series panel](../reference/panels/timeseries.md#diverging-chart)
  states each rule of a diverging chart.
- [The dashboard file](../reference/dashboard-file.md#table-paneltarget) lists
  the field `below` of a target.
- [Architecture decision record 0111](../../contributor/adr/0111-a-chart-can-draw-some-series-below-a-zero-line.md)
  states the reason of each rule.
