# Top panel

The kind `top` draws a list of rows in order by one column, with the largest
value first. The program `top` shows the processes of a machine in this form.
The panel knows nothing of a process. A row can describe a process, a disk, or
any other thing. The keys `,` and `.` put the rows in order by another column
while the program runs.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`.

```toml
[[panel]]
title = "processes"
kind = "top"
sort = "cpu"
grid = { x = 12, y = 13, w = 12, h = 6 }

[[panel.threshold]]
value = 85.0
color = "critical"

[[panel.target]]
source = "machine"
expr = "processes"
```

The guide
[Show the busiest processes](../../how-to/show-the-busiest-processes.md) adds
this panel to a dashboard.

## Data that the panel needs

A data source answers a query with frames. A frame is a table of columns, and
each column holds one value for each row.

- Each row of a frame describes one thing. The panel needs no time column.
- The panel needs one column of numbers or more to put the rows in order.
- The panel puts the rows of every frame into one list.
- The header of a column is the name of the column, after the pattern of the
  `legend` field. A column of one frame joins the column of another frame that
  shows the same header.
- The header row is bold, and the data rows are not bold. The header of the
  column that gives the order also carries a line under its text, and an
  arrow beside it.
- A frame that holds no column for a header shows `—` in that column.
- The panel shows `no data` when every frame holds no row.

## Order of the rows

- The field `sort` names the column that gives the order. The name is the text
  of the header of that column. Any column can give the order: a column of
  numbers, a column of text, a time column, and an identifier.
- A panel that states no `sort` field takes its first column of numbers that is
  not an identifier. An identifier names a thing and does not measure it, so
  the panel does not take it by default. The column `pid` of the data source
  `sysinfo` is an identifier.
- A column of numbers puts the row that holds the largest number first. An
  identifier is a column of numbers, so the field `sort = "pid"` puts the
  largest number first too.
- A time column puts the newest time first.
- A column of text puts its text in the order from A to Z. The order compares the
  Unicode code points of the two texts, one character at a time. A capital
  letter of English therefore comes before each small letter: `Zed` comes
  before `apple`. A letter outside the English alphabet, such as `Ä`, comes
  after both. A column of `true` and `false` puts `false` first.
- Two rows that hold the same value keep the order of the data. Such rows
  therefore stay in their places on each refresh.
- A row that holds no value in that column comes last.
- A line under the header marks the column that gives the order. The arrow
  `▼` beside the header marks a column that puts its largest value first, and
  the arrow `▲` marks a column of text.
- The panel shows the first rows that fit. The bottom border counts the rows
  below the view. The wheel, the scroll bar, and the keys `PgUp`, `PgDn`,
  `Home`, and `End` move the view, as the section
  [Rows that do not fit](#rows-that-do-not-fit) states.

The panel shows an error in place of the rows when no column shows the header
that `sort` names. The error reads `No column shows the header "NAME".`

A column can also lift its busy rows to the top. The next section states that
rule.

The header holds the name after the pattern of the `legend` field. The field
`sort` names that header. The page [Legend patterns](../legend-patterns.md)
states the pattern.

## Lift of the lazy order

The lazy order comes from the program btop. A data source can state that one
column lifts the rows of another column, with the hint `lift_by`. The column
`lazy` of the query `processes` of the data source
[sysinfo](../data-sources/sysinfo.md#list-of-the-processes) states this hint,
and it names the column `cpu`:

- The column `lazy` holds the share of the processor over the life of each
  process. It changes slowly, so the rows stay in their places from one refresh
  to the next.
- The column `cpu` holds the share since the sample before. A process that
  starts to use the processor now has a large share there and a small share
  over its life.

When the column that gives the order states `lift_by`, the panel first puts the
rows in order by that column. It then moves each busy row up to the top. A row
is busy when its value in the column that lifts is above a target. The panel
reads the list one time from the top:

1. The target is the high limit for the first six rows. A row at the top that
   is above the high limit stays at the top. The next busy row of the first six
   rows moves up to the place below it.
2. From the seventh row, the target changes. It is the largest value of the
   first six rows when that value is above the high limit. It is the low limit
   otherwise.
3. A busy row moves up to the place below the rows that stay at the top. A row
   that moves later stands above a row that moved before it.
4. The panel moves eleven rows at most.

The high limit is 30 and the low limit is 10, as in btop. A share of 100 is one
whole core. The field `lift` of the panel changes the two limits:

```toml
[[panel]]
title = "processes"
kind = "top"
sort = "lazy"
lift = { high = 50, low = 20 }
grid = { x = 0, y = 13, w = 24, h = 6 }

