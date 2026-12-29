# Time series panel

The kind `timeseries` draws one line for each series, against time. The panel
fills the area below each line. The two glyphs `line` and `heavy line` are the
exception: they draw the line alone. The section [Line glyphs](#line-glyphs)
states their rules. A stacked chart draws with braille in place of these two
glyphs.

A cell of the chart holds one colour. A chart of two series or more therefore
chooses one series for each cell, and it follows these rules:

- A cell that a line crosses shows that line together with the fill of the same
  series in that cell. No line removes the dots of its own fill.
- Each series shows its fill from its line down to the next line below it. The
  lowest series shows its fill down to the bottom of the axis.
- Where two lines share a cell, the later series shows. The later series is the
  series that the legend lists later.
- The legend, the axes, and the labels stay on top of the chart.
- A value past an end of the axis fills the plot up to that end. The field
  `max` or the field `min` of the panel can set such an end. The chart draws
  no dot outside its plot. The section
  [A value past an end of the axis](#a-value-past-an-end-of-the-axis) states
  the rules.

A chart of one series keeps every dot of its fill. Such a chart can also
colour each cell by its height. The section [Gradient](#gradient) states that
rule.

A chart can also draw some series above a zero line and the others below it.
The section [Diverging chart](#diverging-chart) states that rule.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`.

```toml
[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 0, w = 16, h = 8 }

[[panel.target]]
source = "machine"
expr = "cpu"
```

## Data that the panel needs

A data source answers a query with frames. A frame is a table of columns, and
each column holds one value for each row.

- A frame must hold one time column, and one column of numbers or more.
- Each column of one frame must hold the same number of rows. A frame of two
  lengths gives the panel an error. The page
  [Data sources](../data-sources/README.md#columns-of-one-frame) gives the
  text of that error.
- The panel ignores a frame that holds no time column, or no column of numbers.
  It reports no error for such a frame.
- Each column of numbers is one series.
- The panel draws no point for a hole in the data. It also draws no point for a
  value that is not finite. It draws no zero in the place of either.
- The line stops at each hole, and it starts again after the hole. The columns
  over a hole stay empty. A filled chart fills no column over a hole.
- A column here is a column of dots, the narrowest column that the glyph draws.
  A short hole can leave no column empty. The line then continues across it,
  and the chart shows no gap.
- A single value between two holes draws one point.
- A gap in time between two values is not a hole. The line joins those two
  values. A data source that holds no value for a moment sends a hole for it.

## What the panel draws

- The axis of time covers the whole window. A data source that covers part of
  the window fills part of the panel. A point outside the window does not
  widen the axis. The section [Grid of time](#grid-of-time) states the rule.
- The axis of time holds three labels. A live range and a following range give
  labels that state the distance from the present moment, as `-5m`, `-2m`, and
  `now` do. A held range gives labels that state the time of each place, as
  `14:00:00` does. The page
  [Time ranges](../time-ranges.md#labels-of-the-axis-of-time) states both
  forms.
- The labels of a held range read the clock of the dashboard, which is
  Coordinated Universal Time (UTC) by default. A dashboard that states
  `clock = "local"` writes each label in the local time of the machine, and
  each label takes the offset of its own moment.
  [The dashboard file](../dashboard-file.md#field-clock) states the field.
- The axis of values holds three labels: the value at the bottom, the value in
  the middle, and the value at the top. A diverging chart holds the end of
  each side and the value 0 in their place.
- A short plot writes fewer labels. A plot of 2 rows writes the value at the
  bottom and the value at the top, and it writes no middle label. A plot of 1
  row writes the value at the top alone. A plot of 3 rows or more writes all
  three labels. The label column keeps its width at each height.
  [ADR 0143](../../../contributor/adr/0143-a-short-plot-writes-the-ends-of-its-value-axis.md)
  states the rule.
- The labels of the axis of values stand at the right of their column by
  default. Each label then ends at the axis, and the labels end in the same
  cell. The field `value_labels` chooses the side.
- The label column has one width, which the chart plans before the data
  arrives. The width never comes from the labels of one frame, so the plot
  keeps its width while the labels change. The section
  [The label column](#the-label-column) gives the rules.
- Each series takes the next colour of a fixed list of colours. The page
  [The panels](README.md#colour-of-a-series) gives that list. A chart of one
  series that states a gradient takes the colours of the gradient.
- A panel with the legend `"box"` shows the legend in its top right corner
  only when each of these conditions holds:
  - the panel holds two series or more;
  - the panel is 30 cells wide or more;
  - the legend needs a quarter of the width of the chart or less, and a quarter
    of the height of the chart or less.

  The field `legend` takes `"box"` when the panel states no value. The field
  can also put the legend in the top border of the panel. The section
  [Field `legend`](#field-legend) states the rules.
- The glyph of the chart follows the key `m`. The guide
  [Change the glyph of a chart](../../how-to/change-the-glyph-of-a-chart.md)
  describes each glyph. The section [Line glyphs](#line-glyphs) states the
  rules of the glyphs `line` and `heavy line`.

## Grid of time

A chart keeps the shape of its data while its window moves. The panel puts each
point on a grid of time that does not move with the window. One step of the
grid is one column of dots of the plot. A column of dots is the smallest column
that the glyph draws. Braille and octant hold 2 columns of dots in one cell.
Half block, block, line, and heavy line hold 1.

- A moment keeps its step. On each refresh the chart moves to the left by a
  whole count of columns. Each column that stays in the plot keeps its dots.
- The scale of the grid is the width of the window, the width of the plot, and
  the glyph. The shape can change one time when one of the three changes. Each
  of these three things changes the scale:
  - a new size of the terminal;
  - a key that makes the window wider or narrower;
  - the key `m`.

  A new value never changes the scale, because the label column keeps the
  width that the chart planned.
- A key that moves the window keeps the scale. A held window that a person
  moves keeps each column.
- A chart of one series moves by one column of dots. Two series on one side of
  a plot can draw in one cell. A chart that holds two such series or more
  therefore moves by whole cells. A diverging chart with one series on each
  side moves by one column of dots. A strip panel gives the coarsest step to every
  chart of the strip. The page [Strip panel](strip.md#grid-of-time) states
  the rule.
- A plot of one row with a gradient colours each cell by the value of its
  points. It therefore also moves by whole cells, so each cell keeps its colour
  while the window moves.
- The step that holds the end of the window is the last column of the plot. A
  chart that moves by whole cells can end its plot one column of dots after
  that step.
  The chart draws that step at once. The last column can therefore grow one
  time while its step fills.
- A point outside the window is outside the plot. The line to such a point
  stops at the edge of the plot. The oldest column can therefore change one
  time, when that point leaves the answer of the data source.
- When one step holds several samples, a filled chart shows the largest of
  them. A chart with no fill draws its line through each of them.
- A step with no sample between two samples is not a hole. The line joins the
  two samples.

The field `step` chooses the width of one step:

| value | the width of one step | what the plot shows |
|---|---|---|
| `"exact"` | The width of the window divided by the count of the columns of dots. A window of 2 minutes on 132 columns of dots gives 0.909 seconds. | The window. With a refresh of 1 second, such a chart moves 1 column on most refreshes and 2 columns on the others. |
| `"round"` | The smallest round time that is not less than the exact step. The round times are 1, 2, 5, 10, 15, and 30 seconds, the same counts of minutes, 1, 2, 3, 6, and 12 hours, and whole days. The same window gives 1 second. | A little more than the window: 132 seconds here. The labels of the axis of time name the moments that the plot shows. The chart moves by the same count of columns on each refresh. |

A panel that states no value uses `"exact"`.

With `step = "round"` the plot is wider than the window. The program therefore
asks the data source for the time that the plot shows. Each column of the plot
then holds a point when the data source holds one. The program cannot know the
width of the label column before the data source answers, because the chart
plans that width from the first answer. It therefore asks for the largest time
that any planned width gives: 2 to 12 cells with the time labels below the
line, and 1 to 12 cells with the time labels in the line or with no time
labels. A panel that states `label_width` takes that width as the narrowest
width, and as the widest width when it is wider than 12 cells. The request
then covers the plot that the chart draws after it plans its width. A chart
with the exact step asks for the window alone. The labels of the axis of time name the
two moments that the plot shows.

A dashboard with `align = "column"` measures the label column of such a chart
with the area of the chart. The first label of the axis of time names an
earlier moment than the start of the window, and that label can need more cells.

A chart takes no grid in each of these three conditions. Its axis of time then
covers the window and each point:

- the plot holds fewer than 2 columns of dots;
- the window has no width;
- one exact step is shorter than 1 millisecond.

A panel that a program draws with no window also takes no grid. The page
[The crates](../crates.md) names the method that states the window.

## Line glyphs

The glyphs `line` and `heavy line` draw a series as one line of box drawing
characters. A box drawing character is a character that holds a part of a line.
The key `m` selects these glyphs after the glyph `block`. The field `marker` of
the dashboard file also selects them. The section [Field `marker`](#field-marker)
states the field.

| glyph | horizontal | vertical | rise ends the old row | rise starts the new row | fall leaves the old row | fall starts the new row |
|---|---|---|---|---|---|---|
| `line` | `─` | `│` | `╯` | `╭` | `╮` | `╰` |
| `heavy line` | `━` | `┃` | `┛` | `┏` | `┓` | `┗` |

![Two time series panels at the top draw their lines with box drawing characters. The panel one series colours each cell of its line by the height of its row. The panel two series draws two lines, and the later line wins each cell that both lines share. The panel stack at the bottom draws two filled bands of braille characters. The first key press selects the arc line, and the second key press selects the heavy line. The panel stack keeps its bands of braille.](../../../media/line_markers.gif)

The panel at the top left draws one series with a gradient, and the panel at the
top right draws two series. Look at the corners of each line, and at the cells
that the two lines share. The panel at the bottom stacks two series, so it draws
with braille while the other panels draw their lines.

- A stacked chart draws no line with these glyphs. It draws with braille, and
  each of its cells is the cell of the glyph braille. The section
  [Stacked chart](#stacked-chart) states the reason. The rules below hold for
  each chart that does not stack.

- A column of cells holds one point of each series, and a row of cells holds
  one level. The chart rounds each value to a row of the plot.
- A column keeps the row of its value, and it draws one character for each row
  that its line crosses.
  - The value stays in the row of the column before: the column holds the
    horizontal character in that row.
  - The value rises. The column holds the corner that ends the old row and the
    corner that starts the new row. It holds the vertical character in each
    row between them.
  - The value falls. The column holds the corner that leaves the old row and
    the corner that starts the new row. It holds the vertical character in each
    row between them.
- The first column of a series has no column before it, so it holds the
  horizontal character.
- A hole ends the line, and the columns of a hole stay empty. The column after a
  hole starts with the horizontal character, as the first column does.
- A step with no sample between two samples of one run is not a hole. Its column
  holds the row of the sample before it, and the next sample draws the rise or
  the fall. The line draws nothing after the newest sample.
- A column that holds several samples takes the largest value. Each frame then
  gives the same row to the same step.
- The panel draws no fill with these glyphs. A panel that fills its area with
  the other glyphs draws the line alone here.
- Each series draws its line in its own colour. Where two series give a
  character to the same cell, the later series wins the cell. The later series
  is the series that the legend lists later. The earlier series stays visible
  only in the cells that the later series leaves free.
- These glyphs suit series that lie far from each other. A row holds one
  level, so two series that lie near each other share many cells, and the
  earlier series loses them. The glyph braille has a finer grid, and it shows
  both series better.
- The legend, the axes, and the labels stay on top of the chart. A cell of the
  legend keeps its text.
- A chart of one series with a gradient colours each cell of the line by the
  height of its row. A plot of one row colours each cell by the value of its
  column. The section [Gradient](#gradient) states the rest of the rules.
- A diverging chart draws each side with the same rules. The lower side mirrors
  the upper side below the zero line: a larger value is a fall on the screen,
  so the corners face the other way.
- The small charts of the panels `stat` and `grid` draw no line. They draw the
  eight bars from `▁` to `█` with the glyphs `line` and `heavy line`.
- A chart that draws with these glyphs asks the data source for one point for
  each cell of its width.

The grid of time gives one step to each column of cells. The character of a
column depends on the value of its own step. It also depends on the value of the
step before it, and on nothing else. A column therefore keeps its character
while the window moves, until it leaves the plot. Two columns are the
exception:

- The newest column can change one time while its step fills.
- The oldest column has no column before it in the plot. It takes the value of
  the point that lies before the plot, when the data holds that point. It
  otherwise starts with the horizontal character.

The page
[Architecture decision record 0123](../../../contributor/adr/0123-a-chart-can-draw-its-line-with-box-drawing-characters.md)
records the rules.

## Gradient

A gradient is a list of colours, from the colour of a low value to the colour
of a high value. A panel that states the field `gradient` colours each cell of
its chart by the height of that cell. Each colour therefore makes a band across
the chart, and a tall peak shows each colour, one above the other.

The example below is a part of a dashboard file, and it does not load alone.

```toml
[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
gradient = true
grid = { x = 0, y = 0, w = 16, h = 8 }
```

The chart follows these rules:

- The value `true` gives the default gradient. Its colours are `green`,
  `yellow`, and `red`. Each colour takes one third of the rows of the chart.
- A table `[panel.gradient]` states the colours, the levels, and the blend. The
  page [The dashboard file](../dashboard-file.md#field-gradient) lists each
  key.
- A level is the value where one colour ends and the next colour starts. A
  gradient that states no level divides the axis that the chart shows into
  equal parts.
- Each row of cells of the chart has one colour.
- A gradient of steps that states no level gives each colour the same count of
  rows. The rows that remain go to the hottest colours, one row each. The
  hottest colour is the last colour of the list. The table below gives the
  counts.
- A gradient that states its levels, and a gradient with `blend = true`, read
  the value of the axis at the middle of the row. The row takes the colour of
  that value. A value that is at a level takes the colour above that level.
- A chart with 2 rows of cells or more, and fewer rows than the gradient has
  colours, cannot show each colour. It keeps the hot colours, which are the colours of the high
  values. The top row takes the last colour, and each row below it takes the
  colour before. The chart thus loses the colours of the low values first. A chart of 2 rows with the default gradient
  shows yellow below red.
- A chart of one row of cells colours each character by the value of that
  character. The value of a character is the largest value of the points in
  that character. A character that holds a part of the line and no point takes
  the colour of the character on its left. A character before the first point
  of the plot takes the value of the point before the plot. The line from that
  point crosses the character. A hole shows no colour. The chart takes the
  levels of the gradient from the axis, as a chart of more rows does.
- A chart of one row of cells with a gradient moves by whole cells. Each
  character therefore keeps its colour while the window moves.
- The gradient colours each cell that holds a point, a line, or a fill. It
  changes no symbol of a cell. The border, the axes, and the labels keep their
  colours.
- The gradient colours a chart of exactly one series. A chart of two series or
  more keeps the colour of each series, because a reader tells the series
  apart by those colours.
- The levels follow the axis. An axis that takes its ends from the data moves
  the bands when the data changes. State `min` and `max` to keep each band at
  one place.
- A chart that shows bits reads each stated level as a count of bits. The chart
  divides each level by 8 before it compares the level with the axis.

This table gives the count of the rows of each colour for a gradient of five
colours that states no level:

| rows of the chart | rows of each colour, from the coldest to the hottest |
|---|---|
| 5 | 1, 1, 1, 1, 1 |
| 6 | 1, 1, 1, 1, 2 |
| 7 | 1, 1, 1, 2, 2 |
| 8 | 1, 1, 2, 2, 2 |
| 9 | 1, 2, 2, 2, 2 |
| 10 | 2, 2, 2, 2, 2 |

A chart whose rows do not divide equally looks hotter than its values. With 7
rows on an axis from 0 to 100, the fourth colour starts at 43 in place of 60.
The fifth colour starts at 71 in place of 80. A number and the mark in a legend
take the colour of their own value, so they can show a colder colour than the
chart. State `levels` when each colour must start at an exact value.

The key `blend = true` of the table removes the steps between the colours:

- Each colour has an anchor, which is the value in the middle of its band. The
  chart shows the colour alone at its anchor.
- Between two anchors, each row shows a mix of the two colours.
- Below the first anchor the chart shows the first colour, and above the last
  anchor it shows the last colour.
- A chart of 2 rows or more, with fewer rows than colours, keeps the hot
  colours, as a chart with steps does. It shows no mix, because no row lies between two
  anchors.

A colour of a gradient is one of the 16 colour names of a terminal, or a
24-bit colour in the form `#rrggbb`. A terminal draws a name in the shade of
its own theme. A blend always draws 24-bit colours, and it gives each name one
fixed shade. A terminal that holds 16 colours alone can draw a 24-bit colour in
another colour. This project did not measure such a terminal.

A panel of the kind `stat`, `gauge`, `bargauge`, `table`, or `top` can state a
gradient too. Such a panel colours a number by its value. The page
[Numbers and units](../numbers-and-units.md#gradient-of-a-number) states that
rule.

## Diverging chart

A diverging chart holds a zero line in the middle of its plot. The plot is the
part of the chart between the axes. Some series grow up from the zero line,
and the others grow down from it. A reader then sees two directions in one
panel, such as the download and the upload of a network.

A target that states `below = true` draws its series below the zero line. Each
other target draws its series above that line. A panel diverges when one of
its targets states `below = true`.

The example below is a part of a dashboard file, and it does not load alone.

```toml
[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "machine"
expr = "network.rx"

[[panel.target]]
source = "machine"
expr = "network.tx"
below = true
```

The side above the zero line is the upper side, and the side below the line is
the lower side. The chart follows these rules:

- The chart mirrors each series of the lower side. The numbers stay as the data
  source gave them, so another panel of the same query shows the same numbers.
- The zero line lies in the middle of the plot. A plot with an odd count of
  rows gives the row in the middle to the upper side.
- A plot of one row holds the upper side alone. It draws no series of the lower
  side.
- The zero line keeps its place while one side holds no series. A target that
  returns no data is an example.
- The chart fills each series from the zero line to its line. The fill goes up
  on the upper side, and it goes down on the lower side.
- The two sides share no cell. Each side holds a row of dots of its own for
  the value 0, next to the zero line.
- Each side has a scale of its own. Each side ends at the round number above
  the largest value of its own series. A small upload therefore keeps its shape
  beside a large download. The labels state the two ends.
- The field `max_percentile` can lower the end of each side to an end that
  follows a percentile of the values of that side. The section
  [Top at a percentile](#top-at-a-percentile) states the rule.
- The field `max` of the panel gives both sides one end. The heights of the
  two sides then compare.
- The axis of values holds three labels. The top row holds the end of the upper
  side. The last row of the upper side holds the value 0. The bottom row holds
  the end of the lower side.
- Each label states the size of a value, so no label holds a minus sign. An
  upload of `1.2Mi/s` reads `1.2Mi/s`. The unit, the scale, the short form,
  and the form in bits apply as they do for each other chart.
- A side that holds no series has no end, and its label stays empty. A plot of
  two rows shows the two ends, and it shows no label for the value 0.
- A number below 0 has no size on such a chart. The chart draws it on the zero
  line of its side.
- A value past the end of its side fills that side up to its end. The field
  `max` of the panel can set an end below the values.
- Several series of one side follow the rules of a chart of several series.
  The lower side applies those rules as a mirror shows them. Each series there
  shows its fill from its line up to the next line above it.
- The legend, the colour of each series, the glyph, and a hole in the data
  follow the rules of each other chart.
- Such a panel cannot state the field `min`, because each side starts at the
  zero line. It cannot state a gradient, because it keeps the colour of each
  series. The page [The dashboard file](../dashboard-file.md#second-step-dashboardvalidate)
  gives the text of each error.

The end of a side follows the rules of the next section, with one change: the
lower end of each side is the zero line.

## Stacked chart

A stacked chart draws each series on top of the sum of the series before it.
The first target lies at the bottom, and the upper edge of the last series is
the sum of all the series. The band of a series is the part of the plot
between the upper edge of the series below it and its own upper edge. Each
band takes the colour of its series. A reader then sees the parts of one
whole. The share of the processor that user code takes and the share that
system code takes are an example.

A panel stacks its series when it states `stack_series = true`. The example
below is a part of a dashboard file, and it does not load alone.

```toml
[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
stack_series = true
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "cpu.user"
legend = "user"

[[panel.target]]
source = "test"
expr = "cpu.system"
legend = "system"
```

![A stacked chart of the share of user code and the share of system code. The share of user code fills the bottom band, and the share of system code fills the band on top of it. At the right, the same two series with no stack start at the bottom and lie one behind the other. Below them, three series fill three bands.](../../../media/stacked_chart.gif)

The chart follows these rules:

- The chart adds the series at each moment where one series holds a point. A
  series with no point at that moment adds the value of its own line there. Two
  data sources can therefore give their points at different moments.
- A hole of a series is a hole of its band and of each band above it. The
  bands below the hole keep their values. A value of 0 in place of the hole
  makes the top of the stack fall. A reader then sees a fall that did not
  happen.
- A number below 0 adds nothing to the stack. The parts of a whole are never
  below 0.
- A sum past the top of the axis fills the plot up to the top. Each band keeps
  its colour up to the top, and a band that lies wholly above the top draws no
  dot. The legend still states the true value of each series. The section
  [A value past an end of the axis](#a-value-past-an-end-of-the-axis) states
  the rules.
- The axis of values starts at 0. The field `max` of the panel sets the top.
  A panel can state no `max`. A largest value that the data source attaches to
  the columns then sets the top, as long as the sum stays at or below it. The
  total of the memory of a machine is an example. In every other condition,
  the top is the round number above the largest sum. The field
  `max_percentile` can lower the top to a top that follows a percentile of
  the sums. The section [Top at a percentile](#top-at-a-percentile) states the
  rule. The field `min` of the panel
  sets the bottom. The bands start at 0, or at the bottom of the axis when the
  field `min` lies above 0.
- A cell holds the dots of every band, so the upper edge of the stack is the
  line of the sum. A cell of braille or of octants shows one
  colour. It takes the colour of the band that owns the most of its dots, and
  a tie goes to the upper band.
- In each column, a band of one row of dots or more keeps a cell of its own
  colour where the column has room. It takes a cell where it owns
  dots from a band that keeps another cell. A thin band therefore shows, also
  in a short plot. Two thin bands that lie in one cell share that cell, and
  the band with more dots there shows. A band thinner than one row of dots
  can show no colour.
- A cell of half blocks shows the band of each half. The upper half and the
  lower half of one cell can then hold two bands.
- A stacked chart is always filled.
- The legend names the top band first, so its order is the order of the bands
  on the screen. Each name has the colour of its band.
- A stacked chart draws with braille while its glyph is `line` or `heavy line`.
  One row of those glyphs holds one level. The edges of two bands can therefore
  share a row, and one of the two bands then does not show. The panel also asks
  the data source for the points of braille. The field `stack_series` decides,
  so a stacked chart of one series follows this rule too.
- A chart of one series follows the same rules: the axis starts at 0, and a
  number below 0 counts as 0.
- The fields `axis`, `value_labels`, and `step` apply as they do for each
  other chart. A stacked chart of two series or more moves by whole cells while
  the window moves.
- Such a panel cannot hold a target that states `below = true`, because a
  stack starts at the bottom of the axis. It cannot state a gradient, because
  each band keeps the colour of its series. It cannot state the marker `"line"`
  or `"heavy line"`, because it would never draw with it. The page
  [The dashboard file](../dashboard-file.md#second-step-dashboardvalidate)
  gives the text of each error.

The guide [Stack the series of a chart](../../how-to/stack-the-series-of-a-chart.md)
shows a whole dashboard file.

## A value past an end of the axis

The field `max` sets the top of the axis, and the field `min` sets the bottom.
The data can pass such an end. The panel then follows these rules:

- An area fills up to the end that its values pass. A filled chart, a stacked
  chart, and each side of a diverging chart follow this rule.
- An edge that crosses an end fills up to that end from the place where it
  crosses.
- A band of a stacked chart whose upper edge passes the top fills up to the
  top. A band that lies wholly above the top draws no dot, because the plot
  has no room for it.
- A band whose upper edge lies below a stated `min` draws no dot. The band
  above it fills from the bottom of the plot.
- A chart with no fill draws its line inside the plot alone. The glyphs `line`
  and `heavy line` follow this rule too.
- The chart draws no dot outside its plot.
- The legend and the label of each value state the true value. Only the
  picture of the area stops at the end.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.three]` of the kind
`testdata` that states `series = 3`. The three series stay between 0 and 100,
so their sum can pass the top of 150:

```toml
[[panel]]
title = "a stack past the top"
kind = "timeseries"
unit = "percent"
min = 0
max = 150
stack_series = true
grid = { x = 0, y = 0, w = 12, h = 16 }

[[panel.target]]
source = "three"
expr = "random_walk"
legend = "walk {{series}}"
```

![Three charts whose data passes the end of the axis. At the left, three series lie in one stack. The band of the top series fills the plot up to 150% where the sum passes it. At the top right, two filled series pass the top of 60% and fill up to it. At the bottom right, both sides of a diverging chart pass the end of 60% and fill up to their ends.](../../../media/past_the_top.gif)

The field `max_percentile` clips each value above the top that it sets. The
section [Top at a percentile](#top-at-a-percentile) states that rule.
[ADR 0192](../../../contributor/adr/0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md) records the rules of this section.

## Ends of the axis of values

The panel finds each end of the axis with the first rule that applies:

1. The field `min` of the panel sets the bottom end, and the field `max` sets
   the top end.
2. A data source can attach a smallest value and a largest value to a column.
   The axis then reaches at least those values. A value past such a limit still
   widens the axis.
3. The data sets the end in every other condition. The top is the smallest
   round number that is not below the largest value. The bottom is 0 when the
   smallest value is 0 or more and lies near 0. Otherwise the bottom is the
   largest round number that lies below the smallest value by 1 percent or
   more. A negative value takes the round number away from 0.

The data source `sysinfo` attaches the range 0 to 100 to each share of use. A
chart of such a share therefore reaches 100.

The field `max_percentile` can then lower the top end. The top end then
follows a percentile of the values, when that top lies below the top end of
the rules above. The section
[Top at a percentile](#top-at-a-percentile) states the rule.

### Round numbers

The round numbers depend on the unit and on the scale:

| value | round numbers |
|---|---|
| a count of bytes on the IEC scale | 1, 2, 4, 8, 16, 32, 64, 128, 256, and 512 times a power of 1024 |
| each other value | 1, 2, and 5 times a power of 10 |

A label of a count of bytes on the IEC scale therefore reads `16Mi/s`, and not
`15.3Mi/s`. A percent, a number of seconds, a temperature, and a number with
no unit take 1, 2, and 5 times a power of 10. A count of bytes on the SI scale
takes them too. The top of a share of use stops at 100 while the data does not
pass 100. A panel that shows a count of bytes in bits takes the round number of
the bits that the labels show.

The axis scales again only when the data passes a round number. A value that
stays below the top does not move any end. When the data does pass a round
number, the axis changes one time, and the whole shape of the chart changes
with it. The reason is the same as for the scale of the grid of time. The page
[Numbers and units](../numbers-and-units.md#round-numbers-of-an-axis) holds the
numbers of each unit.

A diverging chart applies the same rule to each side. The top of the upper
side and the end of the lower side are round numbers of their own data. A
gradient divides the axis that the chart shows, so its levels follow the round
ends.

## Top at a percentile

One spike can make the axis of values tall. Every other value of the window
then lies in the bottom row. The field `max_percentile` sets the top of the
axis by a percentile of the values, in place of the largest value. A
percentile is the value below which that percent of the values lie. The value
`90` puts the top at 1.2 times the 90th percentile in the first frame. After
that frame, the top grows at once when the percentile passes it. The top
shrinks only when the percentile falls below half of it. The axis therefore
changes rarely, and by small steps.

The example below is a part of a dashboard file, and it does not load alone.

```toml
[[panel]]
title = "network in"
kind = "timeseries"
unit = "bytes/s"
max_percentile = 90
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "machine"
expr = "network.rx"
```

A value above the top is a clipped value. The panel follows these rules:

- The value of the field is a number more than 0 and not more than 100. The
  value 100 gives the axis of a panel that states no field.
- The values are the values of each series inside the window. A hole is no
  value.
- Put the `n` values in order from the smallest, and give the smallest the
  rank 0. The percentile `p` lies at the rank `p / 100 * (n - 1)`. A rank
  between two whole ranks takes the value on the straight line between the
  values of those two ranks. The function `quantile` of PromQL uses the same
  rule.
- The field has no effect on too few values. The values above the percentile
  must hold one whole value, so `n * (100 - p) / 100` must be 1 or more. The
  percentile 90 therefore needs 10 values, and the percentile 99 needs 100
  values. With fewer values, the panel draws the axis of a panel that states
  no field.
- The top `E` follows the percentile `P` from one frame to the next:
  1. The first frame takes `E = 1.2 * P`. The panel rounds `E` up to two
     significant digits of the number that the label writes. A label
     therefore reads `520Ki/s` or `1.3Mi/s`, and not a round number. A panel
     that shows bits rounds the bits. The top holds no decimal place that the
     label does not write, so a share in percent ends at a whole number.
  2. A percentile above `E` makes the top grow at once, to `1.2 * P`, rounded
     up in the same way.
  3. A percentile below `0.5 * E` makes the top shrink, to `1.2 * P`, rounded
     up in the same way.
  4. In each other frame, the top stays. The axis therefore stays the same
     while the percentile moves between half the top and the top.
- The program keeps the top of each panel, of each chart of a strip panel, and
  of each side of a diverging chart. The full screen shows the same top as
  the dashboard. A new time range, a new value of a variable, and a new
  dashboard file start each top again at the first frame.
- A percentile that equals the largest value changes nothing. The panel then
  draws the axis of a panel that states no field. A frame with too few
  values, and a frame with no data, draw the same axis. In each such frame,
  the top of the frame before stays for the next frame.
- A percentile of 0 or less takes the round number above it, by the rule of
  the section [Round numbers](#round-numbers). A side whose values are 0 in
  more than 90 percent of the window therefore ends at 1.
- The field never raises the top. The panel takes the smaller of two tops:
  the top of the rules above, and the top of a panel that states no
  field. A largest value that a data source attaches to a
  column therefore holds when it lies below the top of the rules above. A
  share of use of the data source `sysinfo` ends at 100 or lower.
- The bottom keeps its rule. The field `min` sets it, or the data sets it, as
  the section [Ends of the axis of values](#ends-of-the-axis-of-values) states.
- The panel draws a clipped value at the top of the plot. The top cell of its
  column takes the colour white, and the cell keeps its glyph. A reader then
  sees that the value passes the top. The numbers of the data do not change.
- A cell of the legend keeps its cell over such a column. A label inside the
  plot also keeps its cells.
- A diverging chart takes the percentile of each side by itself, from the
  values of the series of that side. A value below 0 counts as 0. The end of
  the lower side lies in the bottom row of the plot. The mark of a clipped
  value of that side therefore stands in the bottom row. A plot of one row
  holds the upper side alone, so a clipped value of the lower side takes no
  mark there.
- A stacked chart takes the percentile of the sum of the stack at each moment.
- The labels of the axis of values state the two ends of the axis, as they do
  for each other chart.
- The panel knows no top before the data arrives. Its label column therefore
  takes the widest text of its format, as the section
  [The label column](#the-label-column) states. Each label of the top fits
  that column. A label of the top can need two more cells than a round number:
  `8.3Mi/s` takes 7 cells, and `8Mi/s` takes 5. A width that the field
  `label_width` states holds, and a label that is wider shows `—`.
- A gradient runs over the two ends of the axis, as the section
  [Gradient](#gradient) states. The colours of a gradient with equal parts
  therefore follow the top. A gradient with stated levels keeps the colour of
  each value.
- A panel cannot state both `max` and `max_percentile`, because each of the two
  sets the top. The page
  [The dashboard file](../dashboard-file.md#second-step-dashboardvalidate)
  gives the text of each error.

The built-in dashboard of floc states `max_percentile = 90` for its panel `network`.

A program that draws the widget `TimeSeriesPanel` itself chooses whether the
chart keeps its top. A chart that keeps no top takes the round number above
the percentile at each frame, by the rule of the section
[Round numbers](#round-numbers). That axis stays the same while the
percentile changes below one round number. The page
[Put a dashboard inside your program](../../tutorials/put-a-dashboard-inside-your-program.md)
shows the view that keeps the top for each panel.

## Axes inside the plot

The field `axis` selects the form of the value axis. It does not set the time
axis. The field `time_labels` sets the time axis, and the section
[Time labels in the line](#time-labels-in-the-line) states its rules. The
default form `"full"` draws the chart that the sections above describe. The
other two forms give the room of the label column and of the line of the value
axis to the plot. Each of them writes the two ends of the range over the cells
of the plot.

| value | what the chart draws |
|---|---|
| `"full"` | A column of value labels and a line of the value axis. This value is the default value. |
| `"inside"` | No column of value labels and no line of the value axis. Each end of the range stands at the left of the plot. |
| `"inside right"` | The same parts as `"inside"`. Each end of the range stands at the right of the plot. |

The old text `"inside with time"` still loads, as an old name for `"inside"`.
The program writes `"inside"` when it writes a file back.

The default value of `time_labels` is `"below"` for every value of `axis`. A
panel that states `axis = "inside"` or `axis = "inside right"` and no
`time_labels` therefore draws the line and the labels of the time axis below
the plot. An older file drew no time axis for such a panel. Add `time_labels = "none"` to such a panel to keep the old
screen.

The sketches below show a panel `cpu` with the range 0 to 100 percent. Each
panel states `time_labels = "none"`, so the chart draws no time axis. The dots
of the chart are not drawn.

```text
"inside"                     "inside right"
╭─╮cpu╭───────────────╮       ╭─╮cpu╭───────────────╮
│100%                 │       │                 100%│
│                     │       │                     │
│0%                   │       │                   0%│
╰─────────────────────╯       ╰─────────────────────╯
```

The sketch below shows the same chart with `axis = "inside"` and no
`time_labels`. The chart draws the time axis below the plot.

```text
"inside"
╭─╮cpu╭───────────────╮
│100%                 │
│                     │
│0%                   │
│─────────────────────│
│-2m      -1m      now│
╰─────────────────────╯
```

A chart with an axis inside the plot follows these rules:

- The plot starts at the first column inside the border, and it ends at the last
  column. The plot takes every row inside the border, except the rows of the
  time axis. The time axis takes two rows with `time_labels = "below"`, one row
  with `time_labels = "in the line"`, and no row with `time_labels = "none"`
  or `time_labels = "inside"`.
- The top label is the text that the top label of the label column holds in
  the form `"full"`. It stands in the first row of the plot. The bottom label is
  the smallest value of the axis, and it stands in the last row. The chart
  draws no other label.
- No label stands in the row of a time axis inside the plot. A chart that
  states `time_labels = "inside"` and does not diverge draws that axis over the
  last row of its plot. Its bottom label therefore stands in the row above the
  axis. The section [Time axis inside the plot](#time-axis-inside-the-plot)
  states the rules.
- A label starts at the first column of the plot, and one space follows it.
  The form `"inside right"` ends the label at the last column, and one space
  stands before it.
- A label and its space replace the cells of the chart below them. The label
  takes the style of a label of the form `"full"`, and the space takes no style.
- A diverging chart writes the end of the upper side at the top. It writes the
  end of the lower side at the bottom. The zero line gets no label. Suppose
  that no series draws above the zero line. The upper side then has no end, so
  the chart draws no top label on a plot of 2 rows or more.
- A plot of one row draws the top label only. A plot that is narrower than its
  widest label and 5 more cells draws no label.
- The form `"inside right"` puts the legend at the top left, so the legend and
  the top label share no cell. The other forms keep the legend at the top
  right. A label wins in a cell that the legend and a label share.
- A chart that draws a time axis with the form `"inside"` or `"inside right"`
  writes the labels of that axis itself. The first label starts at the first
  column of the plot. The labels follow the rules of the section
  [Grid of time](#grid-of-time) in every other way.
- The limits `min` and `max`, the round ends, the gradient, the fill,
  and the marker apply to the plot of the form. The grid of time takes the
  count of the columns of that plot.
- The panel gives no width to the label column of a stack, and it takes none.
  The field `align` therefore changes no cell of this chart.
- The panel cannot state `value_labels` with a form other than `"full"`,
  because such a chart has no label column.

A label hides the cells of the chart below it. A reader who needs those cells
selects the form `"full"`.

The page
[Give a chart the room of its axis](../../how-to/give-a-chart-the-room-of-its-axis.md)
shows the field in use.

## Time labels in the line

The field `time_labels` sets the time axis. It does not depend on the field
`axis`. The default value `"below"` draws the labels in a row below the line of
that axis. The value `"in the line"` writes the labels into the line. The row
below the line then belongs to the plot, so the plot gains one row. The value
`"none"` draws no line and no label, so the plot takes both rows. The value
`"inside"` gives both rows to the plot, and it writes the line and the labels
over one row of the plot. The section
[Time axis inside the plot](#time-axis-inside-the-plot) states its rules.

| value | what the chart draws |
|---|---|
| `"below"` | The line of the time axis, and a row of time labels below it. This value is the default value. |
| `"in the line"` | The line of the time axis with the time labels in it. The plot takes the row below the line. |
| `"none"` | No line and no label of the time axis. The plot takes those rows. |
| `"inside"` | The line of the time axis with the time labels in it, over one row of the plot. The plot takes the rows of the time axis, and the axis hides the data of its row. |

Every pair of `axis` and `time_labels` is valid. The pair `axis = "full"` and
`time_labels = "none"` draws a value axis and no time axis. The sketches below
show a panel `cpu` of 30 by 8 cells, with the range 0 to 100 percent and a live
range of 2 minutes. The dots of the chart are not drawn.

```text
"full", "below"                    "full", "in the line"
╭cpu─────────────────────────╮     ╭cpu─────────────────────────╮
│100%│                       │     │100%│                       │
│    │                       │     │    │                       │
│ 50%│                       │     │ 50%│                       │
│  0%│                       │     │    │                       │
│    └───────────────────────│     │  0%│                       │
│  -2m         -1m        now│     │    └ -2m ──── -1m ───── now│
╰────────────────────────────╯     ╰────────────────────────────╯

"inside", "below"                  "inside", "in the line"
╭cpu─────────────────────────╮     ╭cpu─────────────────────────╮
│100%                        │     │100%                        │
│                            │     │                            │
│                            │     │                            │
│0%                          │     │                            │
│────────────────────────────│     │0%                          │
│-2m         -1m          now│     │-2m ─────── -1m ──────── now│
╰────────────────────────────╯     ╰────────────────────────────╯
```

A chart with the time labels in the line follows these rules:

- The line stands in the last row inside the border, and the plot takes every
  row above it.
- The first label stands to the right of the corner, so the label column holds
  the labels of the axis of values alone. A held window writes a clock label
  of 8 characters. Below the line, that label takes 7 cells of the label
  column. In the line, the plot keeps those cells.
- The axis `"full"` keeps the corner `└`. One space stands after the corner,
  and the first label starts in the second column of the plot. The axes
  `"inside"` and `"inside right"` start the first label in the first column of
  the plot.
- The last label ends in the last column of the plot. The middle label stands
  in the middle of the plot.
- One space stands between a label and each cell of the line beside it, so a
  minus sign never touches the line. A space takes no style. A label takes the
  style of a time label below the line.
- A label stands whole, or it leaves. When the three labels do not fit, the
  middle label leaves first. The last label leaves next, and the first label
  leaves last. The line then stands alone.
- An area of 2 rows inside the border holds a plot of 1 row and the line with
  its labels. An area of 1 row holds the plot alone, as the labels below the
  line do.
- The labels hold the same texts as the labels below the line: the distance
  from the present moment for a live range or a following range, and the time
  of day for a held range. The time of day takes the clock of the dashboard,
  and a label stands in the same place on each clock.
- The labels and the line do not move while the window moves. Each rule of the
  section [Grid of time](#grid-of-time) holds.
- The gradient, the diverging chart, the fill, each marker, and the legend use
  the taller plot. A taller plot can show a legend that a shorter plot hides.
- The field `align` gives the chart the width of its stack, as it does for
  the labels below the line.

The built-in dashboard of floc states `time_labels = "in the line"` for its panels
`cpu`, `user+system`, and `memory`. It states `time_labels = "inside"` for its
panel `network`, which also states `axis = "inside"`.

The page
[Give a chart the room of its axis](../../how-to/give-a-chart-the-room-of-its-axis.md#write-the-time-labels-in-the-line)
shows the field in use.

## Time axis inside the plot

The value `"inside"` of the field `time_labels` puts the time axis inside the
plot. The chart takes the layout of the value `"none"`, so the plot takes
every row inside the border. The chart then writes the line of the time
axis and the time labels over one row of the plot:

- A chart that does not diverge takes the last row of its plot.
- A diverging chart takes the last row of its upper side. The zero line lies
  at the bottom of that row.

The sketches below show a panel `cpu` of 30 by 8 cells, with the range 0 to
100 percent and a live range of 2 minutes. The dots of the chart are not
drawn.

```text
"inside", "inside"                 "full", "inside"
╭cpu─────────────────────────╮     ╭cpu─────────────────────────╮
│100%                        │     │100%│                       │
│                            │     │    │                       │
│                            │     │    │                       │
│                            │     │ 50%│                       │
│0%                          │     │    │                       │
│-2m ─────── -1m ──────── now│     │  0%├ -2m ──── -1m ───── now│
╰────────────────────────────╯     ╰────────────────────────────╯
```

The sketch below shows the panel `network` of the built-in dashboard of floc
with made-up data. The terminal holds 74 columns, which gives the panel 37
cells. Its
plot holds 5 rows, and the upper side
holds 3 of them. The axis takes the third row, so each side shows 2 rows.
The made-up data declares no largest rate, so the legend in the border shows
the names alone. The end of the lower side is 1.2 times its 90th percentile,
rounded up to two digits.

```text
╭─╮network╭──────────────╮■in ■out╭─╮
│4Ki/s   ⣀⣤⣶⡇       ⢀⣠⣴⣾        ⣀⣠⣶⣾│
│   ⢀⣠⣴⣾⣿⣿⣿⣿⣧   ⣀⣤⣶⣾⣿⣿⣿⣿⡄  ⢀⣀⣤⣶⣿⣿⣿⣿⣿│
│-2m ─────────── -1m ─────────── now│
│⣿⣿⣿⣿⣿⣿⠙⠛⠻⠿⣿⣿⣿⣿⣿⣿⣿⡏⠛⠛⠿⠿⣿⣿⣿⣿⣿⣿⣿⡟⠛⠻⠿⢿⣿│
│1.3Ki/s     ⠉⠉⠛⠻⠿⠇     ⠈⠉⠙⠛⠻⠿      │
╰───────────────────────────────────╯
```

A chart with the time axis inside the plot follows these rules:

- The plot keeps every row and every column of the value `"none"`. The axis
  takes no row of its own, so the data of the row of the axis is hidden. A
  reader who needs that row selects another value.
- Each cell of the row of the axis takes a cell of the line, a cell of a
  label, or a space. A label replaces whole cells, so no dot of the chart shows
  through a label.
- The labels follow the rules of the labels in the line: the places, the
  spaces beside each label, the order in which the labels leave, and the
  texts.
- A plot with an odd count of rows gives the row in the middle to the upper
  side. The axis then stands in the middle, and each side shows the same count
  of rows. A plot with an even count of rows shows one row less on the upper
  side than on the lower side.
- The axis `"full"` writes the tee `├` into the line of the value axis, in the
  row of the time axis. One space stands after the tee, and the first label
  starts in the second column of the plot. The label column keeps its label
  beside the tee: the lower end of the range, or the value 0 of a diverging
  chart.
- The axes `"inside"` and `"inside right"` write no value label in the row of
  the time axis. A diverging chart keeps its two ends in the first row and in
  the last row. A chart that does not diverge writes its bottom label in the
  row above the axis.
- The axis never hides the whole plot or a whole side. A plot of 1 row draws
  no time axis. A diverging chart of 1 row or 2 rows draws no time axis. Such
  a chart draws the chart of the value `"none"`.
- A strip panel gives no row to this axis. The last chart writes the axis over
  its own plot, and the other charts draw no time axis.
- A chart with no series writes `no data` in the middle row of its plot. When
  the axis stands in that row, the text stands one row higher.
- The labels and the line do not move while the window moves.
- The label column of the axis `"full"` counts no time label, as the column
  of the value `"none"` does. A held window therefore gives the plot the
  cells that a clock label below the line needs. The panel asks the data
  source for the points of that plot.

The built-in dashboard of floc states `time_labels = "inside"` for its panel `network`.
The page
[Give a chart the room of its axis](../../how-to/give-a-chart-the-room-of-its-axis.md#put-the-time-axis-inside-the-plot)
shows the field in use.

## The label column

A chart with the form `"full"` draws this column. A chart with another value of
the field `axis` draws no such column.

The chart plans the width of the column before the data arrives, and no width
ever comes from the values that the chart holds now. The plot therefore never
moves to the side while the data changes. The first rule of this list that
applies gives the width of the labels of the axis of values:

1. **The field `label_width`.** The panel states a count of cells from 1 to 32.
2. **A known range.** The chart knows both ends of its axis before the data
   arrives. The column then holds the widest of the three labels that those
   ends give: the bottom, the middle, and the top. The top is known when the
   panel states `max`, or when the data source declares a largest value. The
   bottom is known when the panel states `min`, when the data source declares
   the smallest value 0, or when the chart stacks its series. A chart that
   states `max_percentile` has no known top, because its top follows the data.
   A diverging chart knows the end of a side when the panel states `max`, or
   when the series of that side declare a largest value.
3. **The unit.** The column holds the widest text that the format of the panel
   can write.

The data source `sysinfo` declares the total memory as the largest value of
the memory. It declares the swap total as the largest value of the swap area
in use.
It declares the smallest value 0 for each signal. A chart of the memory
therefore plans the width of its labels from the total memory. The total
arrives with the first answer, so the chart plans the width at the first
answer, and it keeps that width after it.

The widths of rule 3:

| unit | width in cells | widest text |
|---|---|---|
| `percent` | 4 | `100%` |
| `celsius` | 5 | `100°C` |
| `seconds` | 6 | `59.99s` |
| `duration` | 9 | `999:59:59` and `99999999h` |
| no unit | 6 | `999.9K` |
| `bytes/s`, scale `iec`, short form | 9 | `999.9Mi/s` |
| `bytes/s`, scale `iec`, long form | 10 | `999.9MiB/s` |
| `bytes`, scale `iec`, short form | 7 | `999.9Mi` |
| `bytes`, scale `iec`, long form | 8 | `999.9MiB` |

The scale `si` takes one cell less than the scale `iec`, because its letters
hold one character. A count of bytes in bits takes the cells of the word `bit`
in place of the cells of the word `B`, which are 3 and 1. A panel that states
`decimals` takes 3 whole digits and the stated places, with the decimal point.
The unit `duration` ignores `decimals`, so it keeps 9 cells.

A chart that writes its time labels below the line writes its first time label
below the column. The column then also holds that label less one cell. A chart
that writes its time labels in the line or inside the plot, or that writes no
time label, counts no time label.

A label that is narrower than the column stands at the side that the field
`value_labels` states. A label that is wider than the column shows the symbol
`—` in place of its number, because no panel cuts a number. A share of use of
`1500` reads `2000%`, and that text is wider than the 4 cells of `percent`. A
value that passes a declared limit can also give a wider label. The column
keeps its width in each such case.

A dashboard that states `align = "column"` gives each chart of a stack the
widest of the planned widths. The charts of one column therefore start at the
same cell with no measure of each frame. A chart gives no more than a third of
its width to the labels.

## Field `marker`

The field `marker` states the marker that this chart draws with. A marker is the
set of characters that a chart draws its points with. The field takes one of six
texts: `"braille"`, `"octant"`, `"half block"`, `"block"`, `"line"`, and
`"heavy line"`.

```toml
[[panel]]
title = "network"
kind = "timeseries"
marker = "line"
grid = { x = 12, y = 0, w = 12, h = 8 }
```

- A chart that states a marker always draws with that marker. The key `m` does
  not change it, and neither does the field `marker` of the top level.
- A chart that states no marker draws with the marker of the dashboard. That
  marker is the value of the field `marker` of the top level, and the key `m`
  changes it. The page [The dashboard file](../dashboard-file.md#field-marker)
  states the field of the top level.
- The panel asks for the points of its own marker. A panel of 50 cells that
  states `"block"` asks for 50 points, and its neighbour of 50 cells that draws
  with braille asks for 100.
- A chart that states `"line"` or `"heavy line"` keeps the shape of its
  columns while the window moves, as the section
  [Line glyphs](#line-glyphs) states.
- The program rejects `"line"` and `"heavy line"` on a panel that states
  `stack_series = true`. A stacked chart draws with braille in place of those
  two markers. The same panel can stand in a dashboard whose top level states
  `"line"`, and the key `m` can select the two markers. The chart then draws
  with braille, and it asks for the points of braille.
- A strip panel also reads this field. The program rejects the field on each
  other kind of panel.

## Field `legend`

The field `legend` states the place of the legend. A legend names each series
in the colour of that series. The field takes one of three texts:

| text | the legend |
|---|---|
| `"box"` | A box in the top right corner of the plot. This text is the default. The section [What the panel draws](#what-the-panel-draws) states when the panel hides the box. |
| `"border"` | One line of text at the right end of the top border of the panel. |
| `"none"` | No legend. |

```toml
[[panel]]
title = "user+system"
kind = "timeseries"
unit = "percent"
stack_series = true
legend = "border"
grid = { x = 16, y = 0, w = 8, h = 7 }
```

The legend in the border holds an entry for each series. An entry is a mark
`■` in the colour of the series, the name of the series, and its newest value.
A panel of 46 cells in a dashboard that states `title_padding = "corners"`
draws this top border:

```
╭─╮user+system╭────╮■system   5% ■user  12%╭─╮
```

Each value takes 4 cells, the width of `100%`, so `5%` takes two spaces at its
left. The section [Width of each value](#width-of-each-value) states the rule.

These rules apply to the legend in the border:

- The value is the newest value of the series. It takes the number format of
  the panel, as the labels of the axis of values do. That format holds the
  unit, the decimal places, the scale, the short form, and the form in bits.
  The field `legend_decimals` changes the decimal places of the legend alone.
  The section [Whole numbers in the legend](#whole-numbers-in-the-legend)
  states the rule.
- A stacked chart names the top band first. A diverging chart names each series
  above the zero line first, and then each series below it.
- Each mark has the colour of its series. A chart of one series with a gradient
  gives its mark the colour of the gradient at the newest value.
- The legend never cuts the title. At least one cell of the border line stands
  between the title and the legend.
- The legend takes the padding of the title. The field `title_padding` of the
  dashboard states that padding. On a panel of 46 cells, the form `"none"`
  gives `╭user+system──────────■system   5% ■user  12%╮`, and the form
  `"corners"` gives the border above.
- A border that is too narrow for the values shows the names alone, as in
  `■system ■user`. A border that is too narrow for the names shows no legend.
  The legend measures each value at its planned width, so it shows the same
  form at each refresh.
  The legend never shows a part of its entries, and it never shows a mark with
  no name.
- A target can state shorter forms of its name, as
  `legend = ["system", "sys", "s"]`. A border that is too narrow takes the
  shorter forms before it drops the values. It then drops the values, and it
  takes the forms again from the longest. The section
  [Shorter names in the border](#shorter-names-in-the-border) shows each form.
- A panel that waits for an answer, that shows an error, or that has no data
  shows no legend.
- The legend covers no cell of the plot, so a chart of one series shows it too.
- Only a time series panel reads this field. The program rejects the field on
  each other kind of panel. A strip panel writes a header row above each chart
  in place of a legend.

### Shorter names in the border

Each target of a panel can state its name and shorter forms of that name, in
the field `legend` of the target. The page
[Legend patterns](../legend-patterns.md#shorter-names) states the rules of the
list. The panel `user+system` of the built-in dashboard of floc states these targets:

```toml
[[panel.target]]
source = "machine"
expr = "cpu.user"
legend = ["user", "usr", "u"]
[[panel.target]]
source = "machine"
expr = "cpu.system"
legend = ["system", "sys", "s"]
```

The legend takes the first form that fits, in this order:

1. each level of the names with the values;
2. each level of the names without the values;
3. no legend.

A level changes every name at once, so the legend of this panel never shows
`sys` beside `user`. The top border of that panel reads as follows, at each width of the panel, with the newest values 5% and 12% and the
padding `"corners"`:

| width of the panel | top border |
|---|---|
| 43 cells or more | `╭─╮user+system╭─╮■system   5% ■user  12%╭─╮` |
| 39 to 42 cells | `╭─╮user+system╭─╮■sys   5% ■usr  12%╭─╮` |
| 35 to 38 cells | `╭─╮user+system╭─╮■s   5% ■u  12%╭─╮` |
| 33 to 34 cells | `╭─╮user+system╭─╮■system ■user╭─╮` |
| 29 to 32 cells | `╭─╮user+system╭─╮■sys ■usr╭─╮` |
| 25 to 28 cells | `╭─╮user+system╭─╮■s ■u╭─╮` |
| 24 cells or fewer | `╭─╮user+system╭────────╮` |

Each row shows the border at the smallest width of its form. A wider panel puts
more cells of the line between the title and the legend. Each value takes 4
cells, so the table holds for each pair of values from `0%` to `100%`.

The panel `network` states `legend = ["in", "▼"]` and `legend = ["out", "▲"]`.
The triangle `▼` points down for the download, and `▲` points up for the
upload. A triangle takes one cell. On a panel of 24 cells, the top border
reads `╭─╮network╭─╮■in ■out╭─╮`. On a panel of 21 cells, it reads
`╭─╮network╭─╮■▼ ■▲╭─╮`.

The picture below shows the two panels at five widths. Each legend takes the
first form that fits its border.

![Five panels on a terminal of 79 columns. The top row holds the panel user+system with the legend ■sys  15% ■usr  14% and the panel network with the legend ■in   0/s ■out  50/s. The bottom row holds the panel user+system with the legend ■s ■u and a narrow panel network with the legend ■▼ ■▲. A wider panel network at its right shows the legend ■in ■out.](../../../media/short_names.gif)

### Width of each value

The panel plans the width of each value before the data arrives, and the width
never comes from the value now. The entries and the marks therefore never move
when a value changes, and the legend keeps one form at each refresh. All the
values of one legend take one width. The first rule of this list that applies
gives it:

1. **A known range.** The panel knows both ends of the range of its values. The
   width is then the width of the widest text that the format writes for a
   value of the range. That value can lie anywhere in the range.
2. **The format.** The width is the widest text that the format of the unit
   can write: 4 cells for `100%`, and 9 cells for `999.9Mi/s`. A panel that
   states `legend_decimals = 0` takes 7 cells for `999Ki/s`.

The panel knows the range of its values in these cases:

- The top is the field `max` of the panel, or else the largest value that the
  data source declares for a column.
- The bottom is the field `min` of the panel. The data source can also
  declare 0 as the smallest value, and a stacked chart starts at 0.
- A diverging chart starts each side at 0. Each side needs its end: the field
  `max`, or else the largest value that the data source declares for the
  series of that side.

The field `max_percentile` moves the top of the axis, and it does not change
the range of the values. A declared largest value still gives the range.

These examples show the widest text of a range:

| unit and form | range | widest text | cells |
|---|---|---|---|
| `percent` | 0 to 100 | `100%` | 4 |
| `bytes`, `short = true` | 0 to 16 Gi | `15.9Gi` or `99.9Mi` | 6 |
| `bytes/s`, `short = true` | 0 to 100 | `100/s` | 5 |
| `bytes/s`, `short = true` | no known range | `999.9Mi/s` | 9 |
| `bytes/s`, `short = true`, `legend_decimals = 0` | no known range | `999Ki/s` | 7 |

A value that is shorter than its width takes spaces at its left. A value that
is wider than its width shows the symbol `—`, because no panel cuts a number. A
value can be wider when it lies outside the known range, as `1234%` in a range
from 0 to 100 does. Before the first answer the panel shows `loading…` and no
legend, because the names and the declared limits arrive with the answer. The
first legend that the panel draws therefore already takes the width of its
range.

The field `label_width` states the width of the label column, and the legend
does not read it. The labels of an axis write three known numbers, as `16Gi`
does. A value of the same range can need more cells, as `15.9Gi` does. No
field states the width of a legend value.

### Whole numbers in the legend

The field `legend_decimals` states the number of decimal places of the values
in the legend in the border. The value `0` writes each value as a whole number
of at most three digits, with the letter of its scale. A rate that the legend
writes as `9.2Ki/s` without the field reads `9Ki/s` with it. A panel that
states no value writes the legend values in the format of the axis of values.

```toml
[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
legend = "border"
legend_decimals = 0
grid = { x = 16, y = 7, w = 8, h = 6 }
[[panel.target]]
source = "machine"
expr = "network.rx"
legend = ["in", "▼"]
[[panel.target]]
source = "machine"
expr = "network.tx"
legend = ["out", "▲"]
below = true
```

These rules apply to the field:

- The field changes the legend alone. The labels of the axis, the ends of an
  axis that follows a percentile, and every other panel text keep their form.
  The field `decimals` changes the labels of the axis too.
- The number never holds more than three digits. A number that rounds to 1000
  takes the next letter of the scale. The values 1000 Ki/s and 1023.9 Ki/s
  both read `1Mi/s`, on the IEC scale and on the SI scale.
- A value below 1 of the base unit reads `0/s`. A value that is not finite
  reads `—`.
- Each value takes the width of its widest text. A rate with no known range
  takes the 7 cells of `999Ki/s`, and not the 9 cells of `999.9Mi/s`. The
  legend of the panel `network` then shows the triangles and the values from
  37 cells. It shows the names and the values from 40 cells.
- The field needs `legend = "border"`, because only that legend shows values.
  Only a time series panel reads the field. The program rejects the field on
  each other panel, and on a panel with another legend.

The panel `network` of the built-in dashboard of floc states the field. The picture in
the section [Shorter names in the border](#shorter-names-in-the-border) shows
its legend beside the legend of a panel that states no field.

## Field `group_by`

The field `group_by` names a label of the series of the panel. Each value of
that label is one group. The panel draws one group at a time, and the person
chooses the group from a menu. ADR 0169 in `docs/contributor/adr` records the
rules.

```toml
[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
group_by = "interface"
grid = { x = 16, y = 7, w = 8, h = 6 }
[[panel.target]]
source = "machine"
expr = "network.rx"
legend = "in"
[[panel.target]]
source = "machine"
expr = "network.rx.interfaces"
legend = "in"
```

The panel above holds the sum of every interface, and one series for each
interface. The series of each interface carries the label `interface`.

These rules make the list of the groups:

- The groups are the values of the label in the answer of the panel. The list
  holds each value one time.
- The list comes in the order of the names. A run of digits counts as one
  number, so `eth2` comes before `eth10`.
- The list starts with the group `all`. That group draws each series that
  carries no value of the label. The sum above is such a series. When every
  series carries a value, the group `all` draws every series.
- A panel cannot remove the group `all`, and each panel starts at `all`. A
  panel at `all` therefore draws what it drew before the field.
- The panel adds no numbers. A sum comes from a target of its own, such as
  `network.rx`.
- A group that leaves the answer gives the next group in the order of the
  names. Past the last group, the panel draws `all`. The group that you chose
  returns when its value returns.

These rules show the group:

- The top border names the group after the title and a middle dot, as in
  `network · eth0`. A border that is too narrow for that form names the group
  alone, as in `eth0`. The group `all` keeps the title alone.
- The legend in the border follows the section [Field `legend`](#field-legend).
  The title wins over the legend. As the panel narrows, the legend drops its
  values, takes its shorter names, and leaves the border. The title then drops
  its padding, and it takes the name of the group alone.
- While the panel waits for an answer, or shows an error, the border names the
  group that you chose.
- A panel that states `max_percentile` keeps the end of its axis from one
  frame to the next. Another group starts that end from the first rule again,
  because its series can lie in another range.

These keys choose the group:

- Press `Tab` until the cyan border reaches the panel. Then press `Enter`. A
  menu of the groups opens over the panel. The cursor starts on the group that the panel
  draws.
- The up arrow and the down arrow move the cursor. `Enter` shows the group
  under the cursor. `Esc` closes the menu with no change.
- Every other key does nothing while the menu is open. `Ctrl+C` still stops
  the program.
- On the full screen, `Enter` opens the menu of the panel on the screen. The
  full screen draws the same group as the dashboard.

The page [The command line](../command-line.md) lists the keys. The page
[Show one network interface at a time](../../how-to/show-one-network-interface-at-a-time.md)
shows the menu.

Only a time series panel reads this field. The program rejects the field on
each other kind of panel, and it rejects a name that is empty. The field `by`
of a grid panel also names a label, and a grid draws every value at once.

## The point limit

The point limit of the panel is its width in cells, times the sub-cells across
one cell of the glyph. The width includes the border. A sub-cell is a part of a
cell that the glyph can fill alone. Braille and octant hold 2 sub-cells across
one cell. Half block, block, line, and heavy line hold 1. A panel of 80 cells
that draws with braille therefore asks for 160 points. A stacked chart asks for
the points of braille while the glyph is `line` or `heavy line`.

The page
[Why each panel asks for its own points](../../explanation/why-each-panel-asks-for-its-own-points.md)
explains the rule.

## Fields that the panel reads

| field | what the panel does with it |
|---|---|
| `unit` | The panel writes the labels of the axis of values in this unit. A panel that states no unit takes the unit of the first series. |
| `decimals` | The panel writes the labels of the axis of values with this number of decimal places. A panel that states no number takes the number of the first series. |
| `scale` | The panel writes the labels of the axis of values on this scale, when the labels hold a count of bytes. A panel that states no scale takes the scale of the first series, and then the IEC scale. |
| `short` | The panel writes the labels of the axis of values with no letter `B` when the value is `true`. A panel that states no value takes the form of the first series, and then the long form. |
| `bits` | The panel writes the labels of the axis of values in bits when the value is `true`. A panel that states no value takes the form of the first series, and then bytes. |
| `min` | The panel puts this value at the bottom of the axis of values. The value counts bits when the panel states `bits = true`. A diverging chart cannot state this field. |
| `max` | The panel puts this value at the top of the axis of values. The value counts bits when the panel states `bits = true`. A diverging chart puts this value at the end of each side. |
| `max_percentile` | The panel puts the top of the axis of values at 1.2 times this percentile of the values in the window. The top grows at once when the percentile passes it, and it shrinks when the percentile falls below half of it. The value is more than 0 and not more than 100. A panel cannot state this field and `max`. The section [Top at a percentile](#top-at-a-percentile) states the rule. |
| `value_labels` | The panel draws the labels of the axis of values at this side of their column. The value `"right"` ends each label at the axis. The value `"left"` starts each label at the left edge of the column. A panel that states no value uses `"right"`. |
| `label_width` | The panel gives the label column this count of cells, from 1 to 32. A label that is wider shows the symbol `—`. A panel that states no value plans the width from the range of its axis or from its unit. A chart with an `axis` other than `"full"` cannot state this field. The section [The label column](#the-label-column) states the rules. |
| `axis` | The panel draws the value axis in this form. The value `"full"` draws the column of labels and the line of the value axis. The values `"inside"` and `"inside right"` write the two ends of the range inside the plot. A panel that states no value uses `"full"`. This field does not set the time axis. The section [Axes inside the plot](#axes-inside-the-plot) states the rule. |
| `time_labels` | The panel draws the time axis in this form. The value `"below"` draws the labels below the line of that axis. The value `"in the line"` writes them into the line, and the plot takes the row below it. The value `"none"` draws no line and no label. The value `"inside"` writes the line and the labels over one row of the plot. A panel that states no value uses `"below"`, for every value of `axis`. The sections [Time labels in the line](#time-labels-in-the-line) and [Time axis inside the plot](#time-axis-inside-the-plot) state the rules. |
| `step` | The panel takes this width for one step of its grid of time. The value `"exact"` divides the window by the columns of dots of the plot. The value `"round"` takes a round time, such as 1 second. A panel that states no value uses `"exact"`. The section [Grid of time](#grid-of-time) states the rule. |
| `marker` | The panel draws its chart with this marker. A panel that states no value uses the marker of the dashboard. A stacked chart draws with braille in place of `line` and `heavy line`. The section [Field `marker`](#field-marker) states the rule. |
| `stack_series` | The value `true` draws each series on top of the sum of the series before it. A panel that states no value draws each series from the bottom of the axis. The section [Stacked chart](#stacked-chart) states the rules. |
| `legend` | The panel shows its legend in this place. The value `"box"` draws a box in the plot. The value `"border"` writes the legend in the top border of the panel. The value `"none"` draws no legend. A panel that states no value uses `"box"`. The section [Field `legend`](#field-legend) states the rules. |
| `legend_decimals` | The panel writes the values of its legend in the border with this number of decimal places. The value `0` writes a whole number of at most three digits. A panel that states no value writes them in the format of the axis of values. The section [Whole numbers in the legend](#whole-numbers-in-the-legend) states the rules. |
| `gradient` | The panel colours each cell of a chart of one series by the height of that cell. The section [Gradient](#gradient) states the rule. A panel that states no value draws the series in one colour. A diverging chart cannot state this field. |
| `group_by` | The panel draws one group of its series at a time: the series that carry one value of this label. The person chooses the group from a menu. A panel that states no value draws every series. The section [Field `group_by`](#field-group_by) states the rules. |
| `[[panel.target]]` | The panel draws the answer of each target. A target that states `below = true` draws its series below the zero line of a diverging chart. The section [Diverging chart](#diverging-chart) states the rule. |

The program rejects the field `reduce` on the panel, because a chart reduces no
column to one number. It also rejects a `[[panel.threshold]]` table on the panel,
because a chart colours no number by a threshold.

The field `align` of the dashboard also applies to this panel. The page
[The dashboard file](../dashboard-file.md#field-align) states that rule.

## Texts that the panel can draw

| text | condition |
|---|---|
| `loading…` | The data source has not answered yet. |
| the text of the error | The data source returned an error. |
| `no data` | No frame holds a value that the panel can draw. A frame that holds no time column is one example. |

The legend names each series. The page
[Legend patterns](../legend-patterns.md) states the rule of a name.

## The panel at a small size

- A panel under 3 cells wide or under 3 cells high draws nothing. The renderer,
  which is the part of thunderbox that draws the panels, drops it.
- A panel under 30 cells wide shows no legend box. A short panel also shows no
  legend box, because the box needs a quarter of the height of the chart or
  less.
- A short panel can state `legend = "border"`. The legend then stands in the
  top border, and it takes no row of the plot. A narrow border shows the
  shorter names that the targets state, the names alone, or no legend.
- Under the rule `align = "column"`, the column of the labels takes a third of
  the width inside the border, or less.
- A narrow panel of groups names its group alone in its top border, as in
  `eth0`.

## Pages that give the reason

- [The time range and the window](../../explanation/the-time-range-and-the-window.md)
  explains what a label of the axis of time states.
- [Architecture decision record 0036](../../../contributor/adr/0036-each-label-of-the-time-axis-states-its-distance-from-now.md)
  states why each label names its distance from the present moment.
- [Architecture decision record 0091](../../../contributor/adr/0091-a-held-window-labels-its-time-axis-with-clock-times.md)
  states why a held window labels its axis of time with clock times.
- [Architecture decision record 0137](../../../contributor/adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md)
  states why a dashboard can show its clock times in local time.
- [Architecture decision record 0039](../../../contributor/adr/0039-a-stack-of-charts-can-share-one-width.md)
  states why a stack of charts can share one width.
- [Architecture decision record 0140](../../../contributor/adr/0140-a-chart-can-stack-its-series.md)
  states the rules of a stacked chart, and the designs that the project
  rejected.
- [Architecture decision record 0157](../../../contributor/adr/0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md)
  states why the top of the axis can follow a percentile, and the designs that
  the project rejected.
- [Architecture decision record 0167](../../../contributor/adr/0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md)
  states why the top grows at once and shrinks late. It also holds the
  measurement of a real network rate, and the designs that the project
  rejected.
- [Architecture decision record 0159](../../../contributor/adr/0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md)
  states the rules of the legend in the top border, and the designs that the
  project rejected.
- [Architecture decision record 0165](../../../contributor/adr/0165-a-series-can-state-shorter-forms-of-its-legend-name.md)
  states the rules of the shorter names, and the designs that the project
  rejected.
- [Architecture decision record 0089](../../../contributor/adr/0089-the-labels-of-the-axis-of-values-stand-at-the-right.md)
  states why the labels of the axis of values stand at the right, and why a
  panel can choose the side.
- [Architecture decision record 0069](../../../contributor/adr/0069-a-chart-cuts-its-line-at-each-hole.md)
  states why the line stops at each hole.
- [Architecture decision record 0227](../../../contributor/adr/0227-a-hole-that-leaves-no-column-empty-draws-no-gap.md)
  states why a hole that leaves no column empty draws no gap.
- [Architecture decision record 0102](../../../contributor/adr/0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md)
  states why a gradient follows the height of a cell, and why it colours one
  series alone.
- [Architecture decision record 0109](../../../contributor/adr/0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md)
  states why a chart with few rows keeps the hot colours.
- [Architecture decision record 0216](../../../contributor/adr/0216-the-rows-of-a-chart-that-remain-go-to-the-hottest-colours.md)
  states why the rows that remain go to the hottest colours, and the cost of
  that rule.
- [Architecture decision record 0117](../../../contributor/adr/0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md)
  states why a chart of one row colours each character by its own value.
- [Architecture decision record 0158](../../../contributor/adr/0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md)
  states why a chart of one row with a gradient moves by whole cells.
- [Architecture decision record 0111](../../../contributor/adr/0111-a-chart-can-draw-some-series-below-a-zero-line.md)
  states why a diverging chart mirrors a series, and why each side has a scale
  of its own.
- [Architecture decision record 0123](../../../contributor/adr/0123-a-chart-can-draw-its-line-with-box-drawing-characters.md)
  states why the glyphs `line` and `heavy line` draw no fill, and why the later
  series wins a shared cell.
- [Architecture decision record 0210](../../../contributor/adr/0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md)
  states why a stacked chart draws with braille in place of those two glyphs.
- [Architecture decision record 0113](../../../contributor/adr/0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md)
  states why a chart puts each point on a grid of time.
