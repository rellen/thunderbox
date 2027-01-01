# The dashboard file

A dashboard file is a TOML file. It holds the title of the dashboard, its data
sources, its variables, and its panels. The program reads the whole file before
it opens the terminal.

The tutorial
[Write your first dashboard](../tutorials/write-your-first-dashboard.md) writes
a dashboard one step after another. This page lists each field.

## An example

```toml
title = "system"
refresh = "1s"

[time]
from = "now-5m"
to = "now"

[source.machine]
kind = "sysinfo"
history = "24h"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 0, w = 16, h = 8 }

[[panel.target]]
source = "machine"
expr = "cpu"

[[panel]]
title = "cpu now"
kind = "stat"
unit = "percent"
grid = { x = 16, y = 0, w = 8, h = 8 }

[[panel.threshold]]
value = 85.0
color = "critical"

[[panel.target]]
source = "machine"
expr = "cpu"
```

## Types of a value

| type | the TOML form | example |
|---|---|---|
| text | A string, which is text between two quotation marks. | `"cpu"` |
| whole number | An integer, which is a number with no decimal point. | `8` |
| number | A float or an integer. A float is a number with a decimal point. | `85.0` |
| true or false | A boolean, which holds `true` or `false`. | `true` |
| list of texts | An array of strings, between two square brackets. | `["web", "db"]` |
| duration | A text that holds a whole number and a unit. The page [Time ranges](time-ranges.md#form-of-a-duration) states the form. | `"5s"` |
| moment | A text that names a point in time. The page [Time ranges](time-ranges.md#form-of-a-moment) states the form. | `"now-5m"` |
| table | A TOML table. Its name stands between two square brackets, and its fields follow it. | `[time]` |
| inline table | A TOML table on one line, between two brace brackets. | `{ x = 0, y = 0, w = 8, h = 4 }` |
| array of tables | A TOML array of tables. Its name stands between two pairs of square brackets, and the file repeats it for each item. | `[[panel]]` |

The tables below hold a column `default`. That column holds the value that the
program takes when the file omits the field. The word `none` means that the
field has no default value. The word `required` means that the file must state
the field.

## Top level

| field | type | default | what it states |
|---|---|---|---|
| `title` | text | required | The name of the dashboard. The name must hold a character that is not a space. The title bar shows it in bold. |
| `refresh` | duration | none | The time between two sets of queries. The value must be more than 0. The duration cannot be larger than 9223372036854775807 milliseconds. The title bar shows the value in milliseconds, for example `refresh 1000 ms`. |
| `align` | text | `"none"` | The rule that gives one width to the charts of a stack. |
| `title_padding` | text or inline table | `"none"` | The padding on each side of the title of a panel. |
| `title_bar_line` | text or inline table | the form of `title_padding` | The line that goes through the title bar. |
| `marker` | text | `"braille"` | The marker that the charts draw with when the program starts. |
| `clock` | text | `"utc"` | The clock that writes each time of day of the dashboard. |
| `range_steps` | text or list of durations | `"default"` | The steps of the width that the keys `-` and `+` move the time range along. |
| `[time]` | table | the last 5 minutes | The time range that every panel shares. |
| `[source.NAME]` | table | none | One data source. The file holds one such table for each data source. |
| `[[variable]]` | array of tables | none | One variable. The page [Variables](variables.md) states its fields. |
| `[[panel]]` | array of tables | none | One panel, and its place on the grid. |

### Field `refresh`

- thunderbox starts a new set of queries each time the duration passes.
- thunderbox starts no new set of queries while a set of queries still waits
  for an answer.
- A set of queries comes each interval on average. A set that starts late does
  not delay the next set.
- A duration that is a whole count of seconds starts each set at a whole second
  of the clock of the machine. The durations `1s`, `5s`, and `1m` are examples.
  The moment is a whole multiple of the duration after the start of the year
  1970 in UTC. The duration `5s` therefore starts a set at the seconds 0, 5,
  10, and so on of each minute. The duration `1m` starts a set at the second 0
  of each minute.
- The first set of queries starts when the program starts. For such a
  duration, the next set starts at the first of those moments after that start.
- For such a duration, the time now of the title bar and the numbers change in
  one frame. A data source that needs more than 100 milliseconds for its answer
  changes the numbers in a later frame.
- For such a duration, a set of queries that an event starts does not move
  those moments. The key `r` and a new time range are such events. The set of
  the event starts at once, and the next set still starts at its whole second.
- A person can set the clock of the machine. After such a change, thunderbox
  starts one set of queries at most, and the next set comes no later than one
  duration after the change.
- A duration that is not a whole count of seconds counts from the start of the
  program. The durations `500ms` and `1500ms` are examples. A set of queries
  that an event starts restarts that clock, and the next set then comes one
  duration after that set.
- The program returns an error for a duration that is larger than
  9223372036854775807 milliseconds. It writes the error before it opens the
  terminal.
- The value must be more than 0, in every unit. The program rejects `"0s"`,
  `"0ms"`, and `"0m"`, and it writes an error that names the field `refresh`.
- thunderbox starts no set of queries at a regular interval for a dashboard
  that states no `refresh`. To stop the refresh on a clock, omit the field.
- For such a dashboard, thunderbox starts a set of queries when the program
  starts. It also starts one after an event, such as the key `r` or a new time
  range.
- The field sets the sets of queries and the panels that a set draws. It does
  not set how often a data source reads the machine. The data source `sysinfo`
  takes its samples on its own clock, and its option `collect` states the time
  between two samples. The default is 1 second, with a `refresh` or with none.
  A refresh of 2 seconds therefore draws two new samples of each series. The
  option `processes` states the time between two lists of the processes, and
  its default is 2 seconds. Each option also takes the text `"query"`, which
  takes a sample when a panel asks, at each refresh. The page
  [Sysinfo data source](data-sources/sysinfo.md#collector) states the rules.
- The built-in dashboard of floc states `refresh = "2s"`. Its data source of the kind
  `sysinfo` takes the defaults: a sample each second, and a list of the
  processes each 2 seconds. The title bar of that dashboard shows
  `refresh 2000 ms`.

A dashboard that states `refresh = "0s"` stops the program before it draws:

![The terminal holds the error of the dashboard zero-refresh.toml. The field refresh holds 0s, and the value must be more than 0.](../../media/zero_refresh.gif)

### Field `align`

The renderer is the part of thunderbox that draws the panels. The field `align`
states one rule of the renderer:

| value | what the renderer does |
|---|---|
| `"none"` | Each chart measures its own labels. |
| `"column"` | Every chart of a stack starts at the same cell. |

A stack is the set of panels that state the same `x` and the same `w`. The rule
applies to the panels of the kind `timeseries` alone. A chart gives a third of
its width or less to its labels.

The guide
[Show one moment at the same column of each chart](../how-to/start-each-chart-of-a-stack-at-the-same-cell.md)
uses this rule.

### Field `clock`

A dashboard writes a time of day in four places: the title bar, the status row,
the labels of a chart that shows a held range, and the time column of a table.
The field `clock` selects the clock of all four:

| value | the clock | the time now of the title bar |
|---|---|---|
| `"utc"` | Coordinated Universal Time (UTC), which is the time of day at longitude 0. | `14:03:22 UTC` |
| `"local"` | The local time of the machine that runs the program. | `01:03:22 +11:00` |

```toml
clock = "local"
```

- A local clock names itself by its offset from UTC. The offset `+11:00` states
  that the local time is 11 hours ahead of UTC. The offset `-03:30` states that
  the local time is 3 hours and 30 minutes behind UTC.
- The offset belongs to each moment. Daylight saving time is a rule that moves
  the clock of a place forward for the summer. A place with that rule holds two
  offsets in one year. A time of last summer therefore shows the offset of last
  summer.
- A change of the offset reaches the screen while the program runs. The program
  needs no restart.
- The program reads the time zone of the machine one time, when it first draws
  a local time. A time zone is the set of rules that gives a place its local
  time. The section
  [Time zone of a local clock](time-ranges.md#time-zone-of-a-local-clock) states
  where the program reads the zone.
- A dashboard that states no field `clock` shows UTC, and the program then
  reads no time zone.
- The labels of a chart that state a distance from the present moment, as
  `-5m`, do not change.

The pages [The command line](command-line.md) and [Time ranges](time-ranges.md)
state the form of each text.
[ADR 0137](../../contributor/adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md)
states the reason for each rule.

### Field `title_padding`

A panel that has a border draws its title in the top line of the border. The
field `title_padding` states what stands on each side of the title. The field
takes a name, or an inline table with the keys `left` and `right`:

| value | the top line of a panel with the title `cpu` |
|---|---|
| `"none"` | `╭cpu─────╮` |
| `"space"` | `╭ cpu ────╮` |
| `"corners"` | `╭─╮cpu╭───╮` |
| `"square"` | `╭─┐cpu┌───╮` |
| `{ left = "┤ ", right = " ├" }` | `╭─┤ cpu ├──╮` |

The value `"none"` is the default. A dashboard that states no field
`title_padding` draws the top line of the first row.

```toml
title_padding = "corners"
# or
title_padding = "square"
# or
title_padding = { left = "┤ ", right = " ├" }
```

- The field belongs to the top level of the file, beside `title` and
  `refresh`. It applies to every panel of the dashboard that has a border. No
  panel states it for itself.
- The value `"corners"` puts the top-right corner of the border before the
  title, and the top-left corner after the title. The border then steps round
  the title. These corners are round, as the corners of the panel are.
- The value `"square"` puts a square corner on each side of the title. The
  character before the title is `┐`, and the character after the title is `┌`.
  The corners of the panel stay round. The value follows each other rule of the
  value `"corners"`.
- Each built-in dashboard states `title_padding = "corners"`. The programs
  thunderbox and floc hold one built-in dashboard each.
  A dashboard file that you give to the program states its own value, and the
  value is `"none"` when the file states none.
- A table needs both keys. Each key holds 1 to 4 characters, and it holds no
  control character. A control character is a character that draws no cell,
  such as a tab.
- A text that you state keeps one cell of the border line before it. The cell
  stands between the corner of the panel and the text. A left text that starts
  with a space keeps no such cell.
- A space takes the style of the title. Each other padding character takes the
  style of the border. The border of the selected panel is cyan, so the
  padding of that panel is cyan.
- The panel measures the width in cells. When the title with its padding does
  not fit in the top line, the panel draws the title with no padding. A title
  that still does not fit is cut at the right corner.
- A title that is empty takes no padding.
- A row panel has no border. The padding does not reach a row panel.

The guide
[Put a space or a corner beside each panel title](../how-to/put-a-space-or-a-corner-beside-each-panel-title.md)
uses this field.

### Field `title_bar_line`

The title bar is the first row of the screen. The field `title_bar_line` states
the line that goes through that row, to separate each text of the bar from the
next text.
The field takes a name, or an inline table with the keys `left` and `right`. This
table shows the row `thunderbox`, `now-2m to now`, and the time now for each
value:

| value | the title bar |
|---|---|
| `"none"` | `thunderbox  now-2m to now          14:03:22 UTC` |
| `"space"` | `─ thunderbox ─ now-2m to now ────── 14:03:22 UTC ─` |
| `"corners"` | `─╮thunderbox╭─╮now-2m to now╭──────╮14:03:22 UTC╭─` |
| `"square"` | `─┐thunderbox┌─┐now-2m to now┌──────┐14:03:22 UTC┌─` |
| `"tees"` | `─┤thunderbox├─┤now-2m to now├──────┤14:03:22 UTC├─` |
| `"vertical"` | `thunderbox │ now-2m to now          │ 14:03:22 UTC` |
| `{ left = "┤ ", right = " ├" }` | `─┤ thunderbox ├─┤ now-2m to now ├───┤ 14:03:22 UTC ├─` |

A dashboard that states no field `title_bar_line` takes the form of its field
`title_padding`. The value `"none"` of `title_padding` gives `"none"`, the value
`"space"` gives `"space"`, the value `"corners"` gives `"corners"`, and the
value `"square"` gives `"square"`. A table gives the same two texts. A
dashboard that states neither field therefore draws no line.

```toml
title_bar_line = "corners"
# or
title_bar_line = "vertical"
# or
title_bar_line = { left = "┤ ", right = " ├" }
```

- The field belongs to the top level of the file, beside `title_padding`. A
  stated value wins over the value that `title_padding` gives. The line
  `title_bar_line = "none"` keeps a plain bar above panels with padded titles.
- Each value except `"none"` and `"vertical"` draws a line of the character `─`.
  Call the text before a text of the bar `L`, and call the text after it `R`.
  The value `"space"` makes both of them one space. The values `"corners"`,
  `"square"`, and `"tees"` make them `╮` and `╭`, `┐` and `┌`, and `┤` and `├`.
  A table makes them its own two texts.
- The row of such a value starts with one `─`. Each text at the left stands as
  `L text R`, and one `─` stands between two of them. A run of `─` fills the
  room before the time now, and the run holds one `─` or more. The time now
  stands as `L time R`, and one `─` ends the row.
- A row that holds no text at the left is a run of `─`, then `L time R`, then one
  `─`.
- The value `"vertical"` draws the character `│`. A space, the line, and a space
  stand between two texts at the left. Spaces fill the room after the last text,
  and one space or more stands there. The line and one space stand before the
  time now. A row that holds no text at the left draws no line.
- A table needs both keys. Each key holds 1 to 4 characters, and it holds no
  control character.
- Each character of the line takes the style of the border of a panel. The title
  keeps its bold style. Each other text takes no style.
- A row that draws a line needs more cells than a row that draws none. A row
  with three texts at the left needs 7 cells more for the form `"corners"`, and
  it needs 3 cells more for the form `"vertical"`. A text then leaves the row
  sooner, in the order that the page [The command line](command-line.md#title-bar)
  states.
- A terminal can be too narrow for the time now with its line. The row then
  shows the time now with no line. A terminal that is too narrow for that shows
  an empty row.
- Each built-in dashboard states no `title_bar_line`, so its title bar draws the
  form `"corners"`.

The guide
[Put a space or a corner beside each panel title](../how-to/put-a-space-or-a-corner-beside-each-panel-title.md#draw-a-line-through-the-title-bar)
uses this field.

### Field `marker`

The field `marker` states the marker that the charts of the dashboard draw with
when the program starts. A marker is the set of characters that a chart draws
its points with. The field takes one of six texts:

| text | what it draws | the font |
|---|---|---|
| `"braille"` | Braille characters. Each cell holds 2 parts across and 4 parts down. | Most fonts hold these characters. |
| `"octant"` | Octant characters. Each cell holds 2 parts across and 4 parts down, and no gap separates one cell from the next. | The font must hold the characters of Unicode 16. |
| `"half block"` | Half block characters. Each cell holds 1 part across and 2 parts down. | Every font holds these characters. |
| `"block"` | Full block characters. Each cell holds 1 part. | Every font holds these characters, and a plain terminal can show them. |
| `"line"` | A line of the arc characters `─ │ ╭ ╮ ╯ ╰`, and no fill. | Most fonts hold these characters. |
| `"heavy line"` | A line of the heavy characters `━ ┃ ┏ ┓ ┛ ┗`, and no fill. | Most fonts hold these characters. |

```toml
marker = "heavy line"
```

- The text is exact. The program rejects each other text, and its message
  names the six texts.
- The field belongs to the top level of the file, and a time series panel
  can state the same field. A panel that states a marker always draws with
  that marker. A panel that states no marker draws with the marker of the
  dashboard. The page [Time series panel](panels/timeseries.md#field-marker)
  states the field of a panel.
- The key `m` changes the marker of the dashboard to the next marker in the
  order of the table. It changes each chart that states no marker, and the
  small chart of each stat panel and of each grid panel. It does not change a
  panel that states a marker.
- A small chart draws no line. The section
  [Bars of a small chart](#bars-of-a-small-chart) states what it draws.
- A stacked chart draws with braille while the marker is `"line"` or
  `"heavy line"`. The program accepts the two texts at the top level of each
  dashboard. The section
  [Stacked chart](panels/timeseries.md#stacked-chart) states the reason.
- A dashboard that states no `marker` starts with braille.
- The marker decides how many points a panel asks for. A panel with a marker of
  1 part across asks for half the points of a braille panel of the same width.
- The page [Change the glyph of a chart](../how-to/change-the-glyph-of-a-chart.md)
  shows the use of the field.

#### Bars of a small chart

A small chart is the chart of a stat panel or of a grid panel. The chart of a
grid panel is one row high, and three markers draw bars in it:

| marker | bars, from the smallest number to the largest number |
|---|---|
| `"block"` | `▄` and `█` |
| `"line"` and `"heavy line"` | `▁`, `▂`, `▃`, `▄`, `▅`, `▆`, `▇`, and `█` |

- The other markers draw dots or half blocks in the chart of a grid panel.
- The chart of a stat panel always draws bars. The marker `"block"` gives it the
  two bars of the table, and each other marker gives it the eight bars.
- Each number draws a bar, and the smallest number draws the first bar of its row
  of the table. A cell with no bar therefore holds no data.
- A light shade, `░`, stands in the place of a hole in the data.
- A font can lack some of the eight bars. Every font holds the two bars of the
  marker `"block"`.

![A grid panel at the left draws three small charts, and a stat panel at the right draws one number above a small chart. The charts first draw with the marker block, so each cell of the grid holds a half block or a full block. The key m then selects the marker line, and the same charts draw with eight heights of bars. The smallest number of each chart still draws a bar.](../../media/small_bars.gif)

### Field `range_steps`

The key `-` makes the time range wider, and the keys `+` and `=` make it
narrower. Each key moves the width to the next step. The field `range_steps`
chooses the steps. The field takes one of three values:

| value | the steps |
|---|---|
| `"default"` | 18 widths from 1 minute to 7 days. A file with no field takes these steps. |
| `"powers_of_two"` | 1 minute, and each step two times the step before it, up to the last such width that is not wider than 3650 days. |
| a list of durations | The widths that the list states. |

```toml
range_steps = "default"
range_steps = "powers_of_two"
range_steps = ["1m", "5m", "1h", "1d"]
```

- Each duration of a list has the form of a duration of the table `[time]`.
  The page [Time ranges](time-ranges.md#form-of-a-duration) states the form.
- A list must hold one width or more.
- Each width must be 1 second or more, and 3650 days or less.
- The list must go from the narrowest width to the widest width. The program
  does not put the list in order. It returns an error, so that a list states
  each step in the order that the keys reach it.
- A width must appear one time only. The texts `"60m"` and `"1h"` state the
  same width.
- A name is exact. The program rejects each other name, and its message names
  the two names.
- The program writes a list again with each width in the largest unit that
  divides it exactly. A list that holds `"60m"` therefore writes `"1h"`. A
  file that states `"default"` writes `"default"`, and a file with no field
  writes no field.
- The field belongs to the top level. A program has no option and no variable
  of the environment for it.
- The page [Time ranges](time-ranges.md#steps-of-the-width) lists the steps of
  each value. It also states how each key moves along the steps, and what each
  key does past the ends.

The guide
[Choose the steps of the keys - and +](../how-to/choose-the-steps-of-the-keys-minus-and-plus.md)
uses this field.

### Table `[time]`

| field | type | default | what it states |
|---|---|---|---|
| `from` | moment | `"now-5m"` | The start of the time range. |
| `to` | moment | `"now"` | The end of the time range. |

The program ignores any other field of this table. The page
[Time ranges](time-ranges.md) states the form of a moment.

An offset of a moment holds a whole number and a unit. The duration of that
offset cannot be larger than 9223372036854775807 milliseconds.

The width of the time range must keep two limits:

- The width cannot be smaller than 1 second.
- The width cannot be larger than 3650 days.

The program returns an error for a file that does not keep a limit. It writes
the error before it opens the terminal. The section
[Second step](#second-step-dashboardvalidate) holds the texts of these errors.
The page [Time ranges](time-ranges.md#limits-of-the-width) states each limit.

### Table `[source.NAME]`

`NAME` is the name of the data source. A target and a variable refer to the data
source by this name.

| field | type | default | what it states |
|---|---|---|---|
| `kind` | text | required | The kind of the data source: `sysinfo`, `prometheus`, or `testdata`. |
| `url` | text | none | The address of the server. Only the data source `prometheus` reads this field. |
| any other field | any type | none | An option of the data source. Each data source reads its own options. |

- The program makes each data source before it opens the terminal.
- A data source returns an error for an option that it does not know.
- The data sources `sysinfo` and `testdata` ignore the field `url`.
- The data source `sysinfo` reads the options `history`, `collect`, `processes`,
  and `store`. The option `history` states how long the data source keeps each
  sample. The option `collect` states when it takes a sample of the machine, and
  the option `processes` states when it takes a list of the processes. Each of
  these two takes a duration, which is a clock apart from the field `refresh`. It
  also takes the text `"query"`, which takes a sample when a panel asks. The
  option `store` states whether the program saves the samples to a file.

The page of each kind lists its options:

- [Sysinfo data source](data-sources/sysinfo.md#options)
- [Prometheus data source](data-sources/prometheus.md#fields-and-the-options)
- [Testdata data source](data-sources/testdata.md#options)

### Table `[[panel]]`

The column "the kinds that read it" names each kind of panel that reads the
field.

#### Fields of each panel

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `title` | text | required | every kind | The name that the border of the panel shows. A row panel shows the name in its line. |
| `kind` | text | required | every kind | The kind of the panel. The page [The panels](panels/README.md) lists each kind. |
| `grid` | inline table | required | every kind | The place of the panel on the grid. |
| `[[panel.target]]` | array of tables | none | every kind except `row` | One query of the panel. |

#### Fields of the numbers

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `unit` | text | none | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The unit of each value. The value must be `percent`, `bytes`, `bytes/s`, `seconds`, `celsius`, or `duration`. The page [Numbers and units](numbers-and-units.md) states the rule of each unit. |
| `decimals` | whole number from 0 to 255 | none | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The number of decimal places. |
| `scale` | `"iec"` or `"si"` | `"iec"` | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The scale that writes a count of bytes. The IEC scale counts in steps of 1024, with the letters `Ki`, `Mi`, and `Gi`. The SI scale counts in steps of 1000, with the letters `K`, `M`, and `G`. |
| `short` | true or false | `false` | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The form of a count of bytes. The value `true` leaves out the letter `B`, so the text `1.5Ki` replaces `1.5KiB`. |
| `bits` | true or false | `false` | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The unit of a count of bytes. The value `true` writes the count in bits. The column stays in bytes, and the panel multiplies each number by 8, so the text `95.4Mibit/s` replaces `11.9MiB/s`. The fields `min` and `max`, and the thresholds of the panel, then count bits. |
| `min` | number | none | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The smallest value of the axis, of the small chart, or of the meter. It is also the lower end of the range of a gradient, and a table panel and a top panel read it for that range alone. The program rejects it on a table panel or a top panel that states no gradient. The value counts bits when the panel states `bits = true`. |
| `max` | number | none | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The largest value of the axis, of the small chart, or of the meter. It is also the upper end of the range of a gradient, and a table panel and a top panel read it for that range alone. The program rejects it on a table panel or a top panel that states no gradient. The value counts bits when the panel states `bits = true`. |
| `reduce` | text | `"last"` | `stat`, `gauge`, `bargauge` | The step that reduces a column of numbers to one number. |

#### Fields of the colours

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `gradient` | true or false, or a table | `false` | `timeseries`, `stat`, `gauge`, `bargauge`, `table`, `top`, `strip` | The gradient that colours a chart of one series by the height of each cell, or a number by its value. The value `true` gives the default gradient. The section [Field `gradient`](#field-gradient) lists the keys of the table. |
| `unit_color` | true or false | `false` | `stat`, `gauge`, `bargauge`, `table`, `top` | The value `true` gives the unit of each number the colour of the number. The value `false` draws the unit in the colour of plain text, and only the digits take the colour. A gauge ignores the value where its number stands on the filled part of the bar, because that number takes a dark or a light colour. The page [Numbers and units](numbers-and-units.md#colour-of-the-unit) states the rule. |
| `[[panel.threshold]]` | array of tables | none | `stat`, `gauge`, `bargauge`, `table`, `top` | One bound, and the colour of a value that reaches it. The bound counts bits when the panel states `bits = true`. Such a panel states a threshold or a gradient, and not both. The program rejects the table on a panel of the kind `timeseries`, `strip`, or `row`. |

#### Fields of a chart

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `axis` | `"full"`, `"inside"`, or `"inside right"` | `"full"` | `timeseries`, `strip` | The form of the value axis of the chart. The value `"full"` draws a column of value labels and a line of the value axis. The other values draw no such column and no such line, and they write the two ends of the range inside the plot. This field does not set the time axis. The field `time_labels` sets it. The old text `"inside with time"` still loads, as an old name for `"inside"`. The page [Time series panel](panels/timeseries.md#axes-inside-the-plot) states the rule. |
| `value_labels` | `"left"` or `"right"` | `"right"` | `timeseries`, `strip` | The side of the label column where the labels of the axis of values stand. The value `"right"` ends each label at the axis. The value `"left"` starts each label at the left edge of the column. |
| `label_width` | whole number from 1 to 32 | none | `timeseries`, `strip` | The width of the label column of the chart, as a count of cells. A label that is wider shows the symbol `—` in place of its number. A panel that states no width plans it before the data arrives: from the range of the axis when both ends are known, or else from the widest label of the unit. A strip panel gives the width to each of its charts, and a chart cannot state the field. The page [Time series panel](panels/timeseries.md#the-label-column) states the rules. |
| `time_labels` | `"below"`, `"in the line"`, `"none"`, or `"inside"` | `"below"` | `timeseries`, `strip` | The time axis of the chart. The value `"below"` draws the labels in a row below the line of that axis. The value `"in the line"` writes them into the line, and the plot takes the row below it. The value `"none"` draws no line and no label of the time axis, and the plot takes those rows. The value `"inside"` gives those rows to the plot, and it writes the line and the labels over one row of the plot: the zero line of a diverging chart, or the last row of each other chart. The default is `"below"` for every value of `axis`, so a panel that states `axis = "inside"` and no `time_labels` draws a time axis. The page [Time series panel](panels/timeseries.md#time-labels-in-the-line) states the rule. |
| `step` | `"exact"` or `"round"` | `"exact"` | `timeseries`, `strip` | The width of one step of the grid of time of the chart. The value `"exact"` divides the window by the columns of dots of the plot, so the plot shows the window. The value `"round"` takes a round time, such as 1 second, so the chart moves by the same count of columns on each refresh. The plot shows a little more than the window, and the program asks the data source for that time. The page [Time series panel](panels/timeseries.md#grid-of-time) states the rule. |
| `max_percentile` | number more than 0 and not more than 100 | none | `timeseries`, `strip` | The percentile of the values in the window that sets the top of the axis of values. The value `90` puts the top at 1.2 times the 90th percentile in the first frame, in place of the round number above the largest value. The top then grows at once when the percentile passes it, and it shrinks when the percentile falls below half of it. A value above the top draws at the top, and the top cell of its column takes another colour. The value `100` gives the axis of a panel that states no field. The page [Time series panel](panels/timeseries.md#top-at-a-percentile) states the rules. |
| `marker` | text | the marker of the dashboard | `timeseries`, `strip` | The marker that this chart draws with. The texts are the six texts of the field `marker` of the top level. A chart that states a marker always draws with it, and the key `m` does not change it. A chart that stacks its series draws with braille in place of `"line"` and `"heavy line"`. The page [Time series panel](panels/timeseries.md#field-marker) states the rule. |
| `stack_series` | true or false | `false` | `timeseries`, `strip` | The value `true` draws each series on top of the sum of the series before it. The first target lies at the bottom, and the upper edge of the last band is the sum of all the series. Each series shows as a band of its own colour, and the axis of values starts at 0. The page [Time series panel](panels/timeseries.md#stacked-chart) states the rules, and the guide [Stack the series of a chart](../how-to/stack-the-series-of-a-chart.md) shows an example. |
| `legend` | `"box"`, `"border"`, or `"none"` | `"box"` | `timeseries` | The place of the legend of the chart. The value `"box"` draws a box in a corner of the plot. The value `"border"` writes the legend in the top border of the panel, at the right end, with the name and the newest value of each series. The value `"none"` draws no legend. The page [Time series panel](panels/timeseries.md#field-legend) states the rules. |
| `legend_decimals` | whole number from 0 to 255 | none | `timeseries` | The number of decimal places of the values in the legend in the border. The value `0` writes each value as a whole number of at most three digits, as `9Ki/s` or `1Mi/s`. The field changes the legend alone, and a panel that states no value writes the legend values in the format of the axis of values. The field needs `legend = "border"`. The page [Time series panel](panels/timeseries.md#whole-numbers-in-the-legend) states the rules. |
| `group_by` | text | none | `timeseries` | The name of the label that splits the series of the chart into groups. The chart draws one group at a time, and the person chooses the group from a menu with the key `Enter`. The first group is `all`, which draws each series that carries no value of the label. The name must not be empty. The page [Time series panel](panels/timeseries.md#field-group_by) states the rules. |

#### Fields of a gauge panel and a bar gauge panel

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `range_row` | true or false | `true` | `gauge` | The value `false` draws no range row below the bar of each meter, and the bar takes that row. The value `true` draws the smallest value of the range at the left of that row and the largest value at the right. The page [Gauge panel](panels/gauge.md#range-row) states the rule. |
| `bar` | `"full"`, `"half"`, `"third"`, or `"line"` | `"full"` | `bargauge` | The height of each bar. The value `"full"` fills the whole height of the row, and a bar ends on one eighth of a cell. The other values draw a bar in the middle of the row, and a bar ends on one half of a cell. The value `"half"` is half the height of the row, the value `"third"` is one third, and the value `"line"` is a heavy line. The value `"half"` needs a font that knows Unicode 16, and the value `"third"` needs Unicode 13. |

#### Fields of a table panel and a top panel

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `sort` | text | none | `top` | The header of the column that puts the rows in order. A column of numbers puts its largest number first, and a column of text puts its text in the order from A to Z. |
| `sortable` | array of text | every column | `table`, `top` | The headers of the columns that the keys `,` and `.` select. An empty list turns the keys off. |
| `lift` | inline table with the numbers `high` and `low` | `{ high = 30, low = 10 }` | `top` | The two limits of the lift of the lazy order. A column that states the hint `lift_by`, such as the column `lazy` of the query `processes`, moves its busy rows up to the top. A limit that the table does not state takes the value of the default. The page [Top panel](panels/top.md#lift-of-the-lazy-order) states the rule. |
| `threshold_columns` | list of headers | `[]` | `top` | More columns that take the thresholds of the panel, by the text of their headers, as in `threshold_columns = ["cpu"]`. The column of the field `sort` always takes them. A name that no header shows has no effect. The page [Top panel](panels/top.md#configuration-of-the-columns) states the rule. |
| `left` | array of text | empty | `table`, `top` | The headers of the columns that stand at the left. Each name is the text that the header of a column shows. |
| `widths` | table of whole numbers | empty | `table`, `top` | The number of cells of each named column. Each key is the text that the header of a column shows. Each value is 1 or more. The columns that state no width share the rest of the panel in the ratio of their weights. The section [Width of the columns](panels/table.md#width-of-the-columns) states the rule. |
| `ranges` | table of arrays of two numbers | empty | `table`, `top`, with a gradient | The range of the gradient for each named column, as in `ranges = { cpu = [0, 100], MemB = [0, 4000000000] }`. Each key is the text that the header of a column shows, and a name that no header shows has no effect. Each value holds the low end and the high end of the range. The entry wins over `min` and `max` for its column. The numbers count bits when the panel states `bits = true`. The pages [Table panel](panels/table.md#range-of-each-column) and [Top panel](panels/top.md#range-of-the-gradient) state the rules. |

#### Fields of a grid panel

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `by` | text | required for `grid` | `grid` | The name of the label that makes the cells of a grid panel. The panel makes one cell for each value of that label. The name must not be empty. |
| `[[panel.part]]` | array of tables | required for `grid` | `grid` | One part of a cell of a grid panel. The parts stand in the cell in the order of the list. |
| `order` | `"rows"` or `"columns"` | `"rows"` | `grid` | The order in which the cells fill the panel. The value `"rows"` fills a row before it starts the next row. The value `"columns"` fills a column from the top before it starts the next column, and it balances the columns when every cell fits. |
| `columns` | whole number from 1 to 65535, or a table | none | `grid` | The limits of the count of columns of a grid panel. A number states an exact count. A table states `min`, `max`, or both, as in `columns = { min = 1, max = 4 }`. The panel takes the fewest columns that show every cell, inside the limits. The section [Limits of a grid](#limits-of-a-grid) lists the rules. |
| `rows` | whole number from 1 to 65535, or a table | none | `grid` | The limits of the count of rows of a grid panel. The field takes the same forms as `columns`. The panel uses the rows of its area, and not more rows than the largest count. |
| `border` | table of true or false keys | none | `grid` | The lines between the cells of a grid panel, a frame round the grid, and a box round each cell. The table holds the keys `columns`, `rows`, `join`, `outer`, and `cells`. A key that the table omits is false. The section [Border of a grid](#border-of-a-grid) lists the keys and the rules. |

#### Fields of a strip panel and a row panel

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `[[panel.chart]]` | array of tables | required for `strip` | `strip` | One chart of a strip panel. The charts stand in the panel in the order of the list, from the top. The section [Table `[[panel.chart]]`](#table-panelchart) lists its fields. |
| `empty_chart` | `"stays"` or `"leaves"` | `"stays"` | `strip` | What a chart with no series does. The value `"stays"` keeps the rows of the chart, and the chart writes `no data` in its plot. The value `"leaves"` gives the rows of the chart to the other charts. The page [Strip panel](panels/strip.md#chart-with-no-series) states the rule. |
| `collapsed` | true or false | `false` | `row` | The state that a row panel starts in. |

#### Rules of the fields

These rules apply to the fields of a panel:

- A data source can attach a unit, decimal places, a scale, a short form, a
  form in bits, a range, and thresholds to a column. The field of the panel
  replaces the value of the column for each of these.
- Only a count of bytes reads `scale`, `short`, and `bits`. A count of bytes is
  the unit `bytes` or the unit `bytes/s`. The page [Numbers and units](numbers-and-units.md)
  states the rule.
- The program matches the field `unit` against the six names exactly. The
  name `Percent` is a fault, and so is an empty name.
- A top panel applies `unit`, `decimals`, and the thresholds to one column
  alone. That column is the column that `sort` names. A panel that states no
  `sort` field takes its first column of numbers that is not an identifier. A key
  of the sort moves the order to another column, and the settings do not move. The panel
  applies `scale`, `short`, and `bits` to every column.
- A top panel applies its gradient to the column that `sort` names, and to
  each column that `ranges` names. A key of the sort moves no colour. Each
  such column takes the range of its entry of `ranges`. The fields `min` and
  `max` give the range of the column of `sort` alone.
- A table panel gives each column the range of its entry of `ranges`, and each
  other column the range of `min` and `max`.
- A panel that states `bits = true` states `min`, `max`, and its thresholds in
  bits. A range or a threshold that a data source attaches to a column stays
  in bytes.
- A data source can attach a width to a column. The field `widths` of the panel
  replaces that width for each column that it names.
- The program rejects most fields on a panel of a kind that does not read them.
  The section
  [Fields that the kind does not read](#fields-that-the-kind-does-not-read) gives
  each such field and its error. A field that the section does not name has no
  effect on such a panel.
- A time series panel whose target states `below = true` draws a diverging
  chart. Such a panel cannot state `min`, and it cannot state a gradient.
- A time series panel that states `stack_series = true` draws a stacked chart.
  Such a panel cannot hold a target that states `below = true`, and it cannot
  state a gradient. It cannot state the marker `"line"` or `"heavy line"`,
  because a stacked chart draws with braille in place of those two markers.
- A strip panel cannot state the marker `"line"` or `"heavy line"` when each of
  its charts stacks its series. A strip panel with one chart that does not stack
  can state it, and that chart draws the line.
- A time series panel cannot state both `max` and `max_percentile`, because
  each of the two sets the top of the axis. A chart of a strip panel cannot
  have both.
- A panel of the kind `stat`, `gauge`, `bargauge`, `table`, or `top` states a
  gradient or a threshold, and not both. One of the two decides the colour of
  a number.
- The program rejects `[[panel.threshold]]` on a time series panel, on a strip
  panel, and on a row panel. Such a panel colours no number by a threshold. A
  chart takes the colour of its series, or of its gradient. A row panel or a
  grid panel that states a gradient and a threshold returns the error of the
  gradient.
- A strip panel reads `unit`, `decimals`, `scale`, `short`, `bits`, `min`,
  `max`, `max_percentile`, `gradient`, and `stack_series` as the defaults of
  its charts. A chart that leaves out such a field takes the field of the
  panel. The program checks
  `scale`, `short`, and `bits` against the unit of each chart that states them,
  and not against the unit of the panel.
- A grid panel reads `unit`, `decimals`, `scale`, `short`, `bits`, `min`, `max`,
  the thresholds, the gradient, and `unit_color` in its parts. The program rejects `unit`, `decimals`,
  `scale`, `short`, `bits`, `min`, `max`, `reduce`, `gradient`, and
  `[[panel.threshold]]` on the grid panel itself.
- The program rejects a `min` that is not smaller than the `max` of the same
  panel, on every kind of panel.
- Each `min` and each `max` of a panel, a part, or a chart must be a finite
  number, so the program rejects `inf` and `nan`.
- The program rejects `unit`, `decimals`, `scale`, `short`, `bits`, `min`, and
  `max` on a row panel, because a row panel shows no data. This check comes
  before each other check of the fields of the panel. A row panel that states
  a `min` above its `max` therefore returns the error of the field `min`.
- The program rejects `reduce` on a panel of the kind `timeseries`, `strip`,
  `table`, `top`, or `row`. Such a panel reduces no column to one number. The
  step `last` counts, although it is the default step. This check comes before
  each other check of the fields of the panel, except the check of a row panel
  above.

A dashboard that states a threshold on a time series panel stops the program
before it draws:

![The terminal holds the error of the dashboard threshold-chart.toml. The panel cpu states the field threshold, and only a panel of the kind stat, gauge, bargauge, table, or top reads that field.](../../media/threshold_chart.gif)

A dashboard that states the field `reduce` on a time series panel stops the
program in the same way:

![The terminal holds the error of the dashboard reduce-chart.toml. The panel cpu states the field reduce, and only a panel of the kind stat, gauge, or bargauge reads that field.](../../media/reduce_chart.gif)

A dashboard that states the field `unit` on a row panel stops the program too:

![The terminal holds the error of the dashboard row-unit.toml. The row panel details states the field unit. Only a panel of the kind timeseries, stat, gauge, bargauge, table, top, or strip reads that field.](../../media/row_unit.gif)

The page for each kind states how the panel reads each field.

#### Field `grid`

| field | type | default | what it states |
|---|---|---|---|
| `x` | whole number | required | The distance from the left edge of the grid, in grid columns. |
| `y` | whole number | required | The distance from the top of the grid, in rows of the grid. |
| `w` | whole number | required | The width, in grid columns. The value must be 1 or more. |
| `h` | whole number | required | The height, in rows of the grid. The value must be 1 or more. |

- Each value is a whole number from 0 to 65535.
- The grid is 24 columns wide. The sum of `x` and `w` must be 24 or less.
- The renderer scales the 24 columns onto the width of the terminal.
- The panel that reaches furthest down sets the number of rows of the grid. The
  renderer scales those rows onto the lines of the terminal that hold the
  panels.
- A row panel takes one line of the terminal, whatever the height of the
  terminal. The renderer scales the other rows onto the lines that remain.
- The program does not check whether two panels overlap.

#### Field `gradient`

The field accepts `true`, `false`, or a table. The value `true` equals a table
that states no key. The value `false` equals a panel that states no field.

The example below is a part of a dashboard file, and it does not load alone.

```toml
[[panel]]
title = "cpu"
kind = "timeseries"
grid = { x = 0, y = 0, w = 16, h = 8 }

[panel.gradient]
colors = ["green", "yellow", "red"]
levels = [60, 85]
blend = true
```

Write the table `[panel.gradient]` after the plain fields of its panel. TOML
gives each line below the name of a table to that table.

| key | type | default | what it states |
|---|---|---|---|
| `colors` | list of texts | `["green", "yellow", "red"]` | The colours, from the colour of a low value to the colour of a high value. The list holds 2 colours or more. |
| `levels` | list of numbers | empty | The values where one colour ends and the next colour starts, in the unit of the axis of values or of the number. A panel that shows bits states its levels in bits. The list holds one level less than `colors`, and each level is larger than the level before it. An empty list divides the range into equal parts. A chart of steps then gives each colour the same count of rows, and the rows that remain go to the hottest colours. |
| `blend` | true or false | `false` | The value `true` mixes each colour into the next colour. The value `false` draws each part of the range in one colour. |

A colour is one of these texts:

- one of the 16 names `black`, `red`, `green`, `yellow`, `blue`, `magenta`,
  `cyan`, `gray`, `darkgray`, `lightred`, `lightgreen`, `lightyellow`,
  `lightblue`, `lightmagenta`, `lightcyan`, and `white`;
- a 24-bit colour in the form `#rrggbb`, which is the sign `#` and six
  hexadecimal digits. The text `#ff8800` is an example.

The match of a name is exact, so `Green` is a fault. The program also rejects
a key of the table that it does not know.

The gradient divides a range of values:

- A time series panel colours its chart. The range is the axis of values. The
  page [Time series panel](panels/timeseries.md#gradient) states how the chart
  uses each key. A chart that states no level can look hotter than its values,
  because the rows that remain go to the hottest colours. With 7 rows and five
  colours, the fourth colour starts at 43 percent of the axis in place of 60
  percent. The fifth colour starts at 71 percent in place of 80 percent. State
  `levels` when each colour must start at an exact value.
- A panel of the kind `stat`, `gauge`, `bargauge`, `table`, or `top` colours
  each number by its value. The range is the `min` and the `max` of the panel.
  A panel that states no such field takes the range that the data source
  attached to the column. A column with no range takes the smallest and the
  largest value of its data, and the range then always holds zero. The page
  for each kind states which parts of the panel take the colour.

The built-in dashboard of floc states
`gradient = { colors = ["magenta", "blue", "green", "yellow", "red"] }` for the
panel `cpu`, and for each chart and each value of the panel `core charts`. The
value `true` still gives three colours.

A gradient of the panel wins over each threshold that a data source attached
to a column. The guide
[Colour a number by its value](../how-to/colour-a-number-by-its-value.md)
gives an example.

#### Table `[[panel.threshold]]`

| field | type | default | what it states |
|---|---|---|---|
| `value` | number | required | The smallest value that the threshold applies to. |
| `color` | text | required | The name of the colour. The program knows the names `warning` and `critical`. A panel draws a value of any other name in its usual colour. |

The page [Numbers and units](numbers-and-units.md#thresholds) states the
rule of a threshold.

#### Limits of a grid

The fields `columns` and `rows` of a grid panel take one of two forms:

- A number, as in `columns = 2`. The number states an exact count.
- A table with the keys `min` and `max`, as in `rows = { max = 6 }`. Each key is
  optional. A key that the table omits states no limit.

The program rejects a limit of 0, a `min` that is above the `max`, and a key
that the table does not know. The page [Grid panel](panels/grid.md) states how
the panel chooses the count of columns inside the limits.

#### Border of a grid

The field `border` of a grid panel is a table of five keys. Each key is `true`
or `false`. A key that the table omits is `false`, and the writer of the
dashboard leaves a false key out. A panel that states no `border` draws no line.

```toml
border = { columns = true, join = true }
```

| key | what the panel draws |
|---|---|
| `columns` | A line between two columns of cells. The line stops after the last row that holds a cell, unless `join` or `outer` is true. |
| `rows` | A line between two rows of cells. |
| `join` | A tee where a line reaches the border of the panel. The key needs `columns` or `rows`. |
| `outer` | A frame round the grid, inside the border of the panel. |
| `cells` | A box round each cell. |

The program rejects these tables:

- a table with a key that it does not know;
- a table that states `cells` and `columns`, or `cells` and `rows`, because a box
  round each cell already separates the cells;
- a table that states `join` and neither `columns` nor `rows`, because the key
  `join` then has no line to join;
- a table that states `join` and `outer`, because the lines join the frame, and
  they do not reach the border of the panel.

The page [Grid panel](panels/grid.md#lines-between-the-cells) shows each form
as a text picture, and it states the rules of the lines.

#### Table `[[panel.part]]`

A part is one piece of a cell of a grid panel. The field `kind` selects the
type of the part. One table holds the keys of all four kinds, and each kind
reads some of them. The program rejects a key that the kind of the part does
not read.

| field | type | default | the kinds that read it | what it states |
|---|---|---|---|---|
| `kind` | `"label"`, `"chart"`, `"bar"`, or `"value"` | required | every kind | The type of the part. |
| `text` | text | required for `label` | `label` | The pattern of the text. A name between two pairs of brace brackets reads a label of the series. The page [Legend patterns](legend-patterns.md) states the form. The text must not be empty. |
| `target` | text | required for `chart`, `bar`, and `value` | `chart`, `bar`, `value` | The name of the target that gives the series. The name is the field `name` of a `[[panel.target]]` table of the same panel. |
| `min` | number | none | `chart`, `bar`, `value` | The number at the bottom of a chart, and the number at the empty end of a bar. A chart that states none takes the smallest number of its series. A bar that states none takes the smallest last number of all the cells, and it adds 0 to that range. A value reads the key for the range of its gradient alone. |
| `max` | number | none | `chart`, `bar`, `value` | The number at the top of a chart, and the number at the full end of a bar. A chart that states none takes the largest number of its series. A bar that states none takes the largest last number of all the cells, and it adds 0 to that range. A value reads the key for the range of its gradient alone. |
| `bar` | `"full"`, `"half"`, `"third"`, or `"line"` | `"full"` | `bar` | The form of the bar. The four values are the values of the field `bar` of a bar gauge panel. The value `"full"` fills the whole height of the row. The other values draw a bar in the middle of the row. |
| `unit` | text | none | `value` | The unit of the number. The value must be one of the six names of the field `unit` of a panel. |
| `decimals` | whole number from 0 to 255 | none | `value` | The number of decimal places. |
| `scale` | `"iec"` or `"si"` | `"iec"` | `value` | The scale that writes a count of bytes. |
| `short` | true or false | `false` | `value` | The short form of a count of bytes. |
| `bits` | true or false | `false` | `value` | The form in bits of a count of bytes. |
| `width` | whole number | by the kind | every kind | The fixed width of the part, in cells. The value must be 1 or more. A part must not state both `width` and `flex`. A label that states neither takes the width of its widest text. A value that states neither takes 4 cells for `percent`, 5 for `celsius`, 9 for `duration`, and 6 for each other unit. A chart or a bar that states neither takes `flex = 1`. |
| `flex` | whole number | by the kind | every kind | The share of the cells that remain, after the fixed parts and the gaps. The value must be 1 or more. A part with `flex = 2` takes twice the width of a part with `flex = 1`. A part with a flex takes its `min_width` or more. |
| `min_width` | whole number | `4` | every kind | The smallest width of a part that has a flex, in cells. The value is 0 or more. A part whose share is under this number takes this number, and the other flex parts share the rest. The value `0` lets the part take no cell. The part then draws nothing and takes no gap. A bar with the value `0` also leaves the cell when its width is under 3 cells. A chart or a bar can state the key with no `flex`. A label or a value must state a `flex` with it. A part must not state both `width` and `min_width`. |
| `[[panel.part.threshold]]` | array of tables | none | `chart`, `bar`, `value` | One bound, and the colour of a chart, a bar, or a value that reaches it. The table has the fields of `[[panel.threshold]]`. A part states a threshold or a gradient, and not both. |
| `gradient` | true or false, or a table | `false` | `chart`, `bar`, `value` | The gradient that colours the part. A value takes the colour at its last number, and a bar does the same. A chart takes the colour at the value of each character. The value `true` gives the default gradient, and a table has the keys of [Field `gradient`](#field-gradient). The range is the `min` and the `max` of the part. A part that states none takes the smallest and the largest last number of all the cells. A label cannot state this key. |
| `unit_color` | true or false | `false` | `value` | The value `true` gives the unit of the number the colour of the number. The value `false` draws the unit in the colour of plain text. The page [Numbers and units](numbers-and-units.md#colour-of-the-unit) states the rule. Only a value reads this key. |

The page [Grid panel](panels/grid.md) states how each part draws.

#### Table `[[panel.chart]]`

A chart is one chart of a strip panel. The panel draws its charts one above
the other, and the line of the value axis of every chart stands in one column.

| field | type | default | what it states |
|---|---|---|---|
| `title` | text | required | The text at the start of the header row of the chart. An empty text is correct. |
| `targets` | array of text | required | The names of the targets that the chart draws. Each name is the field `name` of a `[[panel.target]]` table of the same panel. The order of the list is the order of the series. The list must hold one name or more, and no name two times. |
| `weight` | whole number from 1 to 65535 | `1` | The share of the spare rows of the panel that the chart takes. |
| `unit` | text | the field of the panel | The unit of the chart. The value must be one of the six names of the field `unit` of a panel. |
| `decimals` | whole number from 0 to 255 | the field of the panel | The number of decimal places. |
| `scale` | `"iec"` or `"si"` | the field of the panel | The scale that writes a count of bytes. |
| `short` | true or false | the field of the panel | The short form of a count of bytes. |
| `bits` | true or false | the field of the panel | The form in bits of a count of bytes. |
| `min` | number | the field of the panel | The number at the bottom of the axis of values. |
| `max` | number | the field of the panel | The number at the top of the axis of values. |
| `max_percentile` | number more than 0 and not more than 100 | the field of the panel | The percentile of the values in the window that sets the top of the axis of values. A chart cannot have this field and `max`. |
| `gradient` | true or false, or a table | the field of the panel | The gradient that colours a chart of one series by the height of each cell. The keys of a table are the keys of [Field `gradient`](#field-gradient). |
| `stack_series` | true or false | the field of the panel | The value `true` draws each series on top of the sum of the series before it. The value `false` draws no stack, also when the panel states `true`. |

- A chart has a field when the chart states it, or when the panel states it and
  the chart does not. The checks below read the fields that a chart has.
- The program rejects the fields `axis`, `value_labels`, `time_labels`,
  `step`, and `marker` in a chart. The panel alone states them, so every chart
  draws the same form.
- Two charts can name the same target. Each target of a strip panel needs a
  name, and a chart must name it.

The page [Strip panel](panels/strip.md) states how the panel draws its charts.

#### Table `[[panel.target]]`

| field | type | default | what it states |
|---|---|---|---|
| `name` | text | none | The name of the target. The runtime writes the name on each frame of the answer of the target. A grid panel and a strip panel use the name to find the frames of one target. Each target of a strip panel needs a name. The name must not be empty. Two targets of one panel must not state the same name. |
| `source` | text | required | The name of a data source of the dashboard. |
| `expr` | text | required | The text of the query. Only the data source reads this text. The text can hold a reference to a variable. |
| `legend` | text, or a list of texts | none | The pattern that names each series of the answer. The page [Legend patterns](legend-patterns.md) states the form. A list states the name and its shorter forms, from the longest to the shortest, as in `legend = ["system", "sys", "s"]`. The legend in the top border of a time series panel and the header of a strip chart take a shorter form when the name does not fit. The page [Legend patterns](legend-patterns.md#shorter-names) states the rules. |
| `input` | text | none | The unit that the tool behind the query reports. The runtime multiplies each number of the answer, so that it holds bytes, or bytes for each second. The tool can report bytes or bits. The values for bytes are `B`, `kB`, `KB`, `MB`, `GB`, `TB`, `KiB`, `MiB`, `GiB`, and `TiB`. The values for bits are `bit`, `kbit`, `Kbit`, `Mbit`, `Gbit`, `Tbit`, `Kibit`, `Mibit`, `Gibit`, and `Tibit`. Each value can end in `/s`. The page [Numbers and units](numbers-and-units.md#input-unit) states the rule. |
| `below` | true or false | `false` | The side of a diverging chart. The value `true` draws each series of this target below the zero line of a time series panel, and the chart mirrors those series. The numbers do not change. The page [Time series panel](panels/timeseries.md#diverging-chart) states the rule. |

- A panel that holds several targets joins the answers of all of them.
- The panel runs its targets in order. It stops at the first target that
  returns an error, and the whole panel then shows that error.
- A panel that holds no target shows `no data`.
- A target that states `name` marks each frame of its answer with that name. A target that states no name leaves its frames with no mark.
- A target that states `input` converts the numbers of its own answer alone.
  A column that holds a unit already gives the panel an error. A panel that
  states the unit `percent`, `seconds`, `celsius`, or `duration` cannot hold such a target.
- A target that states `below = true` moves the series of its own answer
  alone. Only a time series panel and a strip panel read the field. A panel with such a target
  draws a diverging chart, and it cannot state the field `min` or a gradient.
- The page [Variables](variables.md#form-of-a-reference) states the form of
  a reference to a variable.

#### A dashboard that declares no data source

The program checks the name in `source` against the data sources that the
dashboard declares. It makes that check only when the dashboard declares one
data source or more.

The program therefore accepts any name in a dashboard that declares no data
source. The program then holds no data source for such a dashboard. Each panel
that holds a target shows the error
`The registry does not hold the data source NAME.`

A program that holds a dashboard can supply its own data sources. Such a
program can read a dashboard that declares none.

## Faults that the program rejects

The program checks a dashboard in three steps. It writes the error
`The dashboard in FILE is not correct.` for a fault of the first step or of the
second step.

### First step: the TOML text

The program writes the reason of a fault under the words `Caused by:`. The
reason of a fault of this step starts with `The dashboard is not valid TOML.`
The program rejects each of these faults:

- the text is not valid TOML;
- the file omits a required field;
- a value has the wrong type;
- a whole number is outside the range of its field;
- the field `kind` of a panel or of a part holds a value that is not in its
  list;
- the field `order`, the field `align`, the field `clock`, or the field
  `reduce` holds a value that is not in its list;
- the field `bar` of a panel or of a part holds a value that is not in its
  list;
- the field `title_padding` holds a name that is not in its list;
- the field `title_padding` holds a table with a key other than `left` and
  `right`;
- the field `title_padding` holds a table that omits the key `left` or the key
  `right`;
- the field `title_bar_line` holds a name that is not in its list;
- the field `range_steps` holds a name that is not `"default"` or
  `"powers_of_two"`;
- the field `range_steps` holds a value that is not a text or a list;
- the field `range_steps` holds a list with a value that is not a text;
- the field `range_steps` holds a duration that the program cannot read;
- the field `marker` of the top level or of a panel holds a text that is not one of the six texts;
- the field `legend` of a panel holds a text that is not `"box"`, `"border"`,
  or `"none"`;
- the field `legend` of a target holds a value that is not a text or a list
  of texts;
- the field `title_bar_line` holds a table with a key other than `left` and
  `right`, or a table that omits one of them;
- a moment of the table `[time]` has a form that the program cannot read;
- an offset of a moment of the table `[time]` holds a duration that does not
  fit;
- the file holds a field that the program does not know. The next list names
  the places where the program makes this check.

The program rejects a field that it does not know in each of these places:

- the top level;
- a `[[panel]]` table;
- the field `grid` of a panel;
- a `[[panel.threshold]]` table;
- a table that states the limits `columns` or `rows` of a grid panel;
- the table `border` of a grid panel;
- the table `lift` of a top panel;
- a `[[panel.part]]` table, and a `[[panel.part.threshold]]` table;
- a `[[panel.chart]]` table;
- a `[[panel.target]]` table;
- a `[[variable]]` table.

The program ignores a field that it does not know in the table `[time]`. It
also ignores such a field in the `query` table of a variable.

The reason of a duration that does not fit has this form. The program writes
it inside the report of the TOML reader, which names the line and the column of
the field:

```
The time value "20000000000w" is not correct. A duration cannot be larger than 9223372036854775807 milliseconds.
```

The field `range_steps` gives these reasons in the same report. `NAME` and
`TEXT` stand for a value of the file:

| fault | the reason |
|---|---|
| The field holds a name that is not known. | `The name "NAME" is not a name of a set of steps. Use the name "default", the name "powers_of_two", or a list of widths such as ["1m", "5m", "1h"].` |
| The field holds a value that is not a text or a list, such as `5`. | ``invalid type: integer `5`, expected the name "default", the name "powers_of_two", or a list of widths such as ["1m", "5m", "1h"]`` |
| A list holds a value that is not a text, such as `60`. | ``invalid type: integer `60`, expected a string`` |
| A list holds a duration that the program cannot read, such as `"1.5h"`. | `The time value "TEXT" is not correct.` and the reason, as for each other duration |

The table `lift` of a top panel gives these reasons in the same report:

| fault | the reason |
|---|---|
| A panel states a limit of `lift` that is not a number, such as `high = "30"`. | ``invalid type: string "30", expected f64`` |
| The table `lift` holds a key other than `high` and `low`. | ``unknown field `NAME`, expected `high` or `low` `` |

### Second step: `Dashboard::validate`

The reason of a fault of this step starts with `The dashboard is not correct.`
A field `refresh` that the program cannot read is the one exception. Its
reason starts with `The time value`.

In the texts below, `NAME`, `ROW`, `SOURCE`, and the other capital words stand
for a value of the file. `FIELD` is `from` or `to`.

The program writes a moment in the largest unit that divides it exactly. A file
that holds `from = "now-300s"` therefore shows `now-5m` in the texts about the
table `[time]`. Both texts name the same moment.

#### Faults of the top level and of the table `[time]`

| fault | the text of the error |
|---|---|
| The field `title_padding` states a text of no character, or of more than 4 characters. | `The field title_padding is wrong. The text of the key KEY holds N characters. It must hold 1 to 4 characters.` |
| The field `title_padding` states a text that holds a control character. | `The field title_padding is wrong. The text of the key KEY holds a control character. A control character draws no cell.` |
| The field `title_bar_line` states a text of no character, or of more than 4 characters. | `The field title_bar_line is wrong. The text of the key KEY holds N characters. It must hold 1 to 4 characters.` |
| The field `title_bar_line` states a text that holds a control character. | `The field title_bar_line is wrong. The text of the key KEY holds a control character. A control character draws no cell.` |
| The field `range_steps` holds an empty list. | `The field range_steps is wrong. The list holds no width. The list must hold one width or more.` |
| The field `range_steps` holds a width of less than 1 second. A width of 0 is such a width. | `The field range_steps is wrong. The width WIDTH is narrower than 1 second. Each width must be 1 second or more.` |
| The field `range_steps` holds a width of more than 3650 days. | `The field range_steps is wrong. The width WIDTH is wider than 3650 days. Each width must be 3650 days or less.` |
| The field `range_steps` holds one width two times. | `The field range_steps is wrong. The width WIDTH appears two times. Each width must appear one time only.` |
| The field `range_steps` holds a width that is narrower than the width before it. | `The field range_steps is wrong. The width WIDTH follows the width BEFORE. The widths must go from the narrowest to the widest.` |
| The title is empty, or it holds spaces alone. | `title must not be empty` |
| The field `refresh` has a form that the program cannot read, or it holds a duration that does not fit. | `The time value "TEXT" is not correct.` and the reason |
| The sum of the present moment and an offset of the table `[time]` does not fit in a count of milliseconds. | `` The `[time]` table holds a `FIELD` field of VALUE. The sum of the present moment and that value does not fit in a count of milliseconds. `` |
| The time range of the table `[time]` is wider than 3650 days. | `` The `[time]` table holds a `from` field of FROM and a `to` field of TO. That range is wider than 3650 days. `` |
| The time range of the table `[time]` is narrower than 1 second. | `` The `[time]` table holds a `from` field of FROM and a `to` field of TO. That range is narrower than 1000 milliseconds. `` |
| The field `refresh` holds a duration of 0, in any unit. | `The field refresh holds "TEXT". The value must be more than 0. A dashboard with no field refresh does not refresh on a clock.` |

#### Faults of the place of a panel

| fault | the text of the error |
|---|---|
| A panel has a width or a height of 0. | `panel "NAME" has zero extent` |
| A panel reaches past the right edge of the grid. | `panel "NAME" spans past the 24-column grid (x=X w=W)` |
| A row panel does not span the whole width of the grid with one row. | `row "NAME" must span the whole grid with one row, as in grid = { x = 0, y = Y, w = 24, h = 1 }` |
| A row panel holds a target. | `row "NAME" holds a target. A row panel shows no data` |
| A panel crosses the line of a row panel. | `panel "NAME" crosses the line of the row "ROW" at y = Y` |
| Two row panels stand on one line. | `panel "NAME" crosses the line of the row "ROW" at y = Y` |

#### Fields that the kind does not read

| fault | the text of the error |
|---|---|
| A row panel states the field `unit`, `decimals`, `scale`, `short`, `bits`, `min`, or `max`. | `panel "NAME" states the field FIELD. Only a panel of the kind timeseries, stat, gauge, bargauge, table, top, or strip reads that field` |
| A panel of the kind `timeseries`, `strip`, `table`, `top`, or `row` states the field `reduce`, also as `reduce = "last"`. | `panel "NAME" states the field reduce. Only a panel of the kind stat, gauge, or bargauge reads that field` |
| A panel that is not a table panel or a top panel states the field `ranges`. | `panel "NAME" states the field ranges. Only a panel of the kind table or top reads that field` |
| A panel that is not a top panel states a `sort` column. | `panel "NAME" states the sort column "COLUMN". Only a panel of the kind top reads that field` |
| A panel that is not a top panel states the field `lift`. | `panel "NAME" states the field lift. Only a panel of the kind top reads that field` |
| A panel that is not a top panel states a name in the field `threshold_columns`. | `panel "NAME" states the field threshold_columns. Only a panel of the kind top reads that field` |
| A panel that is not a table panel or a top panel states the field `left`. | `panel "NAME" states the field left. Only a panel of the kind table or top reads that field` |
| A panel that is not a table panel or a top panel states the field `widths`. | `panel "NAME" states the field widths. Only a panel of the kind table or top reads that field` |
| A panel that is not a table panel or a top panel states the field `sortable`, also as an empty list. | `panel "NAME" states the field sortable. Only a panel of the kind table or top reads that field` |
| A panel that is not a time series panel or a strip panel states the field `value_labels`. | `panel "NAME" states the field value_labels. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a time series panel or a strip panel states the field `axis`. | `panel "NAME" states the field axis. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a time series panel or a strip panel states the field `time_labels`. | `panel "NAME" states the field time_labels. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a bar gauge panel states the field `bar`. | `panel "NAME" states the field bar. Only a panel of the kind bargauge reads that field` |
| A panel that is not a gauge panel states the field `range_row`. | `panel "NAME" states the field range_row. Only a panel of the kind gauge reads that field` |
| A panel that is not a time series panel or a strip panel states the field `step`. | `panel "NAME" states the field step. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a time series panel or a strip panel states the field `marker`. | `panel "NAME" states the field marker. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a time series panel or a strip panel states the field `stack_series`. | `panel "NAME" states the field stack_series. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a time series panel states the field `legend`. A strip panel is such a panel. | `panel "NAME" states the field legend. Only a panel of the kind timeseries reads that field` |
| A panel that is not a time series panel states the field `legend_decimals`. A strip panel is such a panel. | `panel "NAME" states the field legend_decimals. Only a panel of the kind timeseries reads that field` |
| A panel that is not a time series panel states the field `group_by`. A strip panel and a grid panel are such panels. | `panel "NAME" states the field group_by. Only a panel of the kind timeseries reads that field` |
| A row panel states a gradient. | `row "NAME" states the field gradient. A row panel shows no data` |
| A time series panel, a strip panel, or a row panel states a `[[panel.threshold]]` table. A time series panel or a strip panel that also states a gradient is such a panel. | `panel "NAME" states the field threshold. Only a panel of the kind stat, gauge, bargauge, table, or top reads that field` |
| A time series panel, a strip panel, or a row panel states `unit_color = true`. | `panel "NAME" states the field unit_color. A panel of the kind KIND colours no number of its own`, where KIND is `timeseries`, `strip`, or `row` |
| A grid panel states `unit_color = true` on the panel itself. | `panel "NAME" is a grid and states the field unit_color. A part of a grid of the kind value states it` |
| A panel that is not a grid panel states the field `order`, `by`, `columns`, `rows`, `border`, or `part`. | `panel "NAME" states the field FIELD. Only a panel of the kind grid reads that field` |
| A grid panel states the field `unit`, `decimals`, `scale`, `short`, `bits`, `min`, `max`, `reduce`, or `threshold`. | `panel "NAME" is a grid and states the field FIELD. A grid reads that field in a part, and not on the panel` |
| A grid panel states the field `gradient` on the panel itself. | `panel "NAME" is a grid and states the field gradient. A part of a grid states the gradient` |
| A panel that is not a strip panel states `[[panel.chart]]`. | `panel "NAME" states the field chart. Only a panel of the kind strip reads that field` |
| A panel that is not a strip panel states `empty_chart`. | `panel "NAME" states the field empty_chart. Only a panel of the kind strip reads that field` |
| A target of a panel that is not a time series panel or a strip panel states `below = true`. | `panel "NAME" states the field below for a target. Only a panel of the kind timeseries or strip draws a series below a zero line` |
| A panel that is not a time series panel or a strip panel states the field `label_width`. | `panel "NAME" states the field label_width. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a time series panel or a strip panel states the field `max_percentile`. | `panel "NAME" states the field max_percentile. Only a panel of the kind timeseries or strip reads that field` |
| A panel that is not a row panel states the field `collapsed`. | `panel "NAME" states the field collapsed. Only a panel of the kind row reads that field` |

#### Faults of the numbers of a panel

| fault | the text of the error |
|---|---|
| A panel states a `unit` that is not one of the six names. | `The panel "NAME" states the unit "UNIT", and no rule knows that unit. The known units are percent, bytes, bytes/s, seconds, celsius, duration.` |
| A panel that is not a top panel or a strip panel states `scale`, and its unit is `percent`, `seconds`, `celsius`, or `duration`. | `panel "NAME" states the field scale, and its unit is UNIT. Only a count of bytes has a scale` |
| A panel that is not a top panel or a strip panel states `short`, and its unit is `percent`, `seconds`, `celsius`, or `duration`. | `panel "NAME" states the field short, and its unit is UNIT. Only a count of bytes has a short form` |
| A panel that is not a top panel or a strip panel states `bits`, and its unit is `percent`, `seconds`, `celsius`, or `duration`. | `panel "NAME" states the field bits, and its unit is UNIT. Only a count of bytes has a form in bits` |
| A panel states a `min` that is not smaller than its `max`. | `panel "NAME" has min MIN and max MAX; min must be smaller than max` |
| A panel states a `min` or a `max` that is infinite or `nan`. | `panel "NAME" has max inf; max must be a finite number`, and the same sentence for `min` |

#### Faults of a gradient

| fault | the text of the error |
|---|---|
| A gradient holds fewer than 2 colours. | `panel "NAME" states a gradient with fewer than 2 colours. A gradient needs 2 colours or more` |
| A colour of a gradient is not a known name, and it does not have the form `#rrggbb`. | `panel "NAME" states the gradient colour "TEXT". The known colours are black, red, green, yellow, blue, magenta, cyan, gray, darkgray, lightred, lightgreen, lightyellow, lightblue, lightmagenta, lightcyan, white, and a text of the form #rrggbb` |
| A gradient states levels, and their count is not the count of the colours minus 1. | `panel "NAME" states a gradient of N colours, and the count of its levels is M. The count must be K, or the list must be empty` |
| A level of a gradient is not a finite number. | `panel "NAME" states a gradient level that is not a finite number` |
| A level of a gradient is not larger than the level before it. | `panel "NAME" states the gradient levels A and B in that order. Each level must be larger than the level before it` |
| A panel of the kind `stat`, `gauge`, `bargauge`, `table`, or `top` states a gradient and a threshold. | `panel "NAME" states a gradient and a threshold. One of the two decides the colour of a number` |

#### Faults of a chart

| fault | the text of the error |
|---|---|
| A panel states `value_labels` and an `axis` that is not `"full"`. | `panel "NAME" states the field value_labels, and its axis is inside the chart. Such a chart has no label column` |
| A time series panel states `legend_decimals`, and its `legend` is not `"border"`. | `panel "NAME" states the field legend_decimals, and its legend is not in the border. The field changes the values of a legend in the border only` |
| A panel states `group_by` with an empty name. | `panel "NAME" states the field group_by with an empty name. The field names the label that makes the groups` |
| A panel states the field `min`, and one of its targets states `below = true`. | `panel "NAME" states the field min, and a target of it draws below the zero line. Each side of that chart starts at the zero line` |
| A panel states a gradient, and one of its targets states `below = true`. | `panel "NAME" states a gradient, and a target of it draws below the zero line. That chart keeps the colour of each series` |
| A panel states `stack_series = true`, and one of its targets states `below = true`. | `panel "NAME" states the field stack_series, and a target of it draws below the zero line. A stack starts at the bottom of the axis` |
| A panel states `stack_series = true` and a gradient. | `panel "NAME" states the field stack_series and a gradient. Each band of a stack keeps the colour of its series` |
| A time series panel states `stack_series = true` and the marker `"line"` or `"heavy line"`. | `panel "NAME" states the field stack_series and the marker "line". A stacked chart draws with no line marker` |
| A strip panel states the marker `"line"` or `"heavy line"`, and each of its charts stacks its series. | `panel "NAME" states the marker "line", and each of its charts stacks its series. A stacked chart draws with no line marker` |
| A panel states a `label_width` of 0, or a `label_width` above 32. | `panel "NAME" states label_width = VALUE. The value must be a whole number from 1 to 32` |
| A panel states `label_width` and an `axis` that is not `"full"`. | `panel "NAME" states the field label_width, and its axis is inside the chart. Such a chart has no label column` |
| A panel states a `max_percentile` that is not more than 0, or that is more than 100. | `panel "NAME" states max_percentile = VALUE. The value must be more than 0 and not more than 100` |
| A time series panel states the fields `max` and `max_percentile`. | `panel "NAME" states the fields max and max_percentile. Only one of the two can set the top of the axis of values` |

#### Faults of a table panel and a top panel

| fault | the text of the error |
|---|---|
| A table panel or a top panel that states no gradient states the field `min`, `max`, or `ranges`. | `panel "NAME" states the field FIELD, and it states no gradient. A panel of the kind table or top reads that field for the range of the gradient alone` |
| A panel states a range for a column that has an empty name. | `panel "NAME" states a range for a column with an empty name` |
| A panel states a range that holds a number that is not finite, such as `nan` or `inf`. | `panel "NAME" states the range [LOW, HIGH] for the column "COLUMN". Each number of a range must be finite` |
| A panel states a range whose first number is not smaller than its second number. | `panel "NAME" states the range [LOW, HIGH] for the column "COLUMN". The first number must be smaller than the second number` |
| A top panel states a `sort` column that has an empty name. | `panel "NAME" states a sort column with an empty name` |
| A panel states a limit of `lift` that is negative or that is not finite, such as `high = -1`. | `panel "NAME" states the lift limit high = -1. A limit of the lift must be a finite number of 0 or more` |
| A top panel states a name of `threshold_columns` that is empty. | `panel "NAME" states a threshold column with an empty name` |
| A panel states a `left` column that has an empty name. | `panel "NAME" states a left column with an empty name` |
| A panel states a width for a column that has an empty name. | `panel "NAME" states a width for a column with an empty name` |
| A panel states the width 0 for a column. | `panel "NAME" states the width 0 for the column "COLUMN". A width must be 1 or more` |
| A panel states a `sortable` column that has an empty name. | `panel "NAME" states a sortable column with an empty name` |

#### Faults of a grid panel

| fault | the text of the error |
|---|---|
| A grid panel states no `by`. | `panel "NAME" is a grid and states no field by. A grid needs the name of the label that makes its cells` |
| A grid panel states a `by` with an empty name. | `panel "NAME" states a field by with an empty name` |
| A grid panel states `columns = 0` or `rows = 0`. | `panel "NAME" states columns = 0. A grid needs 1 column or more`, and the same sentence with `rows` and `row` |
| A grid panel states a `min` or a `max` of 0 in a table for `columns` or `rows`. | `panel "NAME" states columns.min = 0. A grid needs 1 column or more`, and the same sentence for `max`, and for `rows` |
| A grid panel states a `min` that is above the `max`. | `panel "NAME" states columns.min = 5 and columns.max = 3. The min must not be above the max`, and the same sentence for `rows` |
| A grid panel states `cells` and `columns` or `rows` in the field `border`. | `panel "NAME" states the keys cells and KEY in the field border. A box round each cell already separates the cells`, where KEY is `columns` or `rows` |
| A grid panel states `join` in the field `border`, and it states neither `columns` nor `rows`. | `panel "NAME" states the key join in the field border, and it states no line. The key join needs the key columns or the key rows` |
| A grid panel states `join` and `outer` in the field `border`. | `panel "NAME" states the keys join and outer in the field border. The lines join the frame, and they do not reach the border of the panel` |
| A grid panel holds no part. | `panel "NAME" is a grid and holds no part. A grid needs at least one part, as in [[panel.part]]` |

#### Faults of a part

| fault | the text of the error |
|---|---|
| A part states a key that its kind does not read. | `part N of panel "NAME" is a KIND and states the field FIELD. A KIND does not read that field` |
| A part states both `width` and `flex`. | `part N of panel "NAME" states both width and flex. A part states one of the two` |
| A part states both `width` and `min_width`. | `part N of panel "NAME" states both width and min_width. A part with a fixed width does not shrink` |
| A label part or a value part states `min_width` and no `flex`. A chart part and a bar part can state `min_width` with no `flex`. | `part N of panel "NAME" is a KIND and states min_width and no flex. A KIND that states no flex takes a fixed width, so it does not shrink` |
| A part states the width 0. | `part N of panel "NAME" states the width 0. A width must be 1 or more` |
| A part states the flex 0. | `part N of panel "NAME" states the flex 0. A flex must be 1 or more` |
| A label part states no `text`. | `part N of panel "NAME" is a label and states no text. A label needs the field text` |
| A label part states an empty `text`. | `part N of panel "NAME" states a text that is empty` |
| A chart part, a bar part, or a value part states no `target`. | `part N of panel "NAME" is a KIND and states no target. A KIND needs the name of a target of the panel` |
| A chart part, a bar part, or a value part states a `target` that no target of the panel names. | `part N of panel "NAME" names the target "TARGET", and no target of the panel has that name.` and a sentence that lists the names |
| A chart part, a bar part, or a value part states a `min` that is not smaller than its `max`. | `part N of panel "NAME" has min MIN and max MAX; min must be smaller than max` |
| A chart part, a bar part, or a value part states a `min` or a `max` that is infinite or `nan`. | `part N of panel "NAME" has max inf; max must be a finite number`, and the same sentence for `min` |
| A chart part, a bar part, or a value part states a gradient and a threshold. | `part N of panel "NAME" states a gradient and a threshold. One of the two decides the colour of a number` |
| A chart part, a bar part, or a value part states a gradient that the check of a panel rejects. | `part N of panel "NAME" states` and the fault, as the group [Faults of a gradient](#faults-of-a-gradient) states it |
| A label part, a chart part, or a bar part states `unit_color = true`. | `part N of panel "NAME" is a KIND and states the field unit_color. A KIND does not read that field`, as the row for a part that states a key that its kind does not read |
| A value part states a `unit` that is not one of the six names. | `part N of panel "NAME" states the unit "UNIT", and no rule knows that unit. The known units are percent, bytes, bytes/s, seconds, celsius, duration.` |
| A value part states `scale`, `short`, or `bits`, and its unit is `percent`, `seconds`, `celsius`, or `duration`. | `part N of panel "NAME" states the field FIELD, and its unit is UNIT. Only a count of bytes has a NOUN` |
| A value part states the unit `percent`, `seconds`, `celsius`, or `duration`, and its target states an `input`. | `part N of panel "NAME" states the unit UNIT, and its target "TARGET" states the input unit "TEXT". An input unit gives a count of bytes` |

#### Faults of a strip panel

| fault | the text of the error |
|---|---|
| A strip panel holds no chart. | `panel "NAME" is a strip and holds no chart. A strip needs at least one chart, as in [[panel.chart]]` |
| A target of a strip panel states no name. | `panel "NAME" is a strip, and its target N states no name. A chart of a strip finds each target by its name` |
| No chart names a target of a strip panel. | `panel "NAME" holds the target "TARGET", and no chart names it. Each target of a strip belongs to a chart` |
| A chart names no target. | `chart N of panel "NAME" names no target. A chart needs the name of at least one target of the panel` |
| A chart names a target that the panel does not hold. | `chart N of panel "NAME" names the target "TARGET", and no target of the panel has that name. The names of the targets are NAMES.` |
| A chart names one target two times. | `chart N of panel "NAME" names the target "TARGET" two times. A chart draws each target once` |
| A chart states the weight 0. | `chart N of panel "NAME" states the weight 0. A weight must be 1 or more` |
| A chart states a unit that no rule knows. | `chart N of panel "NAME" states the unit "UNIT", and no rule knows that unit. The known units are percent, bytes, bytes/s, seconds, celsius, duration.` |
| A chart states `scale`, `short`, or `bits`, and the unit of the chart is not a count of bytes. | `chart N of panel "NAME" states the field FIELD, and its unit is UNIT. Only a count of bytes has a NOUN`, where NOUN is `scale`, `short form`, or `form in bits` |
| A chart has a `min` that is not smaller than its `max`. | `chart N of panel "NAME" has min MIN and max MAX; min must be smaller than max` |
| A chart has a `min` or a `max` that is infinite or `nan`. | `chart N of panel "NAME" has max inf; max must be a finite number`, and the same sentence for `min` |
| A chart states a `max_percentile` that is not more than 0, or that is more than 100. | `chart N of panel "NAME" states max_percentile = VALUE. The value must be more than 0 and not more than 100` |
| A chart has a `max` and a `max_percentile`. The chart states each of them, or the panel states one or both. | `chart N of panel "NAME" has a max and a max_percentile. Only one of the two can set the top of the axis of values` |
| A chart states a gradient that the program rejects. | `chart N of panel "NAME" states ` and the fault of the gradient, as for a panel |
| A chart has a `min`, and one of its targets states `below = true`. | `chart N of panel "NAME" has a min, and a target of it draws below the zero line. Each side of that chart starts at the zero line` |
| A chart has a gradient, and one of its targets states `below = true`. | `chart N of panel "NAME" has a gradient, and a target of it draws below the zero line. That chart keeps the colour of each series` |
| A chart has a stack, and one of its targets states `below = true`. | `chart N of panel "NAME" stacks its series, and a target of it draws below the zero line. A stack starts at the bottom of the axis` |
| A chart has a stack and a gradient. | `chart N of panel "NAME" stacks its series and has a gradient. Each band of a stack keeps the colour of its series` |
| A chart has the unit `percent`, `seconds`, `celsius`, or `duration`, and one of its targets states an input unit. | `chart N of panel "NAME" has the unit UNIT, and its target "TARGET" states the input unit "INPUT". An input unit gives a count of bytes` |

#### Faults of a target

| fault | the text of the error |
|---|---|
| A target states the `name` with an empty text. | `panel "NAME" states a target with an empty name` |
| Two targets of one panel state the same `name`. | `panel "NAME" states the target name "TEXT" two times. Each target of a panel needs its own name` |
| A target states the field `legend` as an empty list. | `panel "NAME" states the field legend of a target as an empty list. The list needs one name or more` |
| A target states an empty name, or a name of spaces alone, in the field `legend`. | `panel "NAME" states an empty name in the field legend of a target` |
| A name of the list of the field `legend` takes as many cells as the name before it, or more. | `panel "NAME" states the legend names "LONGER" and "SHORTER" in this order. Each name of the list must take fewer cells than the name before it` |
| A target states an `input` that is not one of the known texts. | `panel "NAME" states the input unit "TEXT". The known input units are B, kB, KB, MB, GB, TB, KiB, MiB, GiB, TiB, bit, kbit, Kbit, Mbit, Gbit, Tbit, Kibit, Mibit, Gibit, Tibit, each with or without /s` |
| A target states an `input`, and its panel states the unit `percent`, `seconds`, `celsius`, or `duration`. | `panel "NAME" states the unit UNIT, and a target of it states the input unit "TEXT". An input unit gives a count of bytes` |

#### Faults of a variable and of a name

| fault | the text of the error |
|---|---|
| A panel names a data source that the dashboard does not declare. The program makes this check only when the dashboard declares one data source or more. | `panel "NAME" refers to undeclared source "SOURCE"` |
| A variable has a name that no query can refer to. | `variable "NAME" has a name that no query can refer to.` and the rule of a name |
| Two variables carry one name. | `the dashboard declares two variables that carry the name "NAME"` |
| A variable states no choice. | `variable "NAME" states no option and no query, so it holds no choice` |
| A variable states its choices in two places. | `variable "NAME" states both options and a query. A variable takes its choices from one place` |
| A variable states a current value that is not one of its options. | `variable "NAME" states the current value "VALUE", which is not one of its options` |
| A variable names a data source that the dashboard does not declare. The program makes this check only when the dashboard declares one data source or more. | `variable "NAME" refers to undeclared source "SOURCE"` |
| The query of a variable refers to a variable. | `variable "NAME" refers to the variable "OTHER". The query of a variable refers to no variable` |
| A panel refers to a variable that the dashboard does not declare. | `panel "NAME" refers to undeclared variable "VARIABLE"` |

The program checks every variable before it checks a panel. A dashboard can
therefore declare a variable after the panel that refers to it.

### Third step: the data sources

The program makes each data source after the two steps above. It writes the
error `The program cannot make the data sources of the dashboard.` for a fault
of this step. The program rejects each of these faults:

- a `[source.NAME]` table names a kind that this build of the program does not
  hold. The message lists the kinds that the build holds;
- a `[source.NAME]` table holds an option that its data source does not know;
- an option holds a value that its data source cannot read.

The reason of a fault of this step starts with `The dashboard is not correct.`
Two faults of the data source `prometheus` are the exception. They are a
duration of the wrong form, and a duration that does not fit. The reason of
each starts with `The time value`. The options of the data source `sysinfo` have
no such exception. Each error names the option, the value, and the values that the
option accepts.

The page of each kind gives the text of each error:

- [Sysinfo data source](data-sources/sysinfo.md#errors-of-the-options)
- [Prometheus data source](data-sources/prometheus.md#errors-of-the-options)
- [Testdata data source](data-sources/testdata.md#options)

## Pages that give the reason

- [Architecture decision record 0014](../../contributor/adr/0014-the-file-format-of-a-dashboard-is-toml.md)
  states why the file format is TOML.
- [Architecture decision record 0007](../../contributor/adr/0007-the-settings-of-a-panel-win-over-the-column.md)
  states why the field of a panel replaces the value of the column.
- [Architecture decision record 0041](../../contributor/adr/0041-validate-reports-the-fault-of-a-variable.md)
  states why the program checks each variable.
- [Architecture decision record 0073](../../contributor/adr/0073-a-duration-that-does-not-fit-returns-an-error.md)
  states why a duration that does not fit returns an error.
- [Architecture decision record 0074](../../contributor/adr/0074-validate-checks-the-time-range.md)
  states why the program checks the width of the time range.
- [Architecture decision record 0111](../../contributor/adr/0111-a-chart-can-draw-some-series-below-a-zero-line.md)
  states why a target states the side of its series, and why a diverging chart
  states no `min` and no gradient.
- [Row panels and the place of a panel](../explanation/row-panels-and-the-place-of-a-panel.md)
  explains why no panel crosses the line of a row panel.
