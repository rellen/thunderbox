# Table panel

The kind `table` draws every value of the answer, in rows and columns. The panel
reduces no column to one number. The keys `,` and `.` put the rows in order by
one column while the program runs.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`.

```toml
[[panel]]
title = "the most recent rows for each core"
kind = "table"
unit = "percent"
decimals = 1
grid = { x = 0, y = 13, w = 12, h = 6 }

[[panel.target]]
source = "machine"
expr = "cpu.cores"
legend = "core {{core}}"
```

## Data that the panel needs

A data source answers a query with frames. A frame is a table of columns, and
each column holds one value for each row.

- The panel accepts a frame of any shape.
- The panel makes one column for each column of each frame, in the order of the
  frames.
- The header of a column is the name of the column, after the pattern of the
  `legend` field. The page [Legend patterns](../legend-patterns.md) states the
  rule of that name.
- Two frames or more can hold columns, and a frame can have a name. The header
  of each column of such a frame then starts with the name of the frame and a
  full stop, as `cpu.usage` does.
- The panel shows `no data` when every frame holds no row.

## Rows

- The header takes the first row inside the border. The data takes every other
  row. The header is bold, and the data is not bold.
- The panel shows the most recent rows that fit, and it drops the oldest rows.
  It writes no note for the rows that it drops.
- The panel keeps the order of the data, so the newest row stands at the
  bottom. A key of the sort changes this order, as the section
  [Keys of the sort](#keys-of-the-sort) states.
- Two frames can hold a different number of rows. The panel puts the last row
  of each frame at the bottom. The symbol `—` fills the cells above the rows of
  the shorter frame.

## Keys of the sort

The keys put the rows in order by one column while the program runs. They act
on the selected panel, which the key `Tab` selects, and on the panel that the
key `z` shows on the whole screen. With any other panel selected, the keys do
nothing.

| key | what the key does |
|---|---|
| `,` or `<` | Put the rows in order by the sortable column at the left of the column that gives the order now. From the order of the data, select the last sortable column. |
| `.` or `>` | Put the rows in order by the sortable column at the right of the column that gives the order now. From the order of the data, select the first sortable column. |

- The order of the data is one more place in the list of the keys. The key `.`
  on the last sortable column returns to the order of the data. The key `,` on
  the first sortable column does the same.
- A column of numbers puts the row that holds the largest number first. An
  identifier is a column of numbers, so it does the same.
- A time column puts the newest time first.
- A column of text puts its text in the order from A to Z. The order compares the
  Unicode code points of the two texts, one character at a time. A capital
  letter of English therefore comes before each small letter: `Zed` comes
  before `apple`. A column of `true` and `false` puts `false` first.
- No key changes the direction of a column.
- Two rows that hold the same value keep the order of the data. A row that
  holds no value in that column comes last. A row of a shorter frame holds no
  value in the columns of that frame above its first row.
- A line under the header marks the column that gives the order. The arrow
  `▼` beside the header marks a column that puts its largest value first, and
  the arrow `▲` marks a column of text. The panel in the order of the data
  draws no line and no arrow.
- In the order of a column, the panel shows the first rows of that order that
  fit. It drops the rows at the end of the order. A note at the right of the
  bottom border counts them, as the note of the [top panel](top.md) does:
  `1 row does not fit.`, `N rows do not fit.`, or `+N` where the sentence does
  not fit.
- Every column is sortable by default. The field `sortable` names the columns
  that the keys select, by the text of their headers, as in
  `sortable = ["core", "usage"]`. The keys follow the order of the columns on
  the screen, and not the order of the list. A name that no header shows has
  no effect. The field `sortable = []` turns the keys off for the panel.
- The header of each sortable column keeps one cell for the arrow. The cell
  stays empty while the column gives no order, so no header moves when the
  order moves. The cell stands after a header at the left of its column, and
  before a header at the right of its column.
- The program keeps the order of each panel in memory. The key `0` and the key
  `r` keep it. The program never writes the order to the dashboard file, so a
  new start of the program shows the order of the data again.
- The status row shows the hint `,. sort` while the selected panel takes the
  keys. The page [The command line](../command-line.md#status-row) states where
  the hint fits.

The settings of the panel apply to every column, in each order.
[Architecture decision record 0188](../../../contributor/adr/0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)
records the keys.

## Cells

| the type of the column | the text of a cell | the place of the text |
|---|---|---|
| time | The time of day as `HH:MM:SS`, on the clock of the dashboard. | left |
| numbers | The number in the unit, with the decimal places, the scale, and the form of the panel. | right |
| numbers that are an identifier | Every digit of the number, with no letter of the scale and no unit. The unit, the decimal places, the scale, the form, and the thresholds of the panel do not apply. | right |
| text | The text. Each control character becomes a space. | left |
| true or false | `true` or `false` | left |

- The clock of the dashboard is Coordinated Universal Time (UTC) by default. A
  dashboard that states `clock = "local"` writes each time in the local time of
  the machine. Each row takes the offset of its own moment. The cell holds the
  time alone, and the title bar names the clock.
  [The dashboard file](../dashboard-file.md#field-clock) states the field.
- A cell shows `—` for a hole in the data, and for a value that is not finite.
- A cell shows `—` when its column holds no value at that row.
- The digits of a number take the colour of the threshold that it reaches. An
  identifier takes no threshold. Every other value
  is grey, and the symbol `—` is dark grey.
- A panel that states the field `gradient` gives the digits of each number the
  colour of the gradient at that number. Such a panel reads no threshold. An identifier, a
  time, a text, and the symbol `—` keep their colour.
- The unit of a number takes the colour of plain text, unless the panel states
  `unit_color`. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule.
- The gradient divides one range for each column. The fields `min` and `max`
  of the panel give that range. A panel that states neither takes the range
  that the data source attached to the column. A column with no range takes
  the smallest and the largest number of the column, and it adds zero.

## Place of the numbers

A column of numbers stands at the right of its column, header and cells. The
field `left` keeps chosen columns at the left. The field holds a list of
headers, and each header is the text that the panel shows. A header of a column
of a frame that has a name includes that name and the full stop, as in
`"cpu.usage"`. A name that matches no header has no effect.

```toml
[[panel]]
title = "the most recent rows for each core"
kind = "table"
left = ["core"]
grid = { x = 0, y = 13, w = 12, h = 6 }
```

A number in a column of the field `left` stands at the left, and the panel
still never cuts that number. The panel drops decimal places from a number that
does not fit, and it shows `—` when no shorter form fits.

## Width of the columns

A column is a fixed column or a flex column. A fixed column has a width in
cells. A flex column has no width. The width of a column never depends on the
text of a cell or of a header. The columns therefore keep their places when the
data refreshes.

A column gets its width from the first of these sources that states one:

1. The field `widths` of the panel, for the header that the panel shows.
2. The hint `width` of the data source for that column.

A column that no source names is a flex column. A flex column has a weight.
The hint `flex` of the data source states it, and a column that states none
has the weight 1. A weight of 0 counts as the weight 1. A fixed column ignores
its weight. The data source `sysinfo` states the widths and the weights of the
process list. The page
[The data source sysinfo](../data-sources/sysinfo.md#list-of-the-processes)
lists them.

The field `widths` is a table from the text of a header to a number of cells. A
header of a column of a frame that has a name includes that name and the full
stop, as in `"cpu.usage"`. A name that matches no header has no effect. A width
must be 1 or more.

```toml
[[panel]]
title = "processes"
kind = "table"
widths = { pid = 6, cpu = 4 }
grid = { x = 0, y = 13, w = 12, h = 6 }
```

The panel gives the width in these steps:

- One empty cell stands between two columns.
- The columns need the widths of the fixed columns, 4 cells for each flex
  column, and one empty cell between each pair of columns. The panel draws every
  column when they fit.
- A fixed column takes exactly its width. The flex columns share the rest of the
  width inside the border in the ratio of their weights. Equal weights give
  equal parts, and the weights 3 and 1 give three parts and one part. The columns and the empty cells fill
  that width.
- A share can leave a few cells over. The flex columns from the left take one
  more cell each, until no cell remains.
- A panel that has no flex column leaves the spare cells empty at the right of
  the last column.
- A panel that has no fixed column gives each column an equal share.
- Otherwise the panel drops the columns at the right, fixed or flex. It draws
  the largest number of columns that leaves room for one empty cell and for the
  note `+N`. The flex columns among them share the rest of the width. The note
  stands at the right of the header row, and `N` is the number of columns that
  the panel dropped.
- A short column can hold empty cells, and a long text takes a share that is
  too small. The panel cuts a text that is too long. A full stop marks the cut.
- The panel cuts a header that is too long in the same way. A header that is
  wider than a fixed column loses its end. The header of a sortable column
  keeps one cell for the arrow of the sort, so its text has one cell less than
  the column.
- The panel never cuts a number. A number that does not fit its column loses
  decimal places, one at each step, until it fits. The number `12.3M` in a column
  of 4 cells shows `12M`. The panel never drops a digit of the whole part, a
  letter of the scale, a sign, or a unit. It shows `—` when the number with no
  decimal place still does not fit. The number `855MiB` in a column of 4 cells
  shows `—`. An identifier never loses a decimal place. A number of 7 digits in
  a fixed column of 6 cells shows `—`.
- A panel that is too narrow for one column and its note draws the first
  column and no note. A fixed column takes exactly its width. A flex column
  takes the whole width.
- A panel that is too narrow for the first column draws the border and the
  title alone. A flex column needs 4 cells.

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `unit` | The panel writes each number in this unit. |
| `decimals` | The panel writes each number with this number of decimal places. |
| `scale` | The panel writes a count of bytes on this scale. The value is `"iec"` or `"si"`. |
| `short` | The panel writes a count of bytes with no letter `B` when the value is `true`. |
| `bits` | The panel writes a count of bytes in bits when the value is `true`. |
| `left` | The panel keeps the columns of these headers at the left. |
| `widths` | The panel gives the columns of these headers a fixed number of cells. |
| `sortable` | The keys of the sort select the columns of these headers alone. An empty list turns the keys off. |
| `[[panel.threshold]]` | The panel colours each number with the colour of the threshold that the number reaches. The bound counts bits when the panel states `bits = true`. |
| `gradient` | The panel colours each number with the colour of the gradient at that number. The program rejects a panel that states a gradient and a threshold. |
| `unit_color` | The unit of each number takes the colour of the number when the value is `true`. A panel that states no value draws the unit in the colour of plain text. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule. |
| `min` | The lower end of the range of the gradient. A panel with no gradient ignores this field. |
| `max` | The upper end of the range of the gradient. A panel with no gradient ignores this field. |
| `[[panel.target]]` | The panel shows the columns of the answer of each target. |

The panel ignores the field `reduce`. The program rejects the field `sort` on a
table panel. The keys of the sort give the order of a table panel.

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `no data` | Every frame holds no row. |
| `—` | A cell holds a hole, a value that is not finite, or a number that does not fit. |
| `+N` | The panel drops columns at the right. `N` is the number of columns that the panel dropped. |
| `1 row does not fit.` or `N rows do not fit.` | A key of the sort put the rows in order by one column, and the panel shows fewer rows than the frames hold. The sentence stands in the bottom border, and the form `+N` stands there when the sentence does not fit. |
| `▼` or `▲` beside a header | A key of the sort put the rows in order by this column. |

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- A shorter panel shows fewer rows. It keeps the most recent rows, or the
  first rows of the order that a key of the sort chose.
- A narrower panel drops the columns at the right first.

## Pages that give the reason

- [Colour a number by its value](../../how-to/colour-a-number-by-its-value.md)
  adds a gradient to a panel.
- [Architecture decision record 0108](../../../contributor/adr/0108-a-gradient-can-colour-a-number-by-its-value.md)
  states why a gradient and a threshold do not stand in one panel.
- [The top panel](top.md) puts the rows in order by one column, and it shows
  the largest values first.
- [Numbers and units](../numbers-and-units.md) lists the units.
- [Architecture decision record 0137](../../../contributor/adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md)
  states why a dashboard can show its clock times in local time.
