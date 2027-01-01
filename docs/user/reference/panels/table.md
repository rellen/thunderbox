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
| `min` | The lower end of the range of the gradient, for each column that `ranges` does not name. |
| `max` | The upper end of the range of the gradient, for each column that `ranges` does not name. |
| `ranges` | The range of the gradient for each column of these headers, as in `ranges = { MemB = [0, 4000000000] }`. |
| `[[panel.target]]` | The panel shows the columns of the answer of each target. |

The program rejects the field `reduce` on the panel, because the panel reduces
no column to one number. It rejects the field `sort` on a table panel. The keys
of the sort give the order of a table panel. It rejects the fields `min`,
`max`, and `ranges` on a panel that states no gradient. It rejects a name of
`ranges` that is empty, and a number of a range that is not finite. It also
rejects a range whose first number is not smaller than its second number.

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
- The panel shows the most recent rows that fit. The rows that do not fit
  stand above the view. The wheel, the scroll bar, and the keys `PgUp`,
  `PgDn`, `Home`, and `End` move the view, as the section
  [Rows that do not fit](#rows-that-do-not-fit) states.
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
| `i` or `I` | Put the rows in the reverse order of the column that gives the order. Press the key again for the order of the column. In the order of the data, the key does nothing. |

- The order of the data is one more place in the list of the keys. The key `.`
  on the last sortable column returns to the order of the data. The key `,` on
  the first sortable column does the same.
- A column of numbers puts the row that holds the largest number first. An
  identifier is a column of numbers, so it does the same.
- A time column puts the newest time first.
- A column of text puts its text in the order from A to Z. The order compares the
  Unicode code points of the two texts, one character at a time. A capital
  letter of English therefore comes before each small letter: `Zed` comes
  before `apple`. A letter outside the English alphabet, such as `Ä`, comes
  after both. A column of `true` and `false` puts `false` first.
- The key `i` reverses the direction of the column that gives the order. The
  smallest number, the oldest time, or the text from Z to A then comes first.
  A new column of the sort starts in its own direction again.
- Two rows that hold the same value keep the order of the data. A row that
  holds no value in that column comes last. A row of a shorter frame holds no
  value in the columns of that frame above its first row. In the reverse
  order too, a row with no value comes last.
- A line under the header marks the column that gives the order. The arrow
  `▼` beside the header marks a column that puts its largest value first, and
  the arrow `▲` marks a column of text. In the reverse order, each arrow
  points the other way. The panel in the order of the data draws no line and
  no arrow.
- In the order of a column, the panel shows the first rows of that order that
  fit. The rows at the end of the order stand below the view. The bottom
  border counts them, as the section
  [Rows that do not fit](#rows-that-do-not-fit) states.
- A new order returns the view to its default place. The key `i` does the
  same.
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
- The status row shows the hint `,.i sort` while the selected panel takes the
  keys. The page [The command line](../command-line.md#status-row) states where
  the hint fits.

The settings of the panel apply to every column, in each order.
[Architecture decision record 0188](../../../contributor/adr/0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)
records the keys. [Architecture decision record 0202](../../../contributor/adr/0202-the-key-i-reverses-the-order-of-a-table-panel-or-a-top-panel.md)
records the key `i`.

## Rows that do not fit

A panel that holds more rows than it shows draws a scroll bar in its right
border. The borders count the rows outside the view:

![A terminal of 100 columns holds a table panel at the left and a top panel at the right. The wheel moves the rows of the table panel up, and its top border counts the rows above the view. A click on the button ▼ moves the top panel down by one row. The key PgDn shows its last page. The key End shows the newest rows of the table panel again.](../../../media/scroll.gif)

- The bar takes the column of the right border, from the row under the top
  border to the row above the bottom border. The button `▲` stands at the top,
  and the button `▼` stands at the bottom.
- The track `░` stands between the two buttons. The thumb `█` stands on the
  track. The size of the thumb shows the part of the rows that the view
  shows, and its place shows the place of the view.
- The bar takes the colour of the border, so the bar of the selected panel is
  cyan.
- A panel that shows every row draws no bar, and its right border stays a
  line.
- The top border counts the rows above the view at its right end:
  `1 row is above.` or `N rows are above.`. The form `↑N` stands there when
  the sentence does not fit.
- The bottom border counts the rows below the view at its right end:
  `1 row is below.` or `N rows are below.`. The form `↓N` stands there when
  the sentence does not fit.

The wheel, the scroll bar, and the keys move the view:

| action | what moves |
|---|---|
| A step of the wheel over the panel | The view moves by 3 rows. The panel need not be selected. |
| A click on `▲` or `▼` | The view moves by one row. |
| A click on the track above or below the thumb | The view moves by one page. One page is the number of rows that the panel shows. |
| A drag of the thumb | The view follows the pointer. |
| `PgUp`, `PgDn` | The view moves by one page, on the selected panel. |
| `Home`, `End` | The view shows the first rows or the last rows, on the selected panel. |

The page [The command line](../command-line.md#mouse) states the rules of
the mouse, and the option `--no-mouse` that turns the mouse off.

The panel keeps the place of the view with these rules:

- The default place of a panel in the order of the data is the newest rows,
  at the bottom. The default place in the order of a column is the first rows
  of that order.
- At the default place, the view follows each new answer. The newest rows
  then stay in the view.
- A view that you moved keeps its place after each new answer. In the order
  of the data, the view keeps the time of its first row. A frame that holds
  every row must hold a time column for this rule. New rows then make the count below
  the view larger, and old rows that leave the time range make the count
  above it smaller. When the first row of the view leaves the time range, the view
  shows the oldest rows.
- In the order of a column, the view keeps the position of its first row.
  The view does the same in the order of the data with no such time column.
- A move to the default place makes the view follow again. The key `End`
  makes it in the order of the data, and the key `Home` makes it in the order
  of a column.
- A new order of the sort returns the view to the default place.
- The keys `0` and `r`, and a new size of the terminal, keep the place. A
  smaller list of rows moves the view up to the last page.
- The program keeps the place of each panel in memory alone. A new start of
  the program shows the default place.

[ADR 0194](../../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md) records the rules.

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
- The gradient divides one range for each column. The section
  [Range of each column](#range-of-each-column) states the rule.

## Range of each column

A panel that states a gradient gives each column of numbers a range, and the
gradient divides that range. A column takes its range with the first rule that
applies:

1. The field `ranges` names the header of the column. The column takes the two
   numbers of that entry.
2. The panel states `min` or `max`. The column takes each end that the panel
   states.
3. The data source attached a range to the column. The column takes that
   range.
4. The column takes the smallest and the largest number of the column, and it
   adds zero.

A table can hold numbers of two units, such as a share of the processor and a
count of bytes. One range of 0 to 100 then fits the shares alone, and each
count of bytes takes the colour of the top of the range. The field `ranges`
gives each such column a range of its own. The example below is a part of a
dashboard file, and it does not load alone:

```toml
[[panel]]
title = "processes"
kind = "table"
gradient = true
min = 0
max = 100
ranges = { cputime = [0, 1000000], MemB = [0, 4000000000] }
grid = { x = 0, y = 0, w = 24, h = 8 }

[[panel.target]]
source = "machine"
expr = "processes"
```

- The columns `cpu` and `lazy` take the range 0 to 100 of the panel. The
  column `cputime` takes 0 to 1000000 seconds, and the column `MemB` takes 0
  to 4000000000 bytes.
- Each key of `ranges` is the text that the header of a column shows, as for
  the field `left`. A name that matches no header has no effect.
- Each value holds two numbers: the low end and the high end of the range. The
  first number must be smaller than the second number, and both must be
  finite.
- The numbers count bits when the panel states `bits = true`, as `min` and
  `max` do.
- The panel reads `min`, `max`, and `ranges` for the range of the gradient
  alone. The program rejects each of the three fields on a table panel that
  states no gradient.
- The stated levels of a gradient apply to each column, because each level is
  a value and not a part of the range.

![A table panel above a top panel, both of the processes of testdata. In the table, the columns cpu and lazy take the colours of the range 0 to 100. The columns cputime and MemB take the colours of their own ranges. The top panel colours cpu with the range 0 to 100 and MemB with its own range. The key of the sort moves the order of the top panel from cpu to MemB and back, and the colours stay.](../../../media/column_ranges.gif)

[ADR 0208](../../../contributor/adr/0208-a-table-panel-and-a-top-panel-give-each-column-its-own-range-of-the-gradient.md)
records the rules.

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

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `no data` | Every frame holds no row. |
| `—` | A cell holds a hole, a value that is not finite, or a number that does not fit. |
| `+N` | The panel drops columns at the right. `N` is the number of columns that the panel dropped. |
| `1 row is above.` or `N rows are above.` | The view stands below the first row. The sentence stands at the right of the top border. |
| `↑N` | The view stands below the first row, and the sentence does not fit. `N` is the number of rows above the view. |
| `1 row is below.` or `N rows are below.` | The view stands above the last row. The sentence stands at the right of the bottom border. |
| `↓N` | The view stands above the last row, and the sentence does not fit. `N` is the number of rows below the view. |
| `▲`, `░`, `█`, and `▼` in the right border | The panel holds more rows than it shows. |
| `▼` or `▲` beside a header | A key of the sort put the rows in order by this column. |

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- A shorter panel shows fewer rows. It keeps the most recent rows, or the
  first rows of the order that a key of the sort chose. A view that you moved
  keeps its first row.
- A panel under 3 cells wide or under 4 cells high draws no scroll bar. Its
  borders still count the rows outside the view.
- A narrower panel drops the columns at the right first.

## Pages that give the reason

- [Colour a number by its value](../../how-to/colour-a-number-by-its-value.md)
  adds a gradient to a panel.
- [Architecture decision record 0108](../../../contributor/adr/0108-a-gradient-can-colour-a-number-by-its-value.md)
  states why a gradient and a threshold do not stand in one panel.
- [The top panel](top.md) puts the rows in order by one column, and it shows
  the largest values first.
- [See every row of a table panel or a top panel](../../how-to/see-every-row-of-a-table-panel-or-a-top-panel.md)
  moves the view with the wheel and the keys.
- [Architecture decision record 0194](../../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md)
  states why the wheel moves the panel under the pointer, and how the view
  keeps its place.
- [Numbers and units](../numbers-and-units.md) lists the units.
- [Architecture decision record 0137](../../../contributor/adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md)
  states why a dashboard can show its clock times in local time.
