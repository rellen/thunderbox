# Draw thin bars with space between them

This guide gives a bar gauge panel bars that are thinner than a row. A full bar
fills the whole height of its row, so two bars in two rows touch. A thin bar
stands in the middle of the height of its row. Empty space then separates two
bars.

## Draw a thin bar

1. Find the bar gauge panel in your dashboard file. The kind of the panel must
   be `bargauge`.
2. Add the field `bar` to the panel. Choose a value from the table below.
3. Run the program with your dashboard file.

| value | the height of a bar | the character of a whole cell | Unicode version |
|---|---|---|---|
| `"full"` | The whole height of the row. This value is the default. | the block `█` | 1.1 |
| `"half"` | Exactly half the height of the row. | the octant U+1CD33 | 16 |
| `"third"` | One third of the height of the row. | the sextant U+1FB0B | 13 |
| `"line"` | A heavy line, which is thinner than a third of the row. | the line `━` | 1.1 |

## Choose a value for your terminal

- A sextant needs a font and a terminal that know Unicode 13. An octant needs
  Unicode 16.
- A terminal that does not know a character draws a box in place of it. Select
  the value `"third"` or the value `"line"` on such a terminal.
- The value `"line"` is the safest value. Every font that holds the Unicode
  block U+2500 to U+257F draws it.

## Compare the four values

This dashboard file reads the test data, so it needs no server. Each of the
four panels states one value:

```toml
title = "bars"
refresh = "1s"

[source.test]
kind = "testdata"
series = 4

[[panel]]
title = "full"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"

[[panel]]
title = "half"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
bar = "half"
grid = { x = 12, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"

[[panel]]
title = "third"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
bar = "third"
grid = { x = 0, y = 8, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"

[[panel]]
title = "line"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
bar = "line"
grid = { x = 12, y = 8, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"
```

![Four bar gauge panels draw the same four series. The panel full fills the whole height of each row, and its bars touch. The panels half, third, and line draw thinner bars in the middle of each row, with space between two rows. The bar of the panel half has half the height of a row. The bar of the panel third has one third. The bar of the panel line is the thinnest.](../../media/half_bars.gif)

Look at the panels `half`, `third`, and `line`. Each bar is a thin line in the
middle of its row, and the rows do not touch. The panel `half` draws the
thickest of the three bars, and the panel `line` draws the thinnest.

## Pages for the facts and the reasons

- [Bar gauge panel](../reference/panels/bargauge.md#height-of-a-bar) states the
  characters of each form and what a bar ends on.
- [The dashboard file](../reference/dashboard-file.md) lists the field `bar`
  and the fault that the program rejects.
- [Architecture decision record 0115](../../contributor/adr/0115-a-bar-gauge-can-draw-thin-bars-in-the-middle-of-its-row.md)
  states why a thin bar is an option and not the default.
