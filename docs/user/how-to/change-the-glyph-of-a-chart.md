# Change the glyph of a chart

This guide changes the glyph that a chart draws a point with. A terminal cell
holds one character, and some characters divide the cell into smaller parts. A
glyph of such characters lets a chart draw more points than the terminal has
cells.

## Change the glyph while the program runs

1. Press `m`.
2. Press `m` again until the charts draw the glyph that you want.

The key `m` selects the glyphs in this order, and it then returns to the first
glyph:

| glyph | parts of one cell | what to know |
|---|---|---|
| `braille` | 2 across, 4 down | Most fonts hold these characters. The program starts with this glyph, unless the dashboard file states another. |
| `octant` | 2 across, 4 down | No gap separates one cell from the next. The font must hold the characters of Unicode 16. |
| `half block` | 1 across, 2 down | Every font holds these characters. |
| `block` | 1 across, 1 down | A plain terminal can show this character. |
| `line` | 1 across, 1 down | The chart draws its line with the arc characters `─ │ ╭ ╮ ╯ ╰`, and it draws no fill. |
| `heavy line` | 1 across, 1 down | The chart draws its line with the heavy characters `━ ┃ ┏ ┓ ┛ ┗`, and it draws no fill. |

The key changes the glyph of each time series panel that states no glyph of its
own. It also changes the small chart of each stat panel and of each grid panel.
The panels then ask their data sources again, because the glyph changes the number
of points that a panel can draw. A time series panel that states a glyph in its
field `marker` keeps it. The section "Start with a glyph that the file states"
gives that field. A stacked chart draws with the glyph `braille` in place of the
glyphs `line` and `heavy line`.

## Read the bars of a small chart

A small chart is the chart of a stat panel or of a grid panel. The chart of a grid
panel is one row high, and three glyphs draw bars in it:

| glyph | bars, from the smallest number to the largest number |
|---|---|
| `block` | `▄` and `█` |
| `line` and `heavy line` | `▁`, `▂`, `▃`, `▄`, `▅`, `▆`, `▇`, and `█` |

The other glyphs draw dots or half blocks in that chart. The chart of a stat
panel always draws bars. The glyph `block` gives it the two bars of the table, and
each other glyph gives it the eight bars.

Each number draws a bar, and the smallest number draws the first bar of its row
of the table. A cell with no bar therefore holds no data. A light shade, `░`,
stands in the place of a hole in the data.

![A grid panel at the left draws three small charts, and a stat panel at the right draws one number above a small chart. The charts first draw with the glyph block, so each cell of the grid holds a half block or a full block. The key m then selects the glyph line, and the same charts draw with eight heights of bars. The smallest number of each chart still draws a bar.](../../media/small_bars.gif)

1. Press `m` until the small charts draw the eight bars, if you want to read the
   height of each number.

## Repair a chart that draws boxes

A chart that draws a box in place of each point uses a font that does not hold
the characters of the glyph.

1. Press `m` until the chart draws the glyph `half block` or the glyph `block`.

Every font holds the characters of those two glyphs. Most fonts also hold the
box drawing characters of the glyphs `line` and `heavy line`.
A small chart draws those last two glyphs with eight bars, and a font can lack
some of those bars. The glyph `block` draws a small chart with `▄` and `█` alone,
which every font holds.

## Draw a line and no fill

1. Press `m` until the charts draw the glyph `line` or the glyph `heavy line`.

Each time series panel that does not stack its series then draws one line for
each series, and it draws no fill. The glyph `heavy line` draws the thicker line. These glyphs suit series
that lie far from each other, because a row holds one level. Where two series share a cell,
the later series wins the cell. A stacked chart keeps its bands, and it draws
them with braille. The section
[Line glyphs](../reference/panels/timeseries.md#line-glyphs) states the rules.

## Start with a glyph that the file states

The field `marker` of the dashboard file states the glyph that the charts draw
with when the program starts. The word `marker` names the glyph in the file.

1. Open the dashboard file.
2. Write the field `marker` at the top level, before the first table. Use one
   of the texts `"braille"`, `"octant"`, `"half block"`, `"block"`, `"line"`, and
   `"heavy line"`.

```toml
title = "network"
marker = "heavy line"
```

The program then draws every chart that does not stack with a heavy line when it
starts. The key
`m` goes on from that glyph to the next glyph in the order of the table above.

## Give one chart a glyph of its own

A dashboard can need a line chart beside a filled chart. A time series panel can
state the same field `marker`.

1. Open the dashboard file.
2. Write the field `marker` in the `[[panel]]` table of the chart.

```toml
[[panel]]
title = "network"
kind = "timeseries"
marker = "line"
grid = { x = 12, y = 0, w = 12, h = 8 }
```

That chart always draws with the glyph `line`. The key `m` does not change it,
and the field `marker` of the top level does not change it. Each chart that
states no glyph follows the field of the top level and the key `m`. A time series
panel and a strip panel read the field, and the program rejects it on each other
kind of panel. The program also rejects the texts `"line"` and `"heavy line"` on a
panel whose charts all stack their series.

## Set the glyph in your own program

A program that holds thunderbox selects the glyph itself:

- A program that draws a whole dashboard calls
  `DashboardView::new().with_marker(dashboard.marker_in_effect())`, so that it
  starts with the glyph of the file. It also passes `view.marker()` to
  `DashboardRuntime::set_marker` on each pass of its loop. The runtime and the
  view read the field `marker` of each panel themselves.
- A program that draws one panel calls `.marker(Marker::Block)` on a
  `TimeSeriesPanel` or a `StatPanel`. A `TimeSeriesPanel` that stacks its series
  draws with braille in place of a line glyph. Such a program calls
  `marker.for_chart(true)` before it counts the points that it asks for.

The type `Marker` is `thunderbox_core::Marker`. The crate `thunderbox-widgets`
exports it again as `thunderbox_widgets::Marker`, and the crate
`thunderbox-dashboard` offers it as `thunderbox_dashboard::widgets::Marker`.

## Pages for the facts and the reasons

- [The time series panel](../reference/panels/timeseries.md) states how a chart
  draws a point.
- [Why each panel asks for its own points](../explanation/why-each-panel-asks-for-its-own-points.md)
  states why the glyph changes the number of points.
- [The command line](../reference/command-line.md) states the key `m`.
