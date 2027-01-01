# Gauge panel

The kind `gauge` draws one meter for each series. A meter is a bar against a
range, and it shows how full a thing is. The panel serves a small number of
series. The [bar gauge panel](bargauge.md) serves a large number.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`.

```toml
[[panel]]
title = "memory"
kind = "gauge"
unit = "percent"
min = 0.0
max = 100.0
grid = { x = 0, y = 7, w = 8, h = 6 }

[[panel.threshold]]
value = 90.0
color = "critical"

[[panel.target]]
source = "machine"
expr = "memory"
```

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `unit` | The panel writes the number and the range row in this unit. |
| `decimals` | The panel writes the number and the range row with this number of decimal places. |
| `scale` | The panel writes a count of bytes on this scale. The value is `"iec"` or `"si"`. |
| `short` | The panel writes a count of bytes with no letter `B` when the value is `true`. |
| `bits` | The panel writes a count of bytes in bits when the value is `true`. |
| `min` | The panel puts this value at the left end of each meter. The value counts bits when the panel states `bits = true`. |
| `max` | The panel puts this value at the right end of each meter. The value counts bits when the panel states `bits = true`. |
| `reduce` | The panel reduces each series to one number with this step. |
| `[[panel.threshold]]` | The panel colours the bar with the colour of the threshold that the number reaches. The bound counts bits when the panel states `bits = true`. |
| `gradient` | The panel colours the bar with the colour of the gradient at the number. The program rejects a panel that states a gradient and a threshold. |
| `range_row` | The panel draws no range row when the value is `false`, and the bar takes that row. A panel that states `true`, or no value, draws the range row. The section [Range row](#range-row) states the rule. |
| `unit_color` | The unit of each number on the empty part of the bar takes the colour of the number when the value is `true`. A panel that states no value draws that unit in the colour of plain text. The value changes nothing on the filled part of the bar, where the number takes a dark or a light colour. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule. |
| `[[panel.target]]` | The panel shows one meter for each series of the answer of each target. |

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

## What a meter holds

A meter holds these parts, from the top to the bottom:

1. The name of the series. Every meter shows its name when the panel draws two
   meters or more and the shortest meter holds 2 rows or more.
2. The bar. The bar takes every row that remains.
3. The range row. This row holds the smallest value of the range at the left,
   and the largest value at the right. A panel that states
   `range_row = false` holds no range row, and the bar takes that row.

The panel makes one decision for every meter. All the meters therefore hold the
same parts.

### Bar

- A light shade, `░`, marks the whole range of the meter. The filled part of the
  bar covers that shade.
- The filled part takes the colour of the threshold that the number reaches. A
  number that reaches no threshold takes the colour of its series.
- A panel that states the field `gradient` gives the filled part the colour of
  the gradient at the number. The gradient divides the range of the meter. Such
  a panel reads no threshold.
- The text of the number stands in the middle of the bar. The bar shows no text
  when the whole text does not fit the width.
- A cell of the number on the filled part of the bar takes a dark or a light
  foreground, by the colour of the bar. It keeps the colour of the bar as its
  background. The digits and the unit both take that foreground. The field
  `unit_color` changes nothing there. The theme states the two colours in its
  fields `bar_text_dark` and `bar_text_light`. The defaults are black and white.
- The program chooses the foreground by the relative luminance of the bar, as
  WCAG 2.1 defines it. A bar with a luminance above 0.179 takes dark text. A bar
  with a lower luminance takes light text. A named colour and an indexed colour
  take the RGB value of the default palette of the program `xterm`. The colour
  `DarkGray` takes light text, and the colour `Reset` takes light text.
- A bar of the colours `Green`, `Yellow`, `Cyan`, `Gray`, `White`, `LightRed`,
  `LightGreen`, `LightYellow`, `LightMagenta`, and `LightCyan` takes dark text.
  A bar of any other named colour takes light text.
- A cell of the number that stands on the empty part keeps its colours. A digit
  takes the colour of the bar. The unit takes the colour of plain text, unless
  the panel states `unit_color`. The unit then takes the colour of the bar.
- A number can stand over the end of the filled part. Each cell then follows
  the rule of its own part. The digits can then take the dark or light
  foreground while the unit takes the colour of plain text.
- The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit)
  states the rule of the unit.
- A number below the range gives an empty bar. A number above the range gives a
  full bar.

### Range row

- Every meter holds this row when the shortest meter holds 2 rows or more for
  the bar and the range row together.
- A meter leaves the row empty when the two numbers and one space do not fit
  its width.
- A panel that states `range_row = false` draws no range row in any meter.
  The bar then takes every row below the name. A panel that states
  `range_row = true`, or no field, draws the row by the two rules above.
- The field changes no other part. The name of each meter follows its own
  rule, and the number keeps its place in the middle of the bar.

The picture below shows two gauges of 2 rows inside the border. The left
gauge states no field, so its bar takes one row and the range row takes the
other. The right gauge states `range_row = false`, so its bar takes both rows.

![Two gauges side by side. The left gauge draws a bar of one row and the range row below it. The right gauge draws a bar of two rows and no range row.](../../../media/range_row.gif)

## Range of a meter

The panel finds each end of the range with the first rule that applies:

1. The field `min` of the panel sets the smallest value, and the field `max`
   sets the largest value.
2. A data source can attach a range to a column. The panel then takes that
   range.
3. The panel takes the smallest and the largest number across every series in
   every other condition. It adds zero to that range.

The panel gives a width of 1 to a range that has no width. A panel that states
`min` and `max` keeps one range from one refresh to the next. A reader can then
compare two refreshes.

## Arrangement of the meters

- The panel puts the meters side by side when all of these conditions hold:
  - the panel holds 2 to 4 series;
  - the width inside the border is 12 cells or more for each series;
  - that width is 3 times the height inside the border, or more.
- Meters side by side follow these rules:
  - Each meter takes an equal share of the width and the whole height inside
    the border.
  - One empty cell stands between two meters side by side.
  - The panel draws every series, so it draws no note. A panel of 3 series
    that is 42 cells wide and 3 cells high holds 1 row inside the border. It
    draws 3 meters side by side in that row.
- The panel stacks the meters in every other condition. It then puts each
  meter above the next meter. Stacked meters follow these rules:
  - Each meter takes an equal share of the height.
  - The panel can hold more series than rows. It then draws one meter on each
    row except the last row. The last row holds a note that counts the series
    that the panel drops.
  - A panel of one row inside the border holds one meter and the short form of
    the note. The note stands at the right end of the row. A row that is too
    narrow holds the note alone.
- The panel cuts a name that is too long. A full stop marks the cut.

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `no data` | No series holds a finite number. |
| `1 series does not fit.` or `N series do not fit.` | The panel stacks the meters, and it holds more series than rows. The panel holds 2 rows or more inside the border, and the sentence fits the width. |
| `+N` | The panel stacks the meters, and it holds more series than rows. The panel holds 1 row inside the border, or the sentence does not fit the width. |

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- A meter that becomes shorter drops its range row first, and then its name.
  The bar keeps one row or more.
- A panel that states `range_row = false` has no range row to drop. A meter
  that becomes shorter then drops its name alone.
- A bar that is narrower than its number shows no number.

## Pages that give the reason

- [Colour a value that reaches a bound](../../how-to/colour-a-value-that-reaches-a-bound.md)
  adds thresholds to a panel.
- [Colour a number by its value](../../how-to/colour-a-number-by-its-value.md)
  adds a gradient to a panel.
- [Give the bar of a gauge the row of its range](../../how-to/give-the-bar-of-a-gauge-the-row-of-its-range.md)
  hides the range row of a short gauge.
- [Architecture decision record 0108](../../../contributor/adr/0108-a-gradient-can-colour-a-number-by-its-value.md)
  states why a gradient and a threshold do not stand in one panel.
- [Architecture decision record 0134](../../../contributor/adr/0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md)
  states why the number of a gauge has its own foreground on the filled part of
  the bar.
- [Architecture decision record 0145](../../../contributor/adr/0145-the-text-on-a-gauge-bar-is-dark-or-light-by-the-colour-of-the-bar.md)
  states how the program chooses a dark or a light foreground.
- [Numbers and units](../numbers-and-units.md) lists the units and the steps of
  `reduce`.
