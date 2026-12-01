# Bar gauge panel

The kind `bargauge` draws one row for each series. Each row holds the name of
the series, a bar, and the number. A reader compares the rows and sees the
largest series. The panel serves a large number of series. The
[gauge panel](gauge.md) serves a small number.

The panel draws one column of rows. A [grid panel](grid.md) with a part of the
kind `bar` draws bars in several columns.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`.

```toml
[[panel]]
title = "cores"
kind = "bargauge"
unit = "percent"
min = 0.0
max = 100.0
grid = { x = 8, y = 7, w = 8, h = 6 }

[[panel.threshold]]
value = 80.0
color = "critical"

[[panel.target]]
source = "machine"
expr = "cpu.cores"
legend = "core {{core}}"
```

## Data that the panel needs

A data source answers a query with frames. A frame is a table of columns, and
each column holds one value for each row.

- Each column of numbers of each frame is one series. The panel needs no time
  column.
- The panel reduces each series to one number. The field `reduce` names the
  step.
- The panel drops a series that holds no value that the step can use. It also
  drops a series whose number is not finite.
- The panel shows `no data` when no series remains.
- The panel keeps the order of the series that the frames give. A row therefore
  stays in its place when the data source answers again.

## What a row holds

A row holds these parts, from the left to the right:

1. The name of the series, and one space. The name takes a third of the row or
   less. Every name takes the width of the longest name, so every bar starts in
   the same column.
2. The bar. The bar fills one whole cell for each whole cell of its length. It
   then draws one part of a cell, in eighths of a cell. A light shade, `░`,
   fills the rest of the range. The field `bar` can change this form. The
   section [Height of a bar](#height-of-a-bar) states how.
3. One space, and the text of the number. Every number ends in the same column.

- The bar takes the colour of the threshold that the number reaches. A number
  that reaches no threshold takes the colour of its series.
- A panel that states the field `gradient` gives each bar the colour of the
  gradient at its number. The digits of the number take the same colour. The
  gradient divides the range of the bar. Such a panel reads no threshold. A
  panel with a threshold and no gradient writes the number in the colour of the
  text.
- The unit of the number takes the colour of plain text, unless the panel
  states `unit_color`. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule.
- A number below the range gives an empty bar. A number above the range gives a
  full bar.
- The panel shows the name for one series as well.

## Height of a bar

The field `bar` chooses the height of each bar:

| value | what the panel draws |
|---|---|
| `"full"` | A bar of the whole height of its row. The bar ends on one eighth of a cell. The light shade `░` fills the rest of the range. Two bars in two rows touch. This value is the default. |
| `"half"` | A bar of exactly half the height of its row, in the middle of that height. The octant U+1CD33 draws a whole cell. |
| `"third"` | A bar of one third of the height of its row, in the middle of that height. The sextant U+1FB0B draws a whole cell. |
| `"line"` | A heavy line in the middle of its row. The line is thinner than a third of the row. The character `━` draws a whole cell. |

Each value except `"full"` leaves empty space above the bar and below it, so
two bars in two rows do not touch. A thin bar holds these parts, from the left
to the right:

1. The whole character of the form for each whole cell of the bar. It takes the
   colour of the bar.
2. One character for the left half of a cell, when the bar ends on the first
   half of a cell. A bar therefore ends on one half of a cell. That cell holds
   no track. The form `"half"` uses the octant U+1FBE6. The form `"third"`
   uses the sextant U+1FB03. The form `"line"` uses the character `╸`.
3. The whole character of the form in the muted style, from the end of the bar
   to the end of the row.

The panel rounds the length of a thin bar to the nearest half cell. A number
that rounds to no half cell draws no bar, as it does in a full bar. The name,
the number, the colour, the range, and the note for the series that do not fit
follow the same rules in every form.

![Four bar gauge panels draw the same four series. The panel full fills the whole height of each row, and its bars touch. The panels half, third, and line draw thinner bars in the middle of each row, with space between two rows. The bar of the panel half has half the height of a row. The bar of the panel third has one third. The bar of the panel line is the thinnest.](../../../media/half_bars.gif)

Look at the panels half, third, and line. Each bar is a thin line in the middle of its row, and the rows do not touch. The panel half draws the thickest bar, and the panel line draws the thinnest.

A sextant needs Unicode 13, and an octant needs Unicode 16. A font or a
terminal that does not know a character draws a box in place of it. Select
`"third"` or `"line"` there. The page
[Draw thin bars with space between them](../../how-to/draw-thin-bars-with-space-between-them.md)
shows each form.

## Range of a bar

The panel finds each end of the range with the first rule that applies:

1. The field `min` of the panel sets the smallest value, and the field `max`
   sets the largest value.
2. A data source can attach a range to a column. The panel then takes that
   range.
3. The panel takes the smallest and the largest number across every series in
   every other condition. It adds zero to that range.

## Width of the parts

- The bar keeps 3 cells or more.
- To keep those cells, the panel drops the name first. It drops the text of the
  number second.
- The panel never cuts the text of a number. A reader would read a cut number
  as a different number.
- The panel cuts a name that is too long. A full stop marks the cut.
- The panel measures each name in cells, and not in characters. A character of a
  Chinese script or of a Japanese script takes two cells.

## Rows that do not fit

- A panel can hold more series than rows. It then draws one bar on each row
  except the last row. The last row holds a note that counts the series that
  the panel drops.
- A panel of one row inside the border draws one bar, and it draws no note.

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `unit` | The panel writes each number in this unit. |
| `decimals` | The panel writes each number with this number of decimal places. |
| `scale` | The panel writes a count of bytes on this scale. The value is `"iec"` or `"si"`. |
| `short` | The panel writes a count of bytes with no letter `B` when the value is `true`. |
| `bits` | The panel writes a count of bytes in bits when the value is `true`. |
| `min` | The panel puts this value at the left end of each bar. The value counts bits when the panel states `bits = true`. |
| `max` | The panel puts this value at the right end of each bar. The value counts bits when the panel states `bits = true`. |
| `reduce` | The panel reduces each series to one number with this step. |
| `[[panel.threshold]]` | The panel colours each bar with the colour of the threshold that the number reaches. The bound counts bits when the panel states `bits = true`. |
| `bar` | The panel draws each bar with this height. The value is `"full"`, `"half"`, `"third"`, or `"line"`. The default value is `"full"`. |
| `gradient` | The panel colours each bar, and the text of its number, with the colour of the gradient at that number. The program rejects a panel that states a gradient and a threshold. |
| `unit_color` | The unit of each number takes the colour of the number when the value is `true`. A panel that states no value draws the unit in the colour of plain text. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule. |
| `[[panel.target]]` | The panel shows one row for each series of the answer of each target. |

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `no data` | No series holds a finite number. |
| `1 series does not fit.` or `N series do not fit.` | The panel holds more series than rows, and the sentence fits the width. |
| `+N` | The panel holds more series than rows, and the sentence does not fit the width. |

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- A narrow panel drops the names first, and then the numbers. The bars stay.

## Pages that give the reason

- [Colour a value that reaches a bound](../../how-to/colour-a-value-that-reaches-a-bound.md)
  adds thresholds to a panel.
- [Colour a number by its value](../../how-to/colour-a-number-by-its-value.md)
  adds a gradient to a panel.
- [Architecture decision record 0108](../../../contributor/adr/0108-a-gradient-can-colour-a-number-by-its-value.md)
  states why a gradient and a threshold do not stand in one panel.
- [Draw thin bars with space between them](../../how-to/draw-thin-bars-with-space-between-them.md)
  gives each bar a height below the height of its row.
- [Name each series](../../how-to/name-each-series.md) writes the pattern of
  the `legend` field.
