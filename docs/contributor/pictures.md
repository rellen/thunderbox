# Make the pictures again

thunderbox draws on a terminal, so each change that alters the screen holds a
picture. Section 6 of [CLAUDE.md](../../CLAUDE.md) states when a change needs a
picture, and how a pull request shows it. This page states how to make one.

## Tools

`scripts/record-demo.py` starts a program inside a pseudo-terminal, sends a
list of keys, and writes a cast file in the asciinema format. The `agg` program
then turns that file into a GIF. Install `agg` with this command:

```
cargo install --git https://github.com/asciinema/agg --locked agg
```

The shell of the flake already holds `agg`, so a person inside that shell does
not run that command. That `agg` reads Unifont from the directory where Nix
keeps each package.

## Record a scene

Run these commands from the root of the workspace. The first one builds every
program that a scene names:

```
cargo build --workspace --bins --examples
python3 scripts/record-demo.py app /tmp/demo.cast
agg --font-family "Unifont" --theme asciinema --fps-cap 10 \
    /tmp/demo.cast docs/media/demo.gif
```

The first argument names the scene. Each scene names its own program and its
own list of keys. Put the name of another scene in place of `app`, and put the
picture of that scene in place of `docs/media/demo.gif`.

## Scenes

| scene | what it records | the pages that show the picture |
|---|---|---|
| `app` | The program floc, over the layout of the dashboard that it holds, with the data source testdata. The title bar starts with `floc`, and it draws the form `corners` of its line. | [README](../../README.md), [the first page of the site](../index.md), [Watch this machine](../user/tutorials/watch-this-machine.md) |
| `built_in` | The program thunderbox with no file, on a terminal of 116 columns. It shows the dashboard inside it, which reads the data source testdata alone. The dashboard holds ten panels, one of each type and a second time series panel. The key `Tab` moves the selection over the ten panels. The key `Enter` collapses the row panel and expands it again. The status row ends with `enter fold` and `z full screen`. It also holds `,.i sort` before `z full screen` while the scene selects the table panel or the top panel (ADR 0206). | [The command line](../user/reference/command-line.md#two-programs) |
| `panel_embed` | The example that draws one panel. | [Put a panel inside your program](../user/tutorials/put-a-panel-inside-your-program.md), [Two ways into another program](../user/explanation/two-ways-into-another-program.md) |
| `full_embed` | The example that holds a whole dashboard. | [Put a dashboard inside your program](../user/tutorials/put-a-dashboard-inside-your-program.md), [Two ways into another program](../user/explanation/two-ways-into-another-program.md) |
| `own_source` | The example that holds a data source of its own. Its panels draw a made-up greenhouse. | [Write a data source of your own](../user/how-to/write-a-data-source-of-your-own.md) |
| `stack_none` | Two charts in one column, under no rule. | [Show one moment at the same column of each chart](../user/how-to/start-each-chart-of-a-stack-at-the-same-cell.md) |
| `stack_column` | The same two charts, under the rule `align = "column"`. | [Show one moment at the same column of each chart](../user/how-to/start-each-chart-of-a-stack-at-the-same-cell.md) |
| `variables` | The row of the variables, and the panels that a choice changes. | [Let a person select a value](../user/how-to/let-a-person-select-a-value.md) |
| `too_small` | A terminal that is too small for one panel of its dashboard. | [Read a dashboard on a small terminal](../user/how-to/read-a-dashboard-on-a-small-terminal.md), [Panels that the terminal cannot hold](../user/explanation/panels-that-the-terminal-cannot-hold.md) |
| `grid` | The grid panel alone, over the data source testdata. The panel draws 10 cells in 2 columns. Each cell holds the name of a core, two small charts, and two numbers. The digits of each number have the colour of its gradient, and the unit of each number is grey. Each character of a chart has the colour of its own value. | [Grid panel](../user/reference/panels/grid.md), [Show one row of small charts for each core](../user/how-to/show-one-row-of-small-charts-for-each-core.md) |
| `grid_borders` | Four grid panels over the data source testdata. Each panel draws 6 cells in 3 columns. The title of a panel names its keys of the field `border`. The panels draw the sketches B, D, F, and G of ADR 0125: lines between the columns with tees, lines between the columns and the rows, a box round each cell, and lines with a frame. | [Grid panel](../user/reference/panels/grid.md#lines-between-the-cells), [Show one row of small charts for each core](../user/how-to/show-one-row-of-small-charts-for-each-core.md#draw-lines-between-the-cells) |
| `rows` | The row panels, which collapse and expand. | [Group panels under row panels](../user/how-to/group-panels-under-row-panels.md), [Row panels and the place of a panel](../user/explanation/row-panels-and-the-place-of-a-panel.md) |
| `bits` | Two panels that draw one rate, the first in bytes and the second in bits. | [Show a rate in bits](../user/how-to/show-a-rate-in-bits.md) |
| `title_padding` | Three small panels. Each title stands between two square corners, under the rule `title_padding = "square"`. The title bar draws the form `square` of its line. | [Put a space or a corner beside each panel title](../user/how-to/put-a-space-or-a-corner-beside-each-panel-title.md) |
| `gradient` | Four charts of one series that colour each cell by its height. The first chart draws three bands, and the second chart draws a blend. The third chart holds 2 rows of cells, and it draws the two hot colours. The fourth chart holds one row of cells, and it draws the colour of each value. | [Colour a chart by its height](../user/how-to/colour-a-chart-by-its-height.md) |
| `diverging_chart` | One diverging chart. The download fills up from the zero line, and the upload fills down from it. | [Draw the download above and the upload below one line](../user/how-to/draw-the-download-above-and-the-upload-below-one-line.md) |
| `stacked_chart` | The file `dashboards/stacked.toml` over the data source testdata. The panel `cpu` at the left stacks the share of user code and the share of system code, and its legend names the two bands. The panel at the top right draws the same two series with no stack. The panel at the bottom right stacks three series. | [Stack the series of a chart](../user/how-to/stack-the-series-of-a-chart.md), [Time series panel](../user/reference/panels/timeseries.md#stacked-chart) |
| `strip` | The file `dashboards/strip.toml` over the data source testdata. The panel `machine` at the left holds three charts with the labels `100%`, `100°C`, and `800b/s`, and the line of each value axis stands in one column. The panel `small` at the top right shows its first chart and the note `1 chart does not fit.`. The panel `inside` draws its charts with the axis inside the plot. The scene then selects the panel `small` and presses `z`, so that panel shows both charts on the whole screen. | [Show several charts in one panel](../user/how-to/show-several-charts-in-one-panel.md), [Strip panel](../user/reference/panels/strip.md) |
| `half_bars` | Four bar gauge panels that draw the same four series. The first panel draws full bars. The other three panels state `bar = "half"`, `bar = "third"`, and `bar = "line"`. | [Draw thin bars with space between them](../user/how-to/draw-thin-bars-with-space-between-them.md), [Bar gauge panel](../user/reference/panels/bargauge.md) |
| `line_markers` | Three time series panels over the data source testdata. The first panel draws one series with a gradient, and the second panel draws two series. The third panel stacks two series, and it draws with braille while the other panels draw their lines. The scene presses the key `m` four times at once, so the program draws the arc line, and it presses the key `m` one more time for the heavy line. | [Time series panel](../user/reference/panels/timeseries.md) |
| `small_bars` | A grid panel of three small charts and a stat panel, over the data source testdata, on a terminal of 80 columns and 13 rows. The dashboard states the marker `block`, so the charts first draw the bars `▄` and `█`. The key `m` then selects the marker `line`, and the charts draw the eight bars from `▁` to `█`. The smallest number of each chart draws a bar with both markers. | [The dashboard file](../user/reference/dashboard-file.md#bars-of-a-small-chart) |
| `not_a_terminal` | The program with its standard output sent to a file. The program writes one message, and it draws no dashboard. | [The command line](../user/reference/command-line.md) |
| `unknown_option` | The program with an option that it does not know. The program writes one message to the error output, and it stops with the code 1. | [The command line](../user/reference/command-line.md) |
| `help` | The program with the option `--help`. The program writes the help text, and it stops. | [The command line](../user/reference/command-line.md) |
| `groups` | A dashboard of two panels over the data source testdata, on a terminal of 100 columns. The chart `network` states `group_by = "interface"`, and the queries of the network of testdata give it three made-up interfaces. The key `Tab` selects the chart, and the status row ends with `enter group`. The key `Enter` opens the menu of the groups over the chart, and the status row lists the keys of the menu. The down arrow and the key `Enter` show `eth0`, and the top border reads `network · eth0`. The menu opens again, and two more keys show `wlan0`. The chart states `legend_decimals = 0`, so the legend in its top border writes whole numbers, as `1Mi/s` and `294Ki/s` (ADR 0173). | [Show one network interface at a time](../user/how-to/show-one-network-interface-at-a-time.md) |
| `sort` | The panel `processes` of the built-in dashboard over the data source testdata, on a terminal of 100 columns. The key `Tab` selects the panel, and the status row ends with `,.i sort`. The panel starts in the lazy order of the column `lazy`. The key `.` puts the rows in order by `cputime` and then by `MemB`. The key `i` puts the smallest memory first, and the arrow of `MemB` turns to `▲`. The key `,` returns to `cputime` in its own direction and then to the lazy order of `lazy`. The arrow `▼` stands beside the header of the column that gives the order, and no header moves. The column `cputime` holds seconds, so its order puts the largest CPU time first. | [Sort the processes by memory](../user/how-to/sort-the-processes-by-memory.md) |
| `range_steps` | A dashboard of one time series panel over the data source testdata, on a terminal of 80 columns. The dashboard states `range_steps = ["1m", "5m", "15m", "1h", "1d"]`, and its time range starts at 5 minutes. The key `-` moves the title bar from `now-5m to now` to `now-15m`, `now-1h`, `now-1d`, and then `now-2d`, because 1 day is the widest step. The key `+` then moves it back to `now-1d`, `now-1h`, `now-15m`, `now-5m`, `now-1m`, and `now-30s`, because 1 minute is the narrowest step. The labels of the axis of time follow each width (ADR 0190). | [Choose the steps of the keys - and +](../user/how-to/choose-the-steps-of-the-keys-minus-and-plus.md) |
| `scroll` | A table panel of the cores and a top panel of the processes over the data source testdata, on a terminal of 100 by 12 cells. Each panel holds more rows than it shows, so it draws a scroll bar in its right border. Two steps of the wheel move the table panel up by 6 rows, and its borders count the rows above and below the view. A click on the button `▼` selects the top panel and moves it down by one row. The key `PgDn` shows its last page. A click selects the table panel, and the key `End` shows its newest rows again. | [See every row of a table panel or a top panel](../user/how-to/see-every-row-of-a-table-panel-or-a-top-panel.md), [Table panel](../user/reference/panels/table.md#rows-that-do-not-fit) |
| `range_row` | Two gauge panels side by side over the data source testdata, on a terminal of 80 columns and 6 rows. Each gauge has 2 rows inside its border. The left gauge states no field `range_row`, so its bar takes one row and the range row takes the other. The right gauge states `range_row = false`, so its bar takes both rows. | [Gauge panel](../user/reference/panels/gauge.md#range-row) |
| `column_ranges` | A table panel above a top panel, both of the processes of the data source testdata, on a terminal of 100 columns and 18 rows. Each panel states a gradient and the range 0 to 100. The table panel gives the columns `cpu` and `lazy` that range, and the field `ranges` gives the columns `cputime` and `MemB` ranges of their own. The program selects the table panel at the start, and the key `Tab` selects the top panel. The status row ends with `,.i sort`. The top panel colours the column `cpu` with the range 0 to 100, and the column `MemB`, which `ranges` names, with the range 0 to 4000000000. The key `.` puts its rows in order by `MemB`, and the second key `.` returns the order to `cpu`. No colour moves. | [Top panel](../user/reference/panels/top.md#range-of-the-gradient), [Table panel](../user/reference/panels/table.md#range-of-each-column) |
| `full_screen` | A dashboard of four panels over the data source testdata. The key `Tab` selects the chart `load`, and the key `z` shows it on the whole area of the panels. The key `Tab` then shows the gauge `memory`, and the key `Esc` shows every panel again. The status row ends with the hint `z full screen` in the dashboard, and it starts with `esc back` on the full screen. | [Show one panel on the whole screen](../user/how-to/show-one-panel-on-the-whole-screen.md) |
| `confirm_quit` | The scene draws the dashboard of the scene `full_screen` on a terminal of 80 columns. The status row starts with `q/esc quit`. The key `q` opens the dialog that asks the person to confirm the stop, and the charts behind the dialog still move. The key `n` closes the dialog, and the selection stays on its panel. The key `q` opens the dialog again, and the key `y` stops the program. | [The command line](../user/reference/command-line.md#dialog-that-confirms-the-stop) |
| `axis_inside` | Three time series panels over the data source testdata. The first two panels state the field `axis` with the value `inside` and `inside right`, and each states `time_labels = "none"`. The third panel states `axis = "inside"` and no `time_labels`, so it draws the time axis below its plot. The title of the third panel keeps the old name `inside with time`. | [Give a chart the room of its axis](../user/how-to/give-a-chart-the-room-of-its-axis.md) |
| `time_labels` | Four time series panels over the data source testdata. The first panel draws its time labels below the line of the axis of time. The second panel and the third panel state `time_labels = "in the line"`, with the axis `full` and the axis `inside`. The fourth panel states `axis = "inside"` and `time_labels = "inside"`, so its time axis stands over the last row of its plot. The title of a panel names its axis and the place of its labels. | [Give a chart the room of its axis](../user/how-to/give-a-chart-the-room-of-its-axis.md#write-the-time-labels-in-the-line) |
| `max_percentile` | Two time series panels over the data source testdata. They draw the query `swap.in` in a fixed window of two minutes. The first panel states no field `max_percentile`, and its axis ends at `16Mi/s`. The second panel states `max_percentile = 90`, and its axis ends at `8.3Mi/s`, which is 1.2 times the 90th percentile. Its usual values fill the plot, and its spike draws at the top. The top cells of the spike are white. The status row states that the panels hold the window. | [Repair a chart that one spike makes flat](../user/how-to/repair-a-chart-that-one-spike-makes-flat.md) |
| `past_the_top` | Three time series panels over the data source testdata, in the fixed window of the scene `max_percentile`. The panel at the left stacks three series under a top of 150%. The band of the top series fills the plot up to the top where the sum passes it. The panel at the top right fills two series with no stack under a top of 60%. The panel at the bottom right is a diverging chart with an end of 60% for each side, and both sides pass it. Each area fills up to the end of its axis, and no dot lies outside a plot (ADR 0192). | [Time series panel](../user/reference/panels/timeseries.md#a-value-past-an-end-of-the-axis) |
| `lazy` | The panel `processes` of the built-in dashboard over the data source testdata, in a fixed window that ends at 2026-01-09 03:57:32 UTC, on a terminal of 100 columns. The panel takes the lazy order of the column `lazy` (ADR 0195). The first six rows are calm, so the processes `indexer` and `player` move up above the process `compiler`, because each holds more than 10 percent in the column `cpu`. The status row draws the whole sentence of the held window. | [Top panel](../user/reference/panels/top.md#lift-of-the-lazy-order), [Keep the list of the processes still](../user/how-to/keep-the-list-of-the-processes-still.md) |
| `short_names` | The panels `user+system` and `network` of the built-in dashboard at five widths, over the data source testdata, in a fixed window of two minutes. Each target states the shorter names of the built-in dashboard. The top row reads `■sys  15% ■usr  14%` and `■in   0/s ■out  50/s`. The bottom row reads `■s ■u`, `■▼ ■▲`, and `■in ■out`. Each value takes the width of the widest text of its range (ADR 0166), so the third panel of the bottom row has no room for the triangles with the values. | [Time series panel](../user/reference/panels/timeseries.md#shorter-names-in-the-border) |
| `wrong_unit` | A dashboard with a panel that states the unit "byte". The program writes one message to the error output, and it stops with the code 1. | [Numbers and units](../user/reference/numbers-and-units.md) |
| `zero_refresh` | A dashboard that states `refresh = "0s"`. The program writes one message to the error output, and it stops with the code 1. | [The dashboard file](../user/reference/dashboard-file.md) |
| `threshold_chart` | A dashboard whose time series panel `cpu` states a `[[panel.threshold]]` table. The program writes one message to the error output, and it stops with the code 1. | [The dashboard file](../user/reference/dashboard-file.md) |
| `reduce_chart` | A dashboard whose time series panel `cpu` states `reduce = "max"`. The program writes one message to the error output, and it stops with the code 1. | [The dashboard file](../user/reference/dashboard-file.md) |
| `row_unit` | A dashboard whose row panel `details` states `unit = "percent"`. The program writes one message to the error output, and it stops with the code 1. | [The dashboard file](../user/reference/dashboard-file.md) |

The two scenes of the stack hold a dashboard of their own. The script writes
that dashboard to a file, and it gives the path of that file to the program.
The two dashboards differ in one line, which is the line that states the rule.

The scene `gradient` also holds a dashboard of its own. Its first two panels
draw the same wave on an axis from 0 to 100, so a reader compares the steps
with the blend. The first chart holds 7 rows of cells for 3 colours, so a reader
sees that the row that remains is red. Its third panel is low, so its chart holds 2 rows of cells for
3 colours. A reader sees there which colours a chart with few rows keeps. Its
fourth panel holds one row of cells, and a reader sees there that each character
takes the colour of its own value.

The scene `axis_inside` also holds a dashboard of its own. Its three panels
draw the same sine on the fixed axis from 0 to 100. A reader compares two forms
of the field `axis` with no time axis. A reader also sees the form `inside` with
the time axis below.

The scene `time_labels` holds the dashboard of the how-to guide that shows the
field `time_labels`. Its four panels draw the same sine on the fixed axis from
0 to 100. A reader compares the plot of the first panel with the three plots
that take the rows of the labels. The fourth plot hides its last row under the
time axis. The terminal holds 107 columns, so each panel keeps the width that
three panels had on 80 columns.

The scene `max_percentile` also holds a dashboard of its own. Its two panels
draw the query `swap.in` of the data source testdata. That query has the unit
`bytes/s` and no declared limit, as the rate of a network has. No query of
testdata holds a spike in every window. The values of `swap.in` pass the top of
the percentile in some windows only. The dashboard therefore names a fixed window
that holds one spike. The scene then draws the same spike each time.
[Architecture decision record 0157](adr/0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md)
states the rules of the field.

The scene `short_names` holds a dashboard of its own. It repeats the panels
`user+system` and `network` at five widths of the grid, on a terminal of 79
columns. Each legend in a border takes the first form that fits its panel, so
one frame shows five forms. The window stands still, so each run draws the same
numbers.
[Architecture decision record 0165](adr/0165-a-series-can-state-shorter-forms-of-its-legend-name.md)
states the rules of the shorter names.

The scene `not_a_terminal` holds the key `output` with the value `file`. The
script then sends the standard output of the program to a temporary file, and
the program keeps the pseudo-terminal for its error output. The script prints
the size of that file, and it returns 1 when the size is not 0.

The scenes `unknown_option` and `help` hold the key `args`, which is a list of
arguments. The script gives these arguments to the program before the path of
the dashboard. A scene that holds no `args` key gives the program the path of
the dashboard alone. Both scenes still hold a dashboard, so that the script
accepts them. The program stops before it reads that dashboard.

The scenes `wrong_unit`, `zero_refresh`, `threshold_chart`, `reduce_chart`, and
`row_unit` hold the key `file_name`. The script then writes the dashboard into a
new temporary directory, under that name. It starts the program inside that
directory, and it gives the program the bare file name. The message of the
program names that file name, so no temporary path reaches the picture. A scene
that holds no `file_name` key gets a temporary file with a random name.

## Rules of a picture

- **No picture shows data of the machine that records it.** Each scene reads
  the data source testdata, or data that its program makes itself. The script
  stops before it records a scene that runs `floc` with no dashboard, or a
  scene whose dashboard declares the data source `sysinfo`. The program
  `thunderbox` with no dashboard reads test data alone, so the script accepts
  it. The command `python3 scripts/record-demo.py --selftest` checks the
  guard. The `app` scene
  therefore draws the layout of the dashboard inside floc, with the data
  source testdata in place of `sysinfo`.
- **The font matters.** A recorder draws a box in place of each character that
  its font does not hold. Unifont and FreeMono both hold every braille
  character. DejaVu Sans Mono and JetBrains Mono hold none of them.
- **Each picture stays under 250 kilobytes.** `--fps-cap 10` holds the size
  down, and so does a short list of steps. No command measures a picture, so
  measure it yourself after you record a scene.
- **Each picture appears in one page or more of the user documentation.** The
  table above names each page. A new scene adds a row to that table, and its
  picture to each page that matches it.
