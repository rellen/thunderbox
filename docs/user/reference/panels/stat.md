# Stat panel

The kind `stat` draws one large number for each series. Each number stands in a
tile of its own.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`.

```toml
[[panel]]
title = "cpu now"
kind = "stat"
unit = "percent"
decimals = 0
grid = { x = 16, y = 0, w = 8, h = 7 }

[[panel.threshold]]
value = 85.0
color = "critical"

[[panel.target]]
source = "machine"
expr = "cpu"
```

## Data that the panel needs

A data source answers a query with frames. A frame is a table of columns, and
each column holds one value for each row.

- Each column of numbers of each frame is one series. The panel needs no time
  column.
- The panel reduces each series to one number. The field `reduce` names the
  step.
- The panel drops a series that holds no value that the step can use.
- The panel shows `no data` when no series remains.

## What a tile holds

A tile holds these parts, from the top to the bottom:

1. The name of the series. The tile shows the name only when the panel holds
   two series or more. The tile must also hold 2 rows or more.
2. The number. The panel draws the number in large block characters when the
   tile has room for them. It draws plain text in every other tile.
3. A small chart of the series. The tile draws the chart only when 3 rows or
   more remain below the number. The chart takes 3 rows or 4 rows.

The colour of the digits and of the small chart is the colour of the threshold
that the number reaches. A number that reaches no threshold takes the colour of
its series.

The unit beside the digits takes the colour of plain text, unless the panel
states `unit_color`. The large form and the small form follow that rule. The
section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states it.

A panel that states the field `gradient` gives the digits and the small chart
the colour of the gradient at the number. The gradient divides the range of the
small chart: the fields `min` and `max` of the panel, then the range of the
column, then the smallest and the largest value of the series. Such a panel
reads no threshold.

### Large number

- Each large character takes 3 cells across and 3 rows. One empty column stands
  between two large characters.
- The large form covers the digits, the decimal point, the minus sign, and
  the colon. A duration such as `0:03:07` therefore takes the large form in
  full.
- The panel writes the unit and the letter of the scale as plain text. That
  text stands on the bottom row, beside the large characters. The letter `h`
  of a duration such as `1234h` is such a unit.
- The panel writes plain text for a number that starts with another character.
  The symbol `—` is an example.

### Small chart

- The chart shows the whole window of the dashboard across its width. The
  oldest moment of the window stands at the left edge, and the newest moment
  stands at the right edge. Each point stands in the cell of its moment. The
  count of points that the data source gives does not change the time that the
  chart shows.
- A part of the window that holds no point stays empty. The chart of a program
  that started 30 seconds ago therefore fills only the last quarter of a window
  of 2 minutes. The chart then grows to the left.
- A cell that holds several points draws the bar of the largest. A cell with no
  point between two points draws the bar of the cell on its left, so each bar
  stays until the next point.
- The chart moves by whole cells while the window moves. The whole chart takes
  the colour of the number, so a bar changes its colour only when the number
  reaches another band.
- The chart draws a light shade, `░`, in the place of a hole in the data. The
  shade covers the time from the last number before the hole to the first
  number after it.
- The glyph `block` draws a bar with the characters `▄` and `█` alone. Every
  other glyph draws a bar with the eight characters from `▁` to `█`.
- Each number draws a bar. The smallest number draws `▁` in the lowest row of the
  chart, or `▄` with the glyph `block`. So does a number below the range. A
  blank column therefore holds no data.
- The fields `min` and `max` of the panel set the range of the chart. A panel
  that states neither takes the range of the column.
- When the column states no range either, the chart takes the smallest and the
  largest value of the series. It adds zero to that range.
- A chart keeps its shape while the window moves when the points stand on a
  grid of time and the range is fixed. The data sources `sysinfo` and `testdata`
  put their points on such a grid, so the same moment gives the same bar on each
  refresh. A tile needs `min` and `max`, or a range that its column states, for
  this still shape. A tile with no fixed range scales its bars against the
  points that the window holds. The whole chart then changes when the smallest
  or the largest point enters or leaves the window.

## Arrangement of the tiles

- The panel puts as many tiles across as fit at 8 cells each, and as many tiles
  down as fit at 2 rows each. A panel of one tile gives that tile the whole
  space inside the border.
- One empty column stands between two tiles across.
- Every tile follows the plan of the smallest tile. Each tile therefore draws
  the same parts.
- The panel cuts a name that is too long. A full stop marks the cut.
- The panel never cuts a number. It shows `—` in the place of a number that does
  not fit its tile. A number that fills the tile exactly fits.
- The panel can hold too few tiles for every series. The last row then holds a
  note that counts the series that the panel drops. The note needs a panel of 2
  rows or more inside the border.

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `unit` | The panel writes each number in this unit. |
| `decimals` | The panel writes each number with this number of decimal places. |
| `scale` | The panel writes a count of bytes on this scale. The value is `"iec"` or `"si"`. |
| `short` | The panel writes a count of bytes with no letter `B` when the value is `true`. |
| `bits` | The panel writes a count of bytes in bits when the value is `true`. |
| `min` | The panel puts this value at the bottom of the small chart. The value counts bits when the panel states `bits = true`. |
| `max` | The panel puts this value at the top of the small chart. The value counts bits when the panel states `bits = true`. |
| `reduce` | The panel reduces each series to one number with this step. |
| `[[panel.threshold]]` | The panel colours each number and its small chart with the colour of the threshold that the number reaches. The bound counts bits when the panel states `bits = true`. |
| `gradient` | The panel colours each number and its small chart with the colour of the gradient at the number. The program rejects a panel that states a gradient and a threshold. |
| `unit_color` | The unit of each number takes the colour of the number when the value is `true`. A panel that states no value draws the unit in the colour of plain text. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule. |
| `[[panel.target]]` | The panel shows one tile for each series of the answer of each target. |

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `no data` | No series holds a value that the step can use. |
| `—` | The number is not finite. The sum of two very large numbers is an example. |
| `—` | The number does not fit its tile. |
| `1 series does not fit.` or `N series do not fit.` | The panel holds too few tiles for every series, and the sentence fits the width. |
| `+N` | The panel holds too few tiles for every series, and the sentence does not fit the width. |

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- A tile that becomes smaller drops the small chart first.
- A tile that has no room for the large characters then writes the number as
  plain text.
- A tile that has no room for that plain text shows `—`.
- A tile of one row shows the number and no name. The number is the last part
  that a tile keeps.

## Pages that give the reason

- [Colour a value that reaches a bound](../../how-to/colour-a-value-that-reaches-a-bound.md)
  adds thresholds to a panel.
- [Colour a number by its value](../../how-to/colour-a-number-by-its-value.md)
  adds a gradient to a panel.
- [Architecture decision record 0108](../../../contributor/adr/0108-a-gradient-can-colour-a-number-by-its-value.md)
  states why a gradient and a threshold do not stand in one panel.
- [Architecture decision record 0212](../../../contributor/adr/0212-a-small-chart-draws-a-bar-for-each-number.md)
  states why each number draws a bar.
- [Numbers and units](../numbers-and-units.md) lists the units and the steps of
  `reduce`.
- [Architecture decision record 0065](../../../contributor/adr/0065-no-panel-cuts-a-number.md)
  states why no panel cuts a number.
