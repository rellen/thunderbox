# ADR 0106: A grid panel draws one cell of small parts for each value of a label

| field | value |
|---|---|
| Status | Accepted. [ADR 0132](0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md) replaces the rule for the rows of a grid in column order. |
| Recorded | 2026-11-30 |
| Source | new |
| Code | `crates/thunderbox-widgets/src/grid.rs`, `crates/thunderbox-widgets/src/cells.rs`, `crates/thunderbox-widgets/src/smallchart.rs`, the variant `Counted::Cell` and the function `share_weighted` in `crates/thunderbox-widgets/src/table.rs`, the types `GridOrder`, `Limit`, `Part`, and `PartKind` and the methods `validate_grid_fields` and `validate_parts` in `crates/thunderbox-core/src/dashboard.rs`, and the arm `PanelKind::Grid` in `crates/thunderbox-dashboard/src/view.rs` |
| Tests | the tests of the module `grid` in `grid.rs`, the tests of the planner in `cells.rs`, the tests of the module `grid_tests` in `dashboard.rs`, and the tests in `crates/thunderbox-dashboard/tests/grid.rs` |
| Related | [ADR 0107](0107-a-cell-of-a-grid-does-not-hold-a-whole-panel.md), [ADR 0105](0105-a-target-can-state-a-name-and-the-runtime-writes-it-on-each-frame.md), [ADR 0103](0103-a-temperature-has-the-unit-celsius-and-a-panel-writes-it-as-49c.md), [ADR 0008](0008-draw-each-chart-through-a-wrapper-of-the-project.md), [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0070](0070-each-panel-draws-inside-the-intersection-of-its-area-and-the-buffer.md), [ADR 0086](0086-a-table-rounds-a-number-to-fit-its-column.md) |

ADR 0117 supersedes the rule of this record for the colour of a small chart.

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
- A value names a target, and it holds the settings of `PanelOptions`.

Each part can also state a `width`, which is a fixed count of cells. It can
state a `flex` instead, which is a share of the room that stays. The section
"The widths of the parts" states the rule.

### The join

Each frame carries the name of its target (ADR 0105). The panel takes the names
as a list beside the frames, so a program that holds its own frames can draw
the panel. The list holds one entry for each frame, in the order of the frames.
The view of `thunderbox-dashboard` builds the list from the field
`Frame::target`. A frame with no name joins no part.

The panel makes one cell for each value of the label `by`, in the order of the
first target that a part names. When no part names a target, every frame gives
cells. A part whose target holds no series for a value draws the symbol of a number
that is not there, or an empty chart. A value that only a later target holds
makes no cell.

### The planner, the choice of the columns, and its two orders

The panel asks the planner of `cells.rs` for the place of each cell. Every cell
has the same width. The planner takes limits for the columns and for the rows,
and each limit has an optional `min` and an optional `max`.

A count of columns is possible when it lies inside the limits of the columns.
A cell of that count must not be narrower than the smallest cell. The grid can
use the rows of the area. It uses no more rows than the largest count of rows.

- The grid takes the smallest possible count of columns whose rows hold every
  cell. Each cell is then as wide as possible. The grid adds a column only when
  the rows cannot hold every cell.
- When no possible count holds every cell, the grid takes the largest possible
  count. That count shows the most cells. The grid keeps the last row for the
  note, and it states the count of the cells that do not fit.
- The smallest count of rows is a floor: the grid does not take a count of
  columns that needs fewer rows, when a smaller count of columns is possible.
  The fewest columns give the most rows, so the floor changes no result.
- A smallest count of columns that does not fit has no effect: the grid takes
  the largest count that fits. The largest counts always apply.
- A limit of zero stands for one.

Both orders use this one shape. The order only decides the place of cell `i`.
The row order puts it at column `i % columns`. The column order uses every row
of the panel before it starts the next column, and it puts the cell at row
`i % rows`. Take 8 cells in a panel of 4 rows. Both orders take 2 columns. The
order of rows gives `C0 C1`, `C2 C3`, `C4 C5`, and `C6 C7`. The order of columns
gives `C0` to `C3` and then `C4` to `C7`. Take the same cells in a panel of 2
rows. Both orders take 4 columns. With the fewest columns, the grid already
fills the height first, as the user asked for the column order.

The planner has two choices of the count of columns. The choice `Fewest` is the
rule above, and the grid uses it. The choice `Widest` takes the largest possible
count, as the planner did before this change. The stat panel uses `Widest`, so
no screen of the stat panel changes.

The planner keeps the last row for a note when some cells do not fit. The note
reads `10 cells do not fit.` The short form is `+10`. The short form appears
when the sentence does not fit, by the rule of section 1.5 of CLAUDE.md. The
note uses `dropped_text` of `table.rs` with the new variant `Counted::Cell`, so
no new function holds the rule.

### The widths of the parts

