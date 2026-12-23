# Colour a chart by its height

This guide gives a chart a gradient. A gradient is a list of colours, from the
colour of a low value to the colour of a high value. The chart then draws each
cell in the colour of its height, so a high value shows a warm colour.

![Four charts of one wave. The top left chart shows a green band, a yellow band, and a red band. The top right chart changes from green through yellow to red without a step. The low chart at the left holds two rows of cells, and it shows a yellow row below a red row. The low chart at the right holds one row of cells, and it shows green, yellow, and red characters along the wave.](../../media/gradient.gif)

The left chart states `gradient = true`, and it draws three bands. It holds 7
rows of cells, so 2 rows are green, 2 rows are yellow, and 3 rows are red. The right
chart states a blend, and each row of it has a colour of its own. The low chart
states `gradient = true` too. It holds 2 rows of cells, so it shows yellow
below red, and it shows no green. The low chart at the right holds one row of
cells. Each character of it takes the colour of its own value, so the row runs
from green through yellow to red along the wave.

## Use the default gradient

1. Find the panel of the kind `timeseries` in your dashboard file. The chart
   must draw one series, because a chart of two series or more keeps the
   colour of each series.
2. Add the field `gradient = true` to the panel.
3. Add the fields `min` and `max`. The gradient divides the axis that the
   chart shows, so two fixed ends keep each band at one place.
4. Run the program with your dashboard file.

This dashboard file reads the test data, so it needs no server:

```toml
title = "gradient"
refresh = "1s"

[source.test]
kind = "testdata"

[[panel]]
title = "load"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
gradient = true
grid = { x = 0, y = 0, w = 24, h = 8 }

[[panel.target]]
source = "test"
expr = "sine"
```

The chart draws the lowest third of its rows in green, the middle third in
yellow, and the highest third in red. The rows do not always divide equally. The
rows that remain then go to the hottest colours, which are the last colours of
the list. A chart of 7 rows has 2 green rows, 2 yellow rows, and 3 red rows, so
red starts below two thirds of the axis. State the key `levels` when each colour
must start at an exact value.

## State the colours, the levels, and the blend

1. Replace the field `gradient = true` with a table `[panel.gradient]`. Write
   the table below the plain fields of the panel, because each line below the
   name of a table belongs to that table.
2. Write the colours in the key `colors`, from the colour of a low value to
   the colour of a high value. A colour is one of the 16 colour names of a
   terminal, or a 24-bit colour such as `#ff8800`.
3. Write the values where one colour ends and the next colour starts in the
   key `levels`. Write one level less than the number of colours. Leave the
   key out to give each colour the same count of rows.
4. Write `blend = true` to mix each colour into the next colour.

This dashboard file states all three keys:

```toml
title = "gradient"
refresh = "1s"

[source.test]
kind = "testdata"

[[panel]]
title = "load"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 24, h = 8 }

[panel.gradient]
colors = ["blue", "cyan", "#ff8800", "red"]
levels = [40, 60, 85]
blend = true

[[panel.target]]
source = "test"
expr = "sine"
```

A blend shows each colour alone in the middle of its band. Between two such
places, each row of cells shows a mix of the two colours.

## When the chart shows one colour

- The chart draws two series or more. The gradient colours a chart of one
  series alone.
- The values stay inside one band. A wave between 5 and 20 on an axis from 0
  to 100 stays in the first band, so the chart shows the first colour alone.

## When the chart is one row of cells tall

A chart that holds one row of cells between its axes colours each character by
the value of that character. A rise from a low value to a high value shows
the first colour at the left. It shows the middle colours in the middle, and the
last colour at the right. A character that holds two points takes the colour of the larger
value. A hole draws no character, so it shows no colour.

## When the chart shows fewer colours than the gradient holds

A chart of 2 rows or more, with fewer rows of cells than colours, cannot show
each colour. It keeps the hot colours, which are the colours of the high values. A high value
is the value that you must see.
The top row takes the last colour, and each row below it takes the colour
before. A chart of 2 rows with the default gradient shows yellow below red, and
it shows no green. Give the panel more height to see each colour.

A chart of 2 rows writes two labels at the left. The top label states the
highest value, and the bottom label states the lowest value. The chart writes
no label for the middle of its axis.

## Pages for the facts and the reasons

- [Time series panel](../reference/panels/timeseries.md#gradient) states each
  rule of a gradient.
- [The dashboard file](../reference/dashboard-file.md#field-gradient) lists
  the keys of the table, the colour names, and each fault that the program
  rejects.
- [Colour a number by its value](colour-a-number-by-its-value.md) gives a
  gradient to a panel of the kind `stat`, `gauge`, `bargauge`, `table`, or
  `top`.
- [Architecture decision record 0102](../../contributor/adr/0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md)
  states why the colour follows the height of a cell.
- [Architecture decision record 0109](../../contributor/adr/0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md)
  states why a chart with few rows keeps the hot colours.
- [Architecture decision record 0216](../../contributor/adr/0216-the-rows-of-a-chart-that-remain-go-to-the-hottest-colours.md)
  states why the rows that remain go to the hottest colours.
- [Architecture decision record 0117](../../contributor/adr/0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md)
  states why a chart of one row colours each character by its own value.
