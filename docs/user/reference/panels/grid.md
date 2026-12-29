# Grid panel

The kind `grid` draws one cell for each value of a label. A cell is one row of
small parts: a label, a chart that is one cell tall, a bar, and a value. A grid that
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

![The panel core charts holds ten cells in two columns. Each cell shows the name of a core, a chart and the load in percent, and a chart and the temperature in degrees Celsius. The digits of each number are green, yellow, or red, and its unit is grey. Each chart changes colour along its length, because each character takes the colour of its own value.](../../../media/grid.gif)

Look at the colours of one cell. The digits of each number take the colour of its gradient at its number now. The unit of each number takes the colour of plain text. Each character of a chart takes the colour of its gradient at the value of that character. The picture shows the test data of this project, so its numbers are not the numbers of your machine.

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
  It draws an empty space for a chart part, and it draws the track for a bar
  part.

## The cell and its parts

A cell draws its parts in the order of the list `[[panel.part]]`. One empty
cell stands between two parts. Two empty cells stand between two cells of the
grid, unless the field `border` draws a line there. The section
[Lines between the cells](#lines-between-the-cells) states that case.

| kind | what the part draws | the keys that it reads |
|---|---|---|
| `label` | The text of the pattern `text`. Every label of the grid takes the width of the widest label. | `text`, `width`, `flex`, `min_width` |
| `chart` | The series of a target, as a chart that is one cell tall. | `target`, `min`, `max`, `[[panel.part.threshold]]`, `gradient`, `width`, `flex`, `min_width` |
| `bar` | The last number of the series of a target, as a bar of one row. | `target`, `min`, `max`, `bar`, `[[panel.part.threshold]]`, `gradient`, `width`, `flex`, `min_width` |
| `value` | The last number of the series of a target, as text. | `target`, `min`, `max`, `unit`, `decimals`, `scale`, `short`, `bits`, `[[panel.part.threshold]]`, `gradient`, `unit_color`, `width`, `flex`, `min_width` |

The program rejects a key that the kind of the part does not read.

### Label

- The key `text` is a pattern. A name between two pairs of brace brackets reads
  a label of the series. The pattern `C{{core}}` gives `C0` for the core 0. The
  pattern `{{core_type}}{{core}}` gives `P0` for a performance core. The
  page [Legend patterns](../legend-patterns.md) states the rule.
- The pattern reads the labels of the first series of the cell, in the first
  target that a part names. A pattern that finds no label gives the value of the
  label `by`.

### Chart

- The chart draws the series of the target that the key `target` names.
- The keys `min` and `max` set the bottom and the top of the chart. A chart that
  states neither takes the smallest and the largest number of its series.
- The chart shows the whole window of the dashboard across its width. The
  oldest moment of the window stands at the left edge, and the newest moment
  stands at the right edge. Each point stands in the column of dots of its
  moment. The count of points that the data source gives does not change the
  time that the chart shows.
- A part of the window that holds no point stays empty. The chart of a program
  that started 30 seconds ago therefore fills only the last quarter of a window
  of 2 minutes. The chart then grows to the left.
- A line joins two points that follow each other. A hole in the data draws no
  dot, and no line crosses it. A hole that leaves no column of dots empty draws
  no gap. The panel draws the chart with the marker of the program. The default
  marker is `braille`.
- The marker `block` draws one bar in each cell, with the characters `▄` and `█`.
  The markers `line` and `heavy line` draw one bar in each cell, with the eight
  characters from `▁` to `█`. A hole in the data draws the light shade `░` with
  these three markers.
- Each cell that holds a number draws a character, with each marker. The
  smallest number draws the smallest bar or the lowest dots. So does a number
  below `min`. A blank cell therefore holds no data. The guide
  [Change the glyph of a chart](../../how-to/change-the-glyph-of-a-chart.md#read-the-bars-of-a-small-chart)
  shows the bars.
- A chart keeps its shape while the window moves when the points stand on a
  grid of time and the range is fixed. The data sources `sysinfo` and `testdata`
  put their points on such a grid. A part needs `min` and `max` for this still
  shape. A part with no fixed range scales the chart against the points that
  the window holds. The whole chart then changes when the smallest or the
  largest point enters or leaves the window.
- The chart moves by whole cells while the window moves. A cell then holds the
  same moments in each frame, so each character keeps its colour. Only the
  oldest character and the newest character change. The newest character can
  hold the end of the window in its left column of dots. It then stays empty
  until a point of its time arrives.
- A chart that states no `width` and no `flex` takes `flex = 1`. The section
  [The width of a part](#the-width-of-a-part) states the rule.
- Each character of a chart takes the colour of the threshold that its own
  value reaches. The value of a character is the largest value of the points
  in that character. A character with no point between two points takes the
  value of the character on its left.
- A character that reaches no threshold takes the colour of series number `k`
  of the theme. The number `k` is the place of the chart among the charts of the cell.
  The first chart takes series colour 0.
- A chart that states `gradient` takes the colour of the gradient at the value
  of each character. The section
  [The gradient of a part](#the-gradient-of-a-part) states the rule.

### Bar

- The bar draws the last number of the series of the target that the key
  `target` names. The number is the last number that is not a hole. The bar
  starts at the left of the part, and its track fills the rest of the part.
  The track is the part of the range that the bar does not reach.
- The key `bar` selects the form of the bar: `"full"`, `"half"`, `"third"`, or
  `"line"`. A bar that states none takes `"full"`. The four forms are the forms
  of a bar gauge panel. The two panels draw the same cells for the same number
  and the same width. The page [Bar gauge panel](bargauge.md) states each form.
- The keys `min` and `max` set the empty end and the full end of the bar. A bar
  that states neither takes the smallest and the largest last number of its
  series across all the cells. The range then includes 0, so a bar starts from
  a fixed point. A number outside the range draws an empty bar or a full bar.
- A bar that states no `width` and no `flex` takes `flex = 1`. The smallest
  width of a bar is 4 cells, as for a chart. The section
  [The width of a part](#the-width-of-a-part) states the rule.
- A bar takes the colour of the gradient at the last number. A bar that states
  a threshold takes the colour of the threshold that the last number reaches.
  A bar that reaches neither takes the colour of series number `k` of the
  theme. The number `k` is the place of the bar among the bars of the cell.
  The first bar takes series colour 0. The track keeps the muted colour.
- A series that holds no number, and a cell that has no series for the target,
  draw the track alone.
- A cell that is too narrow drops its bars with its charts, as the section
  [The panel at a small size](#the-panel-at-a-small-size) states.

The built-in dashboard, which floc shows now, once held a grid `cores` with a label, a bar, and a
value.
[ADR 0179](../../../contributor/adr/0179-the-built-in-dashboard-shows-no-bar-of-each-core.md)
removed that panel. Its cells filled a column from the top before they started
the next column, and the panel took up to three columns. A machine of 10 cores
in a panel of 6 rows showed `C0` to `C4` in the first column and `C5` to `C9` in
the second column. The bar of the panel stated `min_width = 0`, so the bar could
leave room to the other parts. A machine of 16 cores then showed every core in
3 columns on a terminal of 110 by 32 cells. Each cell was 10 cells wide, so a
bar would be 1 cell wide. The bar left, and each cell showed the label and the
number only. A machine of 8 cores kept its bars of 8 cells.

### Value

- The value is the last number of the series that is not a hole. The text
  follows the unit, as in the page [Numbers and units](../numbers-and-units.md).
  The text of the unit `celsius` is `49°C`.
- A value has a fixed width, and its text stands at the right of its cells. A
  number that changes moves no other part. A value that states neither
  `width` nor `flex` takes 4 cells for the unit `percent`. It takes 5 cells for
  the unit `celsius`, 9 cells for the unit `duration`, and 6 cells for each
  other unit.
- A value takes the unit of the key `unit`. A value that states no unit takes
  the unit of the column that the data source sends.
- The panel rounds a number to fit its width, as a cell of a table does. A
  number that does not fit shows `—`. The panel never cuts a digit.
- The digits of a value take the colour of the threshold that its number
  reaches. A value that reaches no threshold takes the colour of ordinary text.
- The digits of a value that states `gradient` take the colour of the gradient
  at its number. The section [The gradient of a part](#the-gradient-of-a-part)
  states the rule.
- The unit of a value takes the colour of plain text, unless the part states
  `unit_color = true`. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule. Only a value
  reads this key.

## The gradient of a part

A chart part, a bar part, or a value part can state the key `gradient`, as a
panel can. The
key has three forms: `true`, `false`, or a table with the keys `colors`,
`levels`, and `blend`. [The dashboard file](../dashboard-file.md#field-gradient) states each key.

- The digits of a value take the colour of the gradient at its last number, the last number
  that is not a hole. The colour changes when the last number reaches another
  band. A bar takes the colour of the gradient at its last number in the same
  way.
- A chart takes the colour of the gradient at the value of each character. A
  hole draws no character, so it shows no colour. The number beside the chart
  keeps the colour of the last number, so it can show another colour than the
  left end of the chart.
- The range of the gradient is the key `min` and the key `max` of the part. A
  part that states neither takes the smallest and the largest last number of
  its series across all the cells. The range then changes with the data, so the
  guide asks for `min` and `max`.
- A part states a gradient or a threshold, and not both. The program rejects a
  part that states both.
- A label cannot state a gradient. The program rejects the key on a label.
- A part that states no gradient draws as before.
- The rule of a short chart of 2 rows or more of the time series panel does not
  reach this chart. A chart of this panel has one row, and each character takes
  the colour of its own value.
  [Architecture decision record 0117](../../../contributor/adr/0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md)
  states that rule.

## The width of a part

The keys `width`, `flex`, and `min_width` give the width of a part. A part
states `width` or `flex`, or neither. The program rejects a part that states
both. The keys `width` and `flex` take a whole number of 1 or more. The key
`min_width` takes a whole number of 0 or more.

| the part states | the width of the part |
|---|---|
| `width = N` | Exactly N cells. |
| `flex = N` | A share of the cells that remain. The cells that remain are the cells that the fixed parts and the gaps leave. A part with `flex = 2` takes twice the share of a part with `flex = 1`. |
| neither key, a label | The width of the widest text of the labels of the grid. |
| neither key, a value | The width of its unit: 4, 5, or 6 cells. |
| neither key, a chart or a bar | `flex = 1`. |
| `min_width = N` with a flex | The share of the flex, but not less than N cells. The key `min_width = 0` lets the part take no cell. |

- The rule is the rule of the columns of a table. A fixed part takes exactly its
  width. The flex parts share the rest. When the share does not divide, the
  parts from the left take the cell that remains.
- A part with a flex takes its smallest width or more, whatever its number.
  The key `min_width` states that width. A part that states no `min_width`
  takes the smallest width 4. A part whose share is under its smallest width
  takes that width, and the other flex parts share the rest again.
- The widths depend on the keys and on the width of the cell alone. The text of
  a number never changes a width. A number that changes its count of digits
  moves no part.
- A cell can be too narrow for every part at its smallest width. Each cell then
  drops its charts and its bars, as the section
  [The panel at a small size](#the-panel-at-a-small-size) states.

Example of the shares. A cell of 39 cells holds a label of 2 cells, a value of 4 cells, and
three gaps. The two charts share the 30 cells that remain. The key `flex = 2` on
the first chart and `flex = 1` on the second chart give 20 cells and 10 cells.

```toml
[[panel.part]]
kind = "chart"
target = "load"
flex = 2
[[panel.part]]
kind = "chart"
target = "heat"
flex = 1
```

### The smallest width of a part

The key `min_width` is the smallest number of cells that a part with a flex
takes. A chart or a bar can state it with no `flex`, because each takes
`flex = 1`. A label or a value must state a `flex` with it. The program rejects a part that
states both `width` and `min_width`, because a fixed part does not shrink.

The key `min_width = 0` lets the part take no cell. A part that takes no cell
draws nothing, and it takes no gap. The gap is the one empty cell between two
parts that draw. The other flex parts take the room of that part.

A cell can be narrower than the room that its parts need. The parts then lose
room in this order:

1. Each flex part loses room, down to its smallest width.
2. A part with `min_width = 0` has no room left, so it leaves the cell. The part
   with the lowest flex leaves first. Of two parts with the same flex, the part
   at the right leaves first. The gap of that part leaves with it.
3. Each cell drops its charts and its bars, when the room is less than the parts that cannot
   take 0 cells need. The section
   [The panel at a small size](#the-panel-at-a-small-size) states this rule.

A bar with `min_width = 0` leaves the cell in one more case. The bar draws only
when its width is 3 cells or more. A bar of 2 cells or 1 cell is too thin to
compare. It leaves the cell with its gap. The other parts take its room by the
rules above. A bar that states a `min_width` of 1 or more keeps the rule
of that key, and a chart with `min_width = 0` keeps its small widths. The decision record
[ADR 0146](../../../contributor/adr/0146-a-bar-of-a-grid-that-is-too-thin-leaves-the-cell.md)
states the rule.

The smallest cell counts a part with `min_width = 0` as 0 cells and no gap. The
grid can therefore take more columns, or show every cell on a narrower panel,
than the same parts with the smallest width 4.

Example. A cell holds a label of 2 cells and a value of 4 cells. It holds two
charts, and the first chart is before the second chart. The first chart states
`flex = 3`. The second chart states `flex = 1` and `min_width = 0`.

```toml
[[panel.part]]
kind = "chart"
target = "load"
flex = 3
[[panel.part]]
kind = "chart"
target = "heat"
flex = 1
min_width = 0
```

| the width of the cell | the first chart | the second chart |
|---|---|---|
| 49 | 30 | 10 |
| 29 | 15 | 5 |
| 17 | 6 | 2 |
| 16 | 6 | 1 |
| 14 | 4 | 1 |
| 13 | 5 | 0 |
| 12 | 4 | 0 |
| 11 | none | none |

The built-in dashboard of floc states these keys for the panel `core charts`. On a
machine that reports one temperature for every core, the chart of the
temperature is a flat line. It then leaves its room to the chart of the load.

## Arrangement of the cells

- Every cell has the same size. The smallest cell holds each part at its
  smallest width. A part with `min_width = 0` adds nothing to it.
- A count of columns is possible when it lies inside the limits of the field
  `columns`. A cell of that count must not be narrower than the smallest cell.
- The panel can use the rows of its area. It uses no more rows than the largest
  count of the field `rows`.
- The panel takes the fewest columns that show every cell. Each cell is then as
  wide as possible. The panel adds a column only when the rows cannot hold every cell.
- When no possible count of columns shows every cell, the panel takes the
  largest possible count, because that count shows the most cells. The last row
  of the panel then holds the note.
- The field `order` decides the place of cell `i`:
  - The value `"rows"` puts cell `i` at column `i % columns`.
  - The value `"columns"` fills a column from the top before it starts the next
    column. It puts cell `i` at row `i % rows`.
- The order `"columns"` balances its columns when every cell fits. The panel
  uses the fewest rows that hold every cell in the chosen count of columns. A
  stated smallest count of `rows` still holds. When some cells do not fit, the
  panel uses every row, as it did before. [ADR 0132](../../../contributor/adr/0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md)
  states this rule.
- Take 10 cells in a panel of 6 rows. The order `"columns"` gives 2 columns of
  5 cells, which are `C0` to `C4` and `C5` to `C9`. Take 16 cells in a panel of
  7 rows. The order `"columns"` gives 3 columns of 6, 6, and 4 cells. The order
  `"rows"` does not change.
- Take 8 cells in a panel of 4 rows. Both orders give 2 columns. The order
  `"rows"` gives `C0 C1`, `C2 C3`, `C4 C5`, and `C6 C7` in four rows. The order
  `"columns"` gives `C0` to `C3` in the first column and `C4` to `C7` in the
  second column.
- Take the same 8 cells in a panel of 2 rows. Both orders give 4 columns. The
  order `"rows"` gives `C0` to `C3` in the first row, and `C4` to `C7` in the
  second row. The order `"columns"` gives `C0 C1`, `C2 C3`, `C4 C5`, and `C6 C7`
  in four columns.

### The limits of the columns and of the rows

The fields `columns` and `rows` take a number, or a table with the keys `min`
and `max`. Each key is optional.

```toml
columns = { min = 1, max = 4 }
rows = { max = 6 }
```

- A number states an exact count. `columns = 2` stands for `min = 2` and
  `max = 2`.
- A limit must be 1 or more. The key `min` must not be above the key `max`.
- A largest count always applies. A grid with `columns = { max = 2 }` never
  draws a third column. It draws the note when the cells do not fit.
- A smallest count of columns has no effect when it does not fit. The grid then
  takes the largest count of columns that fits.
- A smallest count of rows is a floor. The grid takes no count of columns that
  needs fewer rows, when a smaller count of columns is possible. The fewest
  columns already give the most rows, so the floor changes no screen.
- A panel that states no limit takes any count that fits.

## Lines between the cells

The field `border` of a grid panel draws lines between the cells. It can also
draw a frame round the grid, and a box round each cell. A panel that states no
`border` draws none of them. The field is a table of five keys. Each key is
`true` or `false`, and a key that the table omits is `false`:

```toml
border = { columns = true }
```

| key | what the panel draws |
|---|---|
| `columns` | A line between two columns of cells. |
| `rows` | A line between two rows of cells. |
| `join` | A tee at each place where a line reaches the border of the panel. A tee is a line character that joins a line to the border, as `┬` does. |
| `outer` | A frame round the grid, inside the border of the panel. |
| `cells` | A box round each cell. |

The program rejects some pairs of keys. The section
[Border of a grid](../dashboard-file.md#border-of-a-grid) of the page about the
dashboard file lists them.

A sketch is a text picture of one panel. This table names the seven sketches
that follow, and it states the keys that are true in each sketch. Each sketch
shows 10 cells in 3 columns. The cells hold a label only, so the picture stays
small.

| sketch | the keys that are true |
|---|---|
| A | `columns` |
| B | `columns`, `join` |
| C | `rows` |
| D | `columns`, `rows` |
| E | `outer` |
| F | `cells` |
| G | `columns`, `rows`, `outer` |

Sketch A:

```text
╭cores─────────────╮
│C0   │ C1   │ C2  │
│C3   │ C4   │ C5  │
│C6   │ C7   │ C8  │
│C9   │      │     │
╰──────────────────╯
```

Sketch B:

```text
╭cores┬──────┬─────╮
│C0   │ C1   │ C2  │
│C3   │ C4   │ C5  │
│C6   │ C7   │ C8  │
│C9   │      │     │
╰─────┴──────┴─────╯
```

Sketch C:

```text
╭cores───────────╮
│C0    C1    C2  │
│────────────────│
│C3    C4    C5  │
│────────────────│
│C6    C7    C8  │
│────────────────│
│C9              │
╰────────────────╯
```

Sketch D:

```text
╭cores─────────────╮
│C0   │ C1   │ C2  │
│─────┼──────┼─────│
│C3   │ C4   │ C5  │
│─────┼──────┼─────│
│C6   │ C7   │ C8  │
│─────┼──────┼─────│
│C9   │      │     │
╰──────────────────╯
```

Sketch E:

```text
╭cores─────────────╮
│╭────────────────╮│
││C0    C1    C2  ││
││C3    C4    C5  ││
││C6    C7    C8  ││
││C9              ││
│╰────────────────╯│
╰──────────────────╯
```

Sketch F:

```text
╭cores────────────╮
│╭───╮ ╭───╮ ╭───╮│
││C0 │ │C1 │ │C2 ││
│╰───╯ ╰───╯ ╰───╯│
│╭───╮ ╭───╮ ╭───╮│
││C3 │ │C4 │ │C5 ││
│╰───╯ ╰───╯ ╰───╯│
│╭───╮ ╭───╮ ╭───╮│
││C6 │ │C7 │ │C8 ││
│╰───╯ ╰───╯ ╰───╯│
│╭───╮            │
││C9 │            │
│╰───╯            │
╰─────────────────╯
```

Sketch G:

```text
╭cores─────────────────╮
│╭──────┬──────┬──────╮│
││ C0   │ C1   │ C2   ││
│├──────┼──────┼──────┤│
││ C3   │ C4   │ C5   ││
│├──────┼──────┼──────┤│
││ C6   │ C7   │ C8   ││
│├──────┼──────┼──────┤│
││ C9   │      │      ││
│╰──────┴──────┴──────╯│
╰──────────────────────╯
```

![Four panels of six cells in three columns. The panel columns, join holds a line between the columns, and the line joins the top border. The panel columns, rows holds a line between the columns and a line between the rows, with a cross where the two lines meet. The panel cells holds a box round each cell. The panel columns, rows, outer holds a frame round the grid, and the lines join the frame.](../../../media/grid_borders.gif)

The picture shows the sketches B, D, F, and G, in that order, over the test
data of this project. The title of each panel names its keys.

### The line between two columns

- The gap between two cells of one row is 3 cells wide. It holds one space, the
  character `│`, and one space.
- The line stands in each row from the first row of cells to the last row that
  holds a cell. The last row that holds a cell can hold fewer cells than there
  are columns. The line stands in that row too.
- The line stands in no row below the last row that holds a cell, because it
  separates nothing there. With `join` or `outer`, the line stands in each row
  of the grid, so that it reaches the border or the frame.
- With `rows` also, the line stands in each row of a line between two rows, and
  it ends at the last row of cells. [ADR 0131](../../../contributor/adr/0131-a-line-between-two-columns-of-a-grid-stops-after-the-last-row-of-cells.md)
  states this rule.
- The row of the note holds no line.
- A line stands between two columns that hold a cell. No line stands after the
  last column that holds a cell.

### The line between two rows

- One row of the screen stands between two rows of cells. It holds the
  character `─` in each cell of the width of the grid.
- The cell where that line meets a line between two columns holds `┼`.
- No line stands after the last row of cells. No line stands before the row of
  the note.

### The join with the border of the panel

- A line between two columns that reaches the top border gives the cell of the
  border the character `┬`. At the bottom border the character is `┴`.
- A line between two rows that reaches the left border gives the cell of the
  border the character `├`. At the right border the character is `┤`.
- A tee replaces a cell of the border only when that cell holds the plain
  line character. The title of the panel and its padding therefore stay.
- A line that does not reach the border gets no tee. A line between two
  columns does not reach the bottom border when the last row holds the note.

### The frame round the grid

- The frame stands in the outermost cells of the area inside the border of the
  panel. It has round corners.
- With `columns` and `outer`, one space stands inside the left line of the
  frame and inside the right line. Each cell then has the same room on both
  sides, and the grid is 2 cells narrower.
- A line between two columns joins the frame with `┬` and `┴`. A line between
  two rows joins the frame with `├` and `┤`.
- With `columns` and `outer`, a line between two rows crosses the space inside
  the frame. It therefore reaches the frame, and it joins the frame. Sketch G
  shows this rule.
- The frame keeps its line where the row of the note stands. The note stands
  inside the frame.
- When the area inside the frame holds no cell, the panel draws no frame. The
  note then stands alone.

### The box round each cell

- A box is 3 rows high, and it is 2 cells wider than its cell.
- One empty cell stands between two boxes of one row. No row stands between two
  rows of boxes.
- A place that holds no cell draws no box.
- With `outer`, the frame stands round the boxes. No line joins the frame.

### Rules that every form keeps

- Each character of a line, of a frame, and of a box takes the style of the
  border of the panel. A panel that a person selected draws them in the colour
  of a selected border.
- A form needs room. A line between two columns takes 1 more cell for each
  gap. A line between two rows takes 1 more row for each gap. A box takes 3 rows
  for each cell. A frame takes 2 cells and 2 rows. The panel takes the fewest
  columns that show every cell with these gaps. A panel can therefore show fewer
  cells than it showed with no border. The note then counts the cells that do
  not fit.
- The limits `columns` and `rows`, the order, the drop of the charts in a narrow
  cell, and the note keep their rules.
- A panel draws inside its own area only.

The built-in dashboard of floc states `border = { columns = true }` for the panel
`core charts`. That panel is the only grid of the built-in dashboard of floc.

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `by` | The name of the label that makes the cells. The panel needs it. |
| `order` | `"rows"` or `"columns"`. The default is `"rows"`. |
| `columns` | The limits of the count of columns: a number, or a table with `min` and `max`. |
| `rows` | The limits of the count of rows: a number, or a table with `min` and `max`. |
| `border` | The lines between the cells, a frame, and a box round each cell: a table of the keys `columns`, `rows`, `join`, `outer`, and `cells`. The default draws none of them. |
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
- When not even one cell fits with its charts and its bars, each cell drops
  them. It keeps the labels and the values.
- When not even one such cell fits, the panel draws the note alone, in the
  first row.
- When some cells do not fit, the last row of the panel holds the note.

### Limits that are known

- A panel with one row inside the border draws the cells that fit, and it draws
  no note. The note needs a row of its own.
- The note counts exactly one cell only when the field `rows` states a largest
  count. A panel that states no such count drops at least two cells with its
  note, because the note takes one row. The singular sentence follows the rule
  that the other panels use.
- A chart puts each point in the column of dots of its moment, so it shows
  the whole window at each width (ADR 0155). A chart that is 4 cells wide holds
  8 columns of dots with the marker `braille`. One column of dots can then
  hold several points.
- A panel with no window keeps the older rule. A program that embeds the panel
  and states no window gets this rule. A chart then draws the most recent
  points that fit, one in each column of dots. A chart that is 4 cells wide
  therefore shows the last 8 points, and not a fixed span of time.

## Pages that give the reason

- [Show one row of small charts for each core](../../how-to/show-one-row-of-small-charts-for-each-core.md)
  adds the panel to a dashboard, and it adds the lines between the cells.
- [Architecture decision record 0106](../../../contributor/adr/0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md)
  states the rules of the panel.
- [Architecture decision record 0158](../../../contributor/adr/0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md)
  states why a chart moves by whole cells.
- [Architecture decision record 0212](../../../contributor/adr/0212-a-small-chart-draws-a-bar-for-each-number.md)
  states why each number draws a bar.
- [Architecture decision record 0125](../../../contributor/adr/0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md)
  states the rules of the field `border`.
- [Architecture decision record 0107](../../../contributor/adr/0107-a-cell-of-a-grid-does-not-hold-a-whole-panel.md)
  states why a cell holds no whole panel.