Each part states `width`, which is a fixed count of cells, or `flex`, which is
a share of the room that stays. A part that states both is an error at load
time. The rule is the rule of the columns of a table (ADR 0087): fixed widths
first, and then the shares. The grid calls `share_weighted` of `table.rs`, and
`plan_widths` of the table calls the same function with equal weights, so the
rule exists once. The function gives the flex parts a share in the ratio of their
weights. The parts from the left take a cell that does not divide. A flex part
takes 4 cells or more. A part whose share is under 4 cells takes 4 cells, and
the other flex parts share the rest.

The defaults:

- A label takes the width of the widest label of the grid.
- A value takes a fixed width and stands at the right. A number that changes its
  count of digits therefore moves no other part. The width is the stated `width`.
  A value that states neither `width` nor `flex` takes 4 for the unit `percent`, 5 for the unit `celsius`, and 6 for each
  other unit. The text rounds to fit, as a cell of a table does (ADR 0086). A
  number that does not fit after it rounds becomes the symbol of a number that
  is not there. The panel never cuts a digit.
- A chart takes `flex = 1`, so the charts share the cells that remain in equal
  parts. The first charts take a cell that does not divide, so two charts of one
  cell differ by one cell at most.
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

The gradient of a panel (ADR 0102) colours a cell by the height of its row. A
chart of one row has one row, so every cell would take one colour, and the colour
would say nothing about the value. The whole chart therefore takes one colour by
the number now. The stat tile uses the same rule.

### The gradient of a part

A chart part or a value part can state `gradient`, in the three forms of a
panel: `true`, `false`, or a table with `colors`, `levels`, and `blend`. ADR
0108 gives a number a gradient, and this panel uses the same method.

- The colour of a part with a gradient is the colour of the gradient at the
  number now. The whole chart takes that one colour, as it takes a threshold
  colour. A value writes its text in that colour.
- Both parts call `PanelOptions::color_for` with the `PanelOptions` of the part.
  The panel holds no second rule of a gradient. The chart builds its options
  from its `min`, its `max`, its thresholds, and its gradient.
- The range of the gradient is the `min` and the `max` of the part. A value
  part reads `min` and `max` for that range alone. A part that states no limit
  reads the data. It takes the smallest and the largest number now of all the
  cells, as the table panel does for a column. The panel finds that range once
  for each render and for each part that states a gradient. A part with no
  gradient finds no range.
- A part that states a gradient and a threshold returns an error at load time.
  The error names the title of the panel, as ADR 0108 states for a panel. A
  label cannot state `gradient`.
- The rule of ADR 0109 for a short chart does not reach this chart. That rule
  chooses the colour of a row of a plot with fewer rows than the gradient
  holds. A chart of this panel has one row, and it takes the colour of its
  number, with every colour of the gradient available.
- A grid panel still rejects `gradient` on the panel itself, as it does for
  `unit` and the thresholds. The parts state the field.
- A part with no gradient draws as before.

### The fields of the dashboard file

The file selects the panel with `kind = "grid"`. The panel reads these fields:

| field | rule |
|---|---|
| `by` | The name of the label that makes the cells. The grid needs it, and the name must not be empty. |
| `order` | The value `rows` or the value `columns`. The default is `rows`. |
| `columns` | The limits of the count of columns. A number states an exact count. A table states `min`, `max`, or both. A limit must be 1 or more, and `min` must not be above `max`. A grid with no limit takes any count that fits. |
| `rows` | The limits of the count of rows, in the same forms as `columns`. |
| `[[panel.part]]` | The parts of a cell, in order. The grid needs one part or more. |
| `[[panel.target]]` | The queries. A target that a part names needs the field `name`. |

A part is one table with the field `kind`. The value is `label`, `chart`, or
`value`. One flat table holds all the keys of the three kinds. The check at
load time rejects a key that the kind does not read:

| kind | the keys that it reads |
|---|---|
| `label` | `text`, `width`, and `flex`. The label needs `text`, and the text must not be empty. |
| `chart` | `target`, `min`, `max`, `[[panel.part.threshold]]`, `gradient`, `width`, and `flex`. The chart needs `target`. |
| `value` | `target`, `min`, `max`, `unit`, `decimals`, `scale`, `short`, `bits`, `[[panel.part.threshold]]`, `gradient`, `width`, and `flex`. The value needs `target`. |

The type `GridOrder` lives in `thunderbox-core`. The planner of `cells.rs` and
the dashboard file use that one type, so no code converts between two types.

### The checks at load time

`Dashboard::validate` returns an error in each of these cases. Each message
starts with `panel "NAME"` or with `part N of panel "NAME"`, as the other
messages do:

- A panel that is not a grid states `order`, `by`, `columns`, `rows`, or `part`.
- A grid states `unit`, `decimals`, `scale`, `short`, `bits`, `min`, `max`,
  `reduce`, or `threshold` on the panel.