[[panel.target]]
source = "machine"
expr = "processes"
```

The example above is a part of a dashboard file, and it does not load alone.

- A limit that the field does not state takes the value of btop. A panel that
  states no field `lift` takes both values of btop.
- The panel lifts the rows while the column that gives the order states
  `lift_by`. The field `sort` or a key of the sort can choose that column.
- The panel lifts the rows before the view takes its place in the order. A
  busy process from the end of the list therefore appears at the top of the
  list. The view at the top shows it.
- The table panel lifts no row. A key of the sort that selects the column
  `lazy` in a table panel gives the plain order of that column.
- Each limit is a number of 0 or more. The program rejects a negative limit, a
  limit that is not finite, and a limit that is not a number. It rejects the
  field `lift` on a panel of every kind except `top`.

The scene below holds one moment of the invented processes of the data source
testdata. The first six rows of the lazy order are calm, so the target is the
low limit 10. The process `indexer` holds 43 percent now and 1 percent over its
life, and the process `player` holds 13 percent now. Both stand above the
process `compiler`, which holds 90 percent over its life.

![A top panel in the lazy order. The processes indexer and player stand at the top, above the process compiler.](../../../media/lazy.gif)

[Architecture decision record 0195](../../../contributor/adr/0195-the-list-of-the-processes-shows-the-share-over-the-life-and-sorts-by-the-lazy-order-of-btop.md)
records the rule, and it credits btop.

## Keys of the sort

The keys move the order to another column while the program runs. They act on
the selected panel, which the key `Tab` selects, and on the panel that the key
`z` shows on the whole screen. With any other panel selected, the keys do
nothing.

| key | what the key does |
|---|---|
| `,` or `<` | Put the rows in order by the sortable column at the left of the column that gives the order now. |
| `.` or `>` | Put the rows in order by the sortable column at the right of the column that gives the order now. |
| `i` or `I` | Put the rows in the reverse order of the column that gives the order. Press the key again for the order of the column. |

- Each column takes its own direction, as the section
  [Order of the rows](#order-of-the-rows) states. The key `i` reverses that
  direction: the smallest number, the oldest time, or the text from Z to A
  comes first. A row with no value still comes last.
- The arrow beside the header points the other way in the reverse order.
- A new column of the sort starts in its own direction again.
- A reversed order lifts no row, as in btop. The section
  [Lift of the lazy order](#lift-of-the-lazy-order) states the lift.
- After the last sortable column, the key `.` selects the first sortable
  column. Before the first, the key `,` selects the last.
- Every column is sortable by default. The field `sortable` names the columns
  that the keys select, by their headers, as in `sortable = ["cpu", "MemB"]`.
  The keys follow the order of the columns on the screen, and not the order of
  the list. A name that no header shows has no effect.
- The field `sortable = []` turns the keys off for the panel.
- The header of each sortable column keeps one cell for the arrow. The cell
  stays empty while the column gives no order, so no header moves when the
  order moves. The cell stands after a header at the left of its column, and
  before a header at the right of its column. The header of the column that
  `sort` names keeps the cell too.
- The program keeps the order of each panel in memory. The key `0` and the key
  `r` keep it. The program never writes the order to the dashboard file, so a
  new start of the program shows the order of the file again.
- The settings of the panel stay with the column that `sort` names. A panel
  that states no `sort` field keeps them with its first column of numbers. The section
  [Configuration of the columns](#configuration-of-the-columns) states them.
- The status row shows the hint `,.i sort` while the selected panel takes the
  keys. The page [The command line](../command-line.md#status-row) states where
  the hint fits.
- A new order returns the view to the first rows. The key `i` does the same.

[Architecture decision record 0188](../../../contributor/adr/0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)
records the keys. [Architecture decision record 0202](../../../contributor/adr/0202-the-key-i-reverses-the-order-of-a-table-panel-or-a-top-panel.md)
records the key `i`.

## Rows that do not fit

A panel that holds more rows than it shows draws a scroll bar in its right
border. The borders count the rows outside the view. The scroll bar, the
counts, and the actions of the wheel and the keys are the same as on the
[table panel](table.md#rows-that-do-not-fit):

- The button `▲` stands at the top of the right border, and the button `▼`
  stands at the bottom. The thumb `█` stands on the track `░` between them.
- The top border counts the rows above the view: `1 row is above.`,
  `N rows are above.`, or `↑N`. The bottom border counts the rows below the
  view: `1 row is below.`, `N rows are below.`, or `↓N`.
- A step of the wheel over the panel moves the view by 3 rows. A click on a
  button moves it by one row, and a click on the track moves it by one page.
- `PgUp` and `PgDn` move the view of the selected panel by one page. `Home`
  shows the first rows, and `End` shows the last rows.

The panel keeps the place of the view with these rules:

- The default place is the first rows of the order. At the default place, the
  view follows each new answer, so the largest values stay in the view.
- A view that you moved keeps the position of its first row in the order. A
  process that moves in the order can therefore leave the view, and another
  process can take its row.
- The key `Home`, or a move to the first rows with the wheel or the bar,
  makes the view follow again.
- A new order of the sort returns the view to the first rows.
- The keys `0` and `r`, and a new size of the terminal, keep the place. A
  smaller list moves the view up to the last page.

[ADR 0194](../../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md) records the rules.

## Configuration of the columns

- In this section, the column of the dashboard is the column that the field
  `sort` names. For a panel that states no `sort` field, it is the first
  column of numbers. A key of the sort moves the order to another column. The
  settings of this section stay with the column of the dashboard, and a key
  moves no colour.
- The fields `unit` and `decimals` and the thresholds of the panel apply to the
  column of the dashboard. They apply to no other column, with one
  exception.
- The field `threshold_columns` names more columns that take the thresholds
  of the panel, by their headers. The built-in dashboard of floc states
  `threshold_columns = ["cpu"]`, so its thresholds colour both `cpu` and
  `lazy`, whichever column gives the order. Such a column takes neither the
  unit nor the decimal places of the panel. A name that no header shows has
  no effect.
- The field `gradient` of the panel applies to the column of the dashboard,
  also while a key gives the order to another column. It also applies to each
  column that the field `ranges` names. The gradient wins over each threshold
  that the data source attached to such a column. The panel writes the digits
  of each number of such a column in the colour of the gradient at the
  number. Every other column keeps the colour that its data source gives. The
  section [Range of the gradient](#range-of-the-gradient) states the range of
  each column.
- The unit of a number takes the colour of plain text, unless the panel states
  `unit_color`. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule.
- The fields `scale`, `short`, and `bits` apply to every column. A column that holds
  bytes reads them, and a column of another unit ignores them.
- Every other column keeps the configuration that its data source states. A
  list of processes holds a share of the processor beside a count of bytes, and
  one unit cannot describe both.

## Range of the gradient

The gradient divides a range of values. The gradient colours the column of the
dashboard and each column that the field `ranges` names. Each such column
takes its range with the first rule that applies:

1. The field `ranges` names the header of the column. The column takes the two
   numbers of that entry.
2. The column is the column of the dashboard, and the panel states `min` or
   `max`. The column takes each end that the panel states.
3. The data source attached a range to the column. The column takes that
   range.
4. The column takes the smallest and the largest number of the column, and it
   adds zero.

The fields `min` and `max` describe the column of the dashboard alone, as the
field `unit` does. A share of the processor fits a range of 0 to 100, and a
count of bytes does not. The field `ranges` therefore gives another column the
gradient with a range of its own. The example below is a part of a dashboard
file, and it does not load alone:

```toml
[[panel]]
title = "processes"
kind = "top"
sort = "cpu"
sortable = ["cpu", "MemB"]
gradient = true
min = 0
max = 100
ranges = { MemB = [0, 4000000000] }
grid = { x = 0, y = 8, w = 24, h = 8 }

