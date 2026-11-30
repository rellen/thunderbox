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

Look at the panels half, third, and line. Each bar is a thin line in the middle of its row, and the rows do not touch. The panel half draws the thickest bar, and the panel line draws the thinnest.

## Know what a thin bar looks like

- Each thin form ends a bar on one half of a cell. A full bar ends on one
  eighth of a cell.
- The form `half` draws that end with the octant U+1FBE6. The form `third`
  draws it with the sextant U+1FB03. The form `line` draws it with the
  character `╸`.
- The panel rounds the length of a thin bar to the nearest half cell. A value
  that rounds to no half cell draws no bar, as it does in a full bar.
- The whole character of the form also draws the part of the range that the
  bar does not reach. It takes the muted style, so a reader sees the bar and
  the range apart.
- The bar keeps its colour. The colour comes from a threshold, from a
  gradient, or from the series.

## Choose a value for your terminal

- A sextant needs a font and a terminal that know Unicode 13. An octant needs
  Unicode 16.
- A terminal that does not know a character draws a box in place of it. Select
  the value `"third"` or the value `"line"` on such a terminal.
- The value `"line"` is the safest value. Every font that holds the Unicode
  block U+2500 to U+257F draws it.

## Keep the full bar

A panel that states no `bar`, and a panel that states `bar = "full"`, draw the
full bar.

## Know the limits

- Only a bar gauge panel reads the field `bar`. The program rejects the field
  on a panel of another kind.
- The gauge panel keeps its form. A gauge is one large meter, and a thin line
  in a tall area reads as a rule and not as a meter.

## Pages for the facts and the reasons

- [Bar gauge panel](../reference/panels/bargauge.md) states what a row holds
  and what a bar ends on.
- [The dashboard file](../reference/dashboard-file.md) lists the field `bar`
  and the fault that the program rejects.
- [Architecture decision record 0115](../../contributor/adr/0115-a-bar-gauge-can-draw-thin-bars-in-the-middle-of-its-row.md)
  states why a thin bar is an option and not the default.