- A grid states no `by`, or a `by` with an empty name.
- A grid states a limit of 0 for `columns` or `rows`, or a `min` above the `max`.
- A part states both `width` and `flex`, or a `width` or a `flex` of 0.
- A chart or a value states a gradient that `Gradient::check` rejects, or a
  gradient and a threshold.
- A grid holds no part.
- A part states a key that its kind does not read.
- A label states no text, or an empty text.
- A chart or a value states no target, or a target that no target of the panel
  names.
- A chart states a `min` that is not smaller than its `max`.
- A value states a unit that no rule knows.
- A value states `scale`, `short`, or `bits`, and its unit is not a count of
  bytes.
- A value states the unit `percent`, `seconds`, or `celsius`, and its target
  states an input unit.

The rule for a field that the panel itself does not read follows the newest
rule of the file. The older kinds ignore the fields `unit`, `reduce`, and the
like when the kind does not read them. The fields `sort`, `left`, `widths`,
`value_labels`, and `gradient` return an error on the wrong kind. A person who
writes such a field expects a change that never comes. A grid reads
the unit, the limits, and the thresholds in its parts only, so the same fields
on the panel would have no effect. The grid therefore rejects them, and the
message states that the part reads them.

A part cannot name a target that does not exist, and a name needs the field
`name` of a target. The check lists the names that the panel holds. A person
can then find a name that has a wrong letter.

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
- The runtime needs no change for the points (ADR 0023). Each target asks for
  the points of the width of the panel. A chart of a cell is much narrower than
  the points that it receives, so it shows the most recent points.
- A panel with one inner row and too many cells draws the cells that fit and no
  note. The planner keeps no row for the note. This limit is known, and this
  record does not repair it.
- The note counts exactly one cell only when the field `rows` states a largest
  count. A grid with no such count drops at least two cells with its note,
  because the note takes a row. The singular form comes from `dropped_text`, and
  the tests of `table.rs` hold it.
- A grid in column order fills the height first, so the count of columns can be
  below a stated `min`. The row order keeps the stated `min`.
- A grid holds no cell of several rows and no whole panel in a cell (ADR 0107).
- A new key of a part needs three changes. Add the key to the struct `Part`.
  Add the key to the list of the keys that each kind reads. Add an entry to the
  reference page.

## Measurements

One draw of 16 cells at 110 by 8 cells, with the five parts of the example, in
a release build, on an M1 Max. The time covers the allocation of the buffer.
The reader ran 2,000 draws and divided the total by 2,000.

| order | time of one draw |
|---|---|
| columns | 65 microseconds |
| rows | 51 microseconds |

The first measurement ran before the limits of the grid, the flexible parts,
and the gradient existed. A later measurement drew the grid panel of the
default dashboard in a release build, on an M1 Max. It drew the panel through
`DashboardView`, in an area of 110 by 8 cells, with the data source testdata
and the five parts of the default dashboard. Each part of a number or a chart
states a gradient. The time covers the allocation of the buffer. The reader ran
2,000 draws for each count of cores and divided the total by 2,000.

| cores | cells in the grid | time of one draw |
|---|---|---|
| 8 | 8 cells in 2 columns | 52 microseconds |
| 10 | 10 cells in 2 columns | 61 microseconds |
| 16 | 16 cells in 3 columns | 75 microseconds |

The default dashboard draws once for each refresh and once for each key, so
this time is far below the budget of a frame.

## Designs that the project rejected

The rejected designs for the dashboard file are in ADR 0107. These designs
concern the widget:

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
- **As many columns as fit.** The first version of the grid took the most
  columns that fit. The text dump of 8 cores in a panel of 110 cells showed
  cells of 25 cells with charts of 4 and 5 cells, and two empty rows below.
  The grid now takes the fewest columns that show every cell.
- **One field for the smallest width of a chart.** A person then states one
  number for every chart, and no part can differ. The keys `width` and `flex` of
  each part give the same result and more.
- **Four flat fields such as `min_columns`.** Four keys on the panel hide that
  the columns and the rows share one rule. A table with `min` and `max` gives
  the rule one name, and a number stays the short form of an exact count.
- **The gradient of a panel on a chart of one row.** The gradient divides the
  height of the chart into rows. A chart of one row has one row, so each cell
  would show one colour that says nothing about its number. The number now
  decides the colour, as it does for a threshold.
- **A second rule of a gradient in the grid.** The panel would then repeat the
  rule of `color_for`, and the two could differ. Each part builds a
  `PanelOptions` and calls the method.
- **A range from the series of one cell.** The colours of two cells would
  stand on two ranges, so equal numbers would show two colours. The range
  covers all the cells of the part.
- **A colour for each cell of a chart by its own value.** A reader cannot tell
  the colour of a point from the colour of the series. The chart takes one
  colour by the number now.