[[panel.target]]
source = "machine"
expr = "processes"
```

- The gradient colours the column `cpu` and divides the range 0 to 100.
- The gradient also colours the column `MemB` and divides the range 0 to
  4000000000.
- The key `.` puts the rows in order by `MemB`, and the key `,` puts them in
  order by `cpu` again. Neither key changes a colour.
- A stated level of a gradient holds a value in the unit of the column of the
  dashboard. Another column that `ranges` names therefore takes the colours of
  the gradient in equal parts of its range, and it takes no level.
- Each key of `ranges` is the text that the header of a column shows. A name
  that matches no header has no effect. Each value holds two finite numbers,
  and the first number is smaller than the second number. The numbers count
  bits when the panel states `bits = true`.
- The panel reads `min`, `max`, and `ranges` for the range of the gradient
  alone. The program rejects each of the three fields on a top panel that
  states no gradient.

![A table panel above a top panel, both of the processes of testdata. In the table, the columns cpu and lazy take the colours of the range 0 to 100. The columns cputime and MemB take the colours of their own ranges. The top panel colours cpu with the range 0 to 100 and MemB with its own range. The key of the sort moves the order of the top panel from cpu to MemB and back, and the colours stay.](../../../media/column_ranges.gif)

[ADR 0208](../../../contributor/adr/0208-a-table-panel-and-a-top-panel-give-each-column-its-own-range-of-the-gradient.md)
records the rules.

## Cells and the columns

The panel shares the layout of the [table panel](table.md):

- The panel writes each cell in the same form as the table panel. A cell of a
  time column therefore reads the clock of the dashboard, as the table panel
  does.
- A number stands at the right of its column, and so does an identifier. Every
  other value stands at the left.
- The field `left` keeps chosen columns at the left, header and cells, even
  when they hold numbers. The field holds a list of headers, as in
  `left = ["pid"]`. A name that matches no header has no effect. The panel
  still never cuts a number in such a column.
- A number that does not fit its column loses decimal places, one at each step,
  until it fits. The number `12.3M` in a column of 4 cells shows `12M`. The
  panel shows `—` when the number with no decimal place still does not fit. The
  number `855MiB` in a column of 4 cells shows `—`. An identifier never loses a
  decimal place.
- A cell shows `—` for a hole in the data, and for a value that is not finite.
- A column can take a fixed number of cells. The hint `width` of the data source
  states it, and the field `widths` of the panel replaces it. The panel takes
  the first field of a header, as it does for every other hint. The columns that
  state no width share the rest of the width inside the border in the ratio of
  their weights. A column that states no weight has the weight 1. The hint
  `flex` of the data source states a weight.
  The text of a cell never changes the width of a column. The section "Width of
  the columns" of the [table panel](table.md) states the rule.
- The field `widths` is a table from the text of a header to a number of cells.
  The example below gives the column `pid` 8 cells and the column `cpu` 5 cells.
  The example is a part of a dashboard file, and it does not load alone.

  ```toml
  [[panel]]
  title = "processes"
  kind = "top"
  sort = "cpu"
  widths = { pid = 8, cpu = 5 }
  grid = { x = 12, y = 13, w = 12, h = 6 }

  [[panel.target]]
  source = "machine"
  expr = "processes"
  ```

- The example below keeps the column `pid` at the left. The example is a part
  of a dashboard file, and it does not load alone.

  ```toml
  [[panel]]
  title = "processes"
  kind = "top"
  sort = "cpu"
  left = ["pid"]
  grid = { x = 12, y = 13, w = 12, h = 6 }

  [[panel.target]]
  source = "machine"
  expr = "processes"
  ```

- The panel drops the columns at the right that have no room. The note `+N` at
  the right of the header row counts them.
- The panel can drop the column that gives the order in a narrow panel.
  [Architecture decision record 0063](../../../contributor/adr/0063-a-narrow-top-panel-drops-the-sort-column.md)
  records that fault.

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `sort` | The panel puts the rows in order by the column of this header. |
| `lift` | The panel moves the busy rows up to the top with these two limits, while the column that gives the order states `lift_by`. |
| `sortable` | The keys of the sort select the columns of these headers alone. An empty list turns the keys off. |
| `threshold_columns` | The thresholds of the panel also colour the columns of these headers. |
| `left` | The panel keeps the columns of these headers at the left. |
| `widths` | The panel gives the columns of these headers a fixed number of cells. |
| `unit` | The panel writes the column of the dashboard in this unit. |
| `decimals` | The panel writes the column of the dashboard with this number of decimal places. |
| `scale` | The panel writes each column of bytes on this scale. |
| `short` | The panel writes each column of bytes with no letter `B` when the value is `true`. |
| `bits` | The panel writes each column of bytes in bits when the value is `true`. |
| `[[panel.threshold]]` | The panel colours each number of the column of the dashboard with the colour of the threshold that it reaches. The bound counts bits when the panel states `bits = true`. |
| `gradient` | The panel colours each number of the column of the dashboard, and of each column that `ranges` names, with the colour of the gradient at that number. The program rejects a panel that states a gradient and a threshold. |
| `unit_color` | The unit of each number takes the colour of the number when the value is `true`. A panel that states no value draws the unit in the colour of plain text. The section [Colour of the unit](../numbers-and-units.md#colour-of-the-unit) states the rule. |
| `min` | The lower end of the range of the gradient on the column of the dashboard. |
| `max` | The upper end of the range of the gradient on the column of the dashboard. |
| `ranges` | The panel colours each column of these headers with the gradient, and with the range of its entry, as in `ranges = { MemB = [0, 4000000000] }`. |
| `[[panel.target]]` | The panel puts the rows of the answer of each target into the list. |

The program rejects the field `reduce` on the panel, because the panel reduces
no column to one number. It rejects the fields `sort` and `lift`, and a list
`threshold_columns` that holds a name, on a panel of every other kind. It
rejects an empty name of `threshold_columns`. It rejects a limit of `lift` that
is negative or that is not finite. It rejects the fields `left`, `widths`, and
`sortable` on a panel of every kind except `table` and `top`. It also rejects a
name of `sortable` that is empty. It rejects the field `ranges` on a panel
of every kind except `table` and `top`. It rejects the fields `min`, `max`,
and `ranges` on a top panel that states no gradient. It rejects a name of
`ranges` that is empty, and a number of a range that is not finite. It also
rejects a range whose first number is not smaller than its second number.

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `No column shows the header "NAME".` | No column shows the header that `sort` names. |
| `no data` | Every frame holds no row. |
| `—` | A cell holds a hole, a value that is not finite, or a number that does not fit. |
| `1 row is above.` or `N rows are above.` | The view stands below the first row, and the sentence fits the top border. |
| `↑N` in the top border | The sentence about the rows above does not fit. `N` is the number of rows above the view. |
| `1 row is below.` or `N rows are below.` | The view stands above the last row, and the sentence fits the bottom border. |
| `↓N` in the bottom border | The sentence about the rows below does not fit. `N` is the number of rows below the view. |
| `+N` in the header row | The panel drops columns at the right. `N` is the number of columns that the panel dropped. |
| `▲`, `░`, `█`, and `▼` in the right border | The panel holds more rows than it shows. |
| `▼` beside a header | The column puts its largest value first, and it gives the order. |
| `▲` beside a header | The column puts its text in the order from A to Z, and it gives the order. |

The panel writes the text `No column shows the header "NAME".` in red, as it
writes every error.

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- A shorter panel shows fewer rows. It keeps the first rows of the order. A
  view that you moved keeps its first row.
- A panel under 3 cells wide or under 4 cells high draws no scroll bar. Its
  borders still count the rows outside the view.
- A narrower panel drops the columns at the right first.
- A panel that is too narrow for one column and its note draws the first
  column and no note. That column takes the whole width.

## Pages that give the reason

- [Colour a number by its value](../../how-to/colour-a-number-by-its-value.md)
  adds a gradient to a panel.
- [Architecture decision record 0108](../../../contributor/adr/0108-a-gradient-can-colour-a-number-by-its-value.md)
  states why a gradient and a threshold do not stand in one panel.
- [Architecture decision record 0046](../../../contributor/adr/0046-a-top-list-is-a-kind-of-panel-of-its-own.md)
  states why this list is a kind of panel of its own.
- [See every row of a table panel or a top panel](../../how-to/see-every-row-of-a-table-panel-or-a-top-panel.md)
  moves the view with the wheel and the keys.
- [Architecture decision record 0194](../../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md)
  states why the wheel moves the panel under the pointer, and how the view
  keeps its place.
- [The data source sysinfo](../data-sources/sysinfo.md#list-of-the-processes)
  states the columns of the query `processes`.
