# Grid panel

The kind `grid` draws one cell for each value of a label. A cell is one row of
small parts: a label, a chart that is one cell tall, and a value. A grid that
shows each core of a processor is an example. It draws one cell for each core,
and each cell shows the name of the core, the load, and the temperature.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`. The file `dashboards/grid.toml` of the repository holds the whole
dashboard.

```toml
[[panel]]
title = "core charts"
kind = "grid"
order = "rows"
by = "core"
grid = { x = 0, y = 7, w = 24, h = 4 }

[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"
[[panel.target]]
name = "heat"
source = "machine"
expr = "temperature.cores"

[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
[[panel.part.threshold]]
value = 60.0
color = "warning"
[[panel.part.threshold]]
value = 85.0
color = "critical"
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
decimals = 0
[[panel.part]]
kind = "chart"
target = "heat"
min = 30.0
max = 100.0
[[panel.part]]
kind = "value"
target = "heat"
unit = "celsius"
```

The guide
[Show one row of small charts for each core](../../how-to/show-one-row-of-small-charts-for-each-core.md)
adds this panel to a dashboard.

## Data that the panel needs

- Each target of the panel needs a `name`. A part reads the series of the target
  that it names. A frame of a target that has no name joins no part.
- Each series that a part reads needs the label that the field `by` names. The
  series of the data sources `sysinfo` and `testdata` that belong to a core
  carry the label `core`.
- The panel makes one cell for each value of that label. The order of the
  cells is the order of the series of the first target that a part names.
- A value of the label that only a later target holds makes no cell.
- A part whose target holds no series for a value draws `—` for a value part.
  It draws an empty space for a chart part.

## The cell and its parts

A cell draws its parts in the order of the list `[[panel.part]]`. One empty
cell stands between two parts. Two empty cells stand between two cells of the
grid.

| kind | what the part draws | the keys that it reads |
|---|---|---|
| `label` | The text of the pattern `text`. Every label of the grid takes the width of the widest label. | `text` |
| `chart` | The series of a target, as a chart that is one cell tall. | `target`, `min`, `max`, `[[panel.part.threshold]]` |
| `value` | The last number of the series of a target, as text. | `target`, `unit`, `decimals`, `scale`, `short`, `bits`, `width`, `[[panel.part.threshold]]` |

The program rejects a key that the kind of the part does not read.

### Label

- The key `text` is a pattern. A name between two pairs of brace brackets reads
  a label of the series. The pattern `C{{core}}` gives `C0` for the core 0. The
  page [Legend patterns](../legend-patterns.md) states the rule.
- The pattern reads the labels of the first series of the cell, in the first
  target that a part names. A pattern that finds no label gives the value of the
  label `by`.

### Chart

- The chart draws the series of the target that the key `target` names.
- The keys `min` and `max` set the bottom and the top of the chart. A chart that
  states neither takes the smallest and the largest number of its series.
- The chart draws the most recent points that fit its width. A hole in the data
  draws no dot. The panel draws the chart with the marker of the program. The
  default marker is `braille`.
- The charts of one cell share the cells that remain after the labels and the
  values. Each chart takes 4 cells or more. A chart can be one cell wider than
  another chart of the same cell.
- A chart takes the colour of the threshold that its last number reaches.
- A chart that reaches no threshold takes the colour of series number `k` of the
  theme. The number `k` is the place of the chart among the charts of the cell.
  The first chart takes series colour 0.
- The gradient of the time series panel does not reach this chart. A chart of
  one row has one row, so each cell would take the same colour.

### Value

- The value is the last number of the series that is not a hole. The text
  follows the unit, as in the page [Numbers and units](../numbers-and-units.md).
  The text of the unit `celsius` is `49°C`.
- A value has a fixed width, and it stands at the right of its cells. A number
  that changes moves no other part. The width is the key `width`, or 4 for the
  unit `percent`, 5 for the unit `celsius`, and 6 for each other unit.
- A value takes the unit of the key `unit`. A value that states no unit takes
  the unit of the column that the data source sends.
- The panel rounds a number to fit its width, as a cell of a table does. A
  number that does not fit shows `—`. The panel never cuts a digit.
- A value takes the colour of the threshold that its number reaches. A value
  that reaches no threshold takes the colour of ordinary text.

## Arrangement of the cells

- Every cell has the same size. The smallest cell holds each part at its
  smallest width.
- The field `order` selects the shape:
  - The value `"rows"` puts as many cells across as fit, and then as many rows
    as the cells need. Cell `i` stands at column `i % columns`.
  - The value `"columns"` uses every row of the panel before it starts the next
    column. Cell `i` stands at row `i % rows`.
- Take 8 cells in a panel of 4 rows. The order `"rows"` gives the cells `C0` to
  `C3` in the first row, and `C4` to `C7` in the second row. The order
  `"columns"` gives two columns, `C0` to `C3` and `C4` to `C7`.
- The field `columns` sets the count of columns. The panel uses fewer columns
  when the count does not fit. A panel that states no count uses as many columns
  as fit.

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `by` | The name of the label that makes the cells. The panel needs it. |
| `order` | `"rows"` or `"columns"`. The default is `"rows"`. |
| `columns` | The count of columns. The count must be 1 or more. |
| `[[panel.part]]` | The parts of a cell. The panel needs one part or more. |
| `[[panel.target]]` | The queries. A target that a part names needs the field `name`. |

A grid reads the fields `unit`, `decimals`, `scale`, `short`, `bits`, `min`,
`max`, and the thresholds in its parts only. The program rejects these fields on
the panel itself. It also rejects `reduce` and `[[panel.threshold]]` there. No
part reads `reduce`, because a value part always shows the last number.

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `no data` | No series of the first target that a part names carries the label `by`. |
| `—` | A part finds no number, or the number does not fit its width. |
| `1 cell does not fit.` or `N cells do not fit.` | The panel holds too few cells for every value, and the sentence fits the width. |
| `+N` | The panel holds too few cells for every value, and the sentence does not fit the width. |

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- When not even one cell fits with its charts, each cell drops its charts. It
  keeps the labels and the values.
- When not even one such cell fits, the panel draws the note alone, in the
  first row.
- When some cells do not fit, the last row of the panel holds the note.

### Limits that are known

- A panel with one row inside the border draws the cells that fit, and it draws
  no note. The note needs a row of its own.
- The note never counts exactly one cell. The note takes one row, so at least
  two cells drop. The singular sentence exists for the same rule that the other
  panels use.
- A chart that is 4 cells wide shows 8 points with the marker `braille`. The
  runtime asks the data source for the points of the width of the whole panel
  (ADR 0023). A chart therefore shows the end of the window, and not the whole
  window.

## Pages that give the reason

- [Show one row of small charts for each core](../../how-to/show-one-row-of-small-charts-for-each-core.md)
  adds the panel to a dashboard.
- [Architecture decision record 0106](../../../contributor/adr/0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md)
  states the rules of the panel.
- [Architecture decision record 0107](../../../contributor/adr/0107-a-cell-of-a-grid-does-not-hold-a-whole-panel.md)
  states why a cell holds no whole panel.
