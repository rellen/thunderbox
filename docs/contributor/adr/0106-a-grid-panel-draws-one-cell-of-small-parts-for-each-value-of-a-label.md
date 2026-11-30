# ADR 0106: A grid panel draws one cell of small parts for each value of a label

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-30 |
| Source | new |
| Code | `crates/thunderbox-widgets/src/grid.rs`, `crates/thunderbox-widgets/src/cells.rs`, `crates/thunderbox-widgets/src/smallchart.rs`, and the variant `Counted::Cell` in `crates/thunderbox-widgets/src/table.rs` |
| Tests | the tests of the module `grid` in `grid.rs`, and the tests of the planner in `cells.rs` |
| Related | [ADR 0008](0008-draw-each-chart-through-a-wrapper-of-the-project.md), [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0070](0070-each-panel-draws-inside-the-intersection-of-its-area-and-the-buffer.md), [ADR 0086](0086-a-table-rounds-a-number-to-fit-its-column.md) |

## Context

A person asked for a grid in which each cell shows one core of a processor: a
label, a small chart of the load, the load as a number, a small chart of the
temperature, and the temperature as a number. A person who writes the dashboard file does not know the values of the label
`core`. The panel must therefore make one cell for each value that the data
holds.

Five panels exist. None of them draws a row of small parts for each value of a
label. The stat panel draws one tile for each series, and its tile holds one
number and one chart of one series. The table panel draws rows of text and no
chart.

## Decision

The project adds the panel `GridPanel` to `thunderbox-widgets`. The panel draws
one cell for each value of one label. A cell is one row of text. The cell holds
a list of parts, in the order of the list.

### The parts

A part is one of three kinds:

- A label holds a text pattern, for example `C{{core}}`. The pattern follows the
  rule of the legend of a target, so `legend::render` builds the text.
- A chart names a target, and it can state `min`, `max`, and thresholds.
- A value names a target, and it holds the settings of `PanelOptions` and an
  optional `width`.

### The join

Each frame carries the name of its target. The widgets crate does not hold the
frame field for that name yet. The panel therefore takes the names as a list
beside the frames. The list holds one entry for each frame. A frame with no
name joins no part.

The panel makes one cell for each value of the label `by`, in the order of the
first target that a part names. When no part names a target, every frame gives
cells. A part whose target holds no series for a value draws the symbol of a number
that is not there, or an empty chart. A value that only a later target holds
makes no cell.

### The planner and its two orders

The panel asks the planner of `cells.rs` for the place of each cell. Every cell
has the same width. The row order takes as many columns as fit, and then as
many rows as the cells need. The column order uses every row of the panel
before it starts the next column. The user chose that rule. Take 8 cells in a panel of 4 rows. The order of rows
gives `C0` to `C3` and then `C4` to `C7`. The order of columns gives two
columns, `C0` to `C3` and `C4` to `C7`. The panel
can state a count of columns.

The planner keeps the last row for a note when some cells do not fit. The note
reads `10 cells do not fit.` The short form is `+10`. The short form appears
when the sentence does not fit, by the rule of section 1.5 of CLAUDE.md. The
note uses `dropped_text` of `table.rs` with the new variant `Counted::Cell`, so
no new function holds the rule.

### The widths of the parts

- A label takes the width of the widest label of the grid.
- A value takes a fixed width and stands at the right. A number that changes its
  count of digits therefore moves no other part. The width is the stated `width`.
  It is 4 for the unit `percent`, 5 for the unit `celsius`, and 6 for each
  other unit. The text rounds to fit, as a cell of a table does (ADR 0086). A
  number that does not fit after it rounds becomes the symbol of a number that
  is not there. The panel never cuts a digit.
- The charts share the cells that remain in equal parts, with at least 4 cells
  for each chart. The first charts take a cell that does not divide, so two
  charts of one cell differ by one cell at most.
- One empty cell separates two parts, and two empty cells separate two cells.

### The narrow cell

The planner first plans against the smallest cell with its charts. When not even
one cell fits, each cell drops its charts and keeps the labels and the values.
The panel then plans again. When not even one such cell fits, the panel draws
the note alone, in the first row. A panel of one row that has too many cells
draws the cells that fit. It draws no note, because the planner keeps no row
for it.

### The small chart

Each chart goes through the `SmallChart` wrapper (ADR 0008). The chart shows the
most recent points that fit its width, and a braille chart shows 2 points for
each cell. The runtime asks for the points of the width of the panel (ADR 0023).
A chart of 5 cells therefore shows the end of the window, and not the whole
window.
The chart follows the marker of the panel, with braille as the default.

### The colour

A chart takes the colour of the threshold that its last number reaches. The last
number is the last point that is not a hole. When the number reaches no
threshold, chart number `k` of the cell takes series colour `k` of the theme. A
value takes the colour of its threshold, or the colour of ordinary text. A label
takes the colour of ordinary text.

The gradient of ADR 0102 does not reach a chart of one row. That gradient
colours a cell by the height of its row. A chart of one row has one row, so
every cell would take one colour, and the colour would say nothing about the
value. The whole chart takes one colour by the number now. The stat tile uses
the same rule.

## Consequences

- The stat panel and the grid panel share one planner. The stat panel keeps its
  own tile size, which covers the whole area. The grid panel needs equal cells.
- A change of a rule of the planner changes two panels. Each panel holds tests
  of its own.
- A chart of one row has 4 levels with the braille marker, so a series that
  moves in a narrow range looks flat. A person can state `min` and `max`.
- The join reads the frames once for each render. The index of each part is a
  map by the value of the label. The cost therefore grows with the count of
  series. It does not grow with the count of cells times the count of series.
- The unit `celsius` and the frame field that stores the name of a target arrive
  with other changes. The width rule already names `celsius`. The tests of this
  panel use the units `percent` and `degrees`, and a later change adds a test
  for the text `49°C`.
- A later change extends this record with the fields of the dashboard file.

## Measurements

One draw of 16 cells at 110 by 8 cells, with the five parts of the example, in
a release build, on an M1 Max. The time covers the allocation of the buffer.
The reader ran 2,000 draws and divided the total by 2,000.

| order | time of one draw |
|---|---|
| columns | 65 microseconds |
| rows | 51 microseconds |

## Designs that the project rejected

- **`WidgetRef` of ratatui.** The trait is not reachable from `ratatui-core`,
  which the crate uses. A cell would need the whole `ratatui` crate.
- **`Sparkline` for the charts.** The widget has no braille marker. It draws
  bars, which have half as many points as braille in the same width.
- **`Constraint::Fill` for the cells.** The probe of the investigation measured
  cells that differ by one cell of width: charts of 5 and 6 cells in one row.
  The planner plans against the smallest cell instead.
- **The column order with the shape of the row order.** That design takes the
  count of columns that fits and then fills each row. The user chose that the
  column order uses the height first.
- **A colour for each cell of a chart by its own value.** A reader cannot tell
  the colour of a point from the colour of the series. The chart takes one
  colour by the number now.
