# The user documentation of thunderbox

This folder holds the documentation for a person who uses thunderbox. The
documentation has four kinds, and each kind answers a different need:

| kind | the need that it answers | folder |
|---|---|---|
| tutorial | "Teach me thunderbox, one step after another." | [tutorials](tutorials) |
| how-to guide | "I have a task. Show me the steps." | [how-to](how-to) |
| reference | "Give me the exact facts of one part." | [reference](reference) |
| explanation | "Tell me why thunderbox works in this way." | [explanation](explanation) |

This division follows Diátaxis, which is a method that divides documentation by
the need of the reader. A person who contributes to thunderbox reads
[the contributor documentation](../contributor/README.md) as well.

## Tutorials

| page | what you learn |
|---|---|
| [Watch this machine](tutorials/watch-this-machine.md) | Run the program, read each panel, and find the busiest process. |
| [Write your first dashboard](tutorials/write-your-first-dashboard.md) | Write a dashboard file over the test data, and run it. |
| [Read a Prometheus server](tutorials/read-a-prometheus-server.md) | Connect a dashboard to a Prometheus server. |
| [Put a panel inside your program](tutorials/put-a-panel-inside-your-program.md) | Draw one thunderbox panel in a program that holds its own data. |
| [Put a dashboard inside your program](tutorials/put-a-dashboard-inside-your-program.md) | Run a whole dashboard inside a program that owns its terminal. |

## How-to guides

| page | the task |
|---|---|
| [Install thunderbox](how-to/install-thunderbox.md) | Install the program with Cargo or with Nix. |
| [Show the busiest processes](how-to/show-the-busiest-processes.md) | Add a top panel that lists the processes of a machine. |
| [Sort the processes by memory](how-to/sort-the-processes-by-memory.md) | Put the rows of a top panel or a table panel in order by another column while the program runs. |
| [See every row of a table panel or a top panel](how-to/see-every-row-of-a-table-panel-or-a-top-panel.md) | Move the rows with the wheel, the scroll bar, and the keys `PgUp`, `PgDn`, `Home`, and `End`. |
| [Keep the list of the processes still](how-to/keep-the-list-of-the-processes-still.md) | Put the processes in the lazy order of btop, and change the limits of its lift. |
| [Show one row of small charts for each core](how-to/show-one-row-of-small-charts-for-each-core.md) | Add a grid panel that draws one cell for each core. |
| [Chart the load average of this machine](how-to/chart-the-load-average-of-this-machine.md) | Add a time series panel that draws the series `load.1m`, `load.5m`, and `load.15m`. |
| [Group panels under row panels](how-to/group-panels-under-row-panels.md) | Add row panels, and collapse them. |
| [Let a person select a value](how-to/let-a-person-select-a-value.md) | Add a variable, and refer to it in a query. |
| [Name each series](how-to/name-each-series.md) | Write a pattern in the `legend` field. |
| [Convert an input unit into bytes](how-to/convert-an-input-unit-into-bytes.md) | Add the field `input` to a target. |
| [Show a rate in bits](how-to/show-a-rate-in-bits.md) | Write a count of bytes in bits, with the field `bits`. |
| [Colour a value that reaches a bound](how-to/colour-a-value-that-reaches-a-bound.md) | Add thresholds to a panel. |
| [Colour a chart by its height](how-to/colour-a-chart-by-its-height.md) | Add a gradient to a time series panel. |
| [Colour a number by its value](how-to/colour-a-number-by-its-value.md) | Add a gradient to a panel of numbers. |
| [Draw the download above and the upload below one line](how-to/draw-the-download-above-and-the-upload-below-one-line.md) | Add the field `below` to a target of a time series panel. |
| [Stack the series of a chart](how-to/stack-the-series-of-a-chart.md) | Add the field `stack_series` to a time series panel, so each series stands on top of the series before it. |
| [Show several charts in one panel](how-to/show-several-charts-in-one-panel.md) | Add a strip panel, which draws several charts with one column for each value axis. |
| [Draw thin bars with space between them](how-to/draw-thin-bars-with-space-between-them.md) | Give a bar gauge panel bars that are thinner than a row. |
| [Give the bar of a gauge the row of its range](how-to/give-the-bar-of-a-gauge-the-row-of-its-range.md) | Add the field `range_row` to a gauge panel, so the bar takes the row of the two ends of the range. |
| [Show an earlier window](how-to/show-an-earlier-window.md) | Move and scale the time range with the keys. |
| [Choose the steps of the keys - and +](how-to/choose-the-steps-of-the-keys-minus-and-plus.md) | Add the field `range_steps` to the dashboard, so the keys `-` and `+` move the width along your own steps. |
| [Show one panel on the whole screen](how-to/show-one-panel-on-the-whole-screen.md) | Show the selected panel alone with the key `z`, and return with `Esc`. |
| [Show one network interface at a time](how-to/show-one-network-interface-at-a-time.md) | Add the field `group_by` to a time series panel. Choose a group with the key `Enter`. |
| [Show the local time](how-to/show-the-local-time.md) | Add the field `clock` to the dashboard. |
| [Keep, move, or turn off the history](how-to/keep-move-or-turn-off-the-history.md) | Keep the samples of this machine after a restart, choose the folder of the store file, or keep the samples in memory alone. |
| [Log this machine while no dashboard runs](how-to/log-this-machine-while-no-dashboard-runs.md) | Start a logger now and at each login with the option `--install-logger`, and remove it with `--remove-logger`. |
| [Give a chart the room of its axis](how-to/give-a-chart-the-room-of-its-axis.md) | Add the field `axis` to a time series panel. |
| [Start each chart of a stack at the same cell](how-to/start-each-chart-of-a-stack-at-the-same-cell.md) | Use the rule `align = "column"`. |
| [Put a space or a corner beside each panel title](how-to/put-a-space-or-a-corner-beside-each-panel-title.md) | Add the field `title_padding` to the dashboard. |
| [Show two data sources on one dashboard](how-to/show-two-data-sources-on-one-dashboard.md) | Declare two data sources, and read both. |
| [Give the Prometheus source a CA file](how-to/give-the-prometheus-source-a-ca-file.md) | Repair the error `No CA certificates were loaded from the system`. |
| [Change the glyph of a chart](how-to/change-the-glyph-of-a-chart.md) | Select the marker that draws a point. |
| [Read a dashboard on a small terminal](how-to/read-a-dashboard-on-a-small-terminal.md) | Understand the panels that thunderbox drops. |

## Reference

| page | the facts |
|---|---|
| [The command line](reference/command-line.md) | The arguments, the options, the keys, and the status row. |
| [The dashboard file](reference/dashboard-file.md) | Every table and every field of a dashboard file. |
| [Panels](reference/panels/README.md) | Each kind of panel, and the fields that it reads. |
| [Data sources](reference/data-sources/README.md) | Each data source, its queries, and its options. |
| [Numbers and units](reference/numbers-and-units.md) | The units, the scales and the form in bits of a count of bytes, the input unit, the decimal places, the steps that reduce a column, and the thresholds. |
| [Time ranges](reference/time-ranges.md) | The form of a moment and of a duration. |
| [Variables](reference/variables.md) | The fields of a variable, and the form of a reference. |
| [Legend patterns](reference/legend-patterns.md) | The form of a pattern that names a series. |
| [Crates](reference/crates.md) | The crates that a program uses to hold thunderbox. |
| [The Nix flake](reference/nix-flake.md) | Each output of the flake. |

## Explanations

| page | the question that it answers |
|---|---|
| [How thunderbox works](explanation/how-thunderbox-works.md) | How do a dashboard, a data source, a frame, and a panel fit together? |
| [Why each panel asks for its own points](explanation/why-each-panel-asks-for-its-own-points.md) | Why does a narrow panel ask for fewer points? |
| [Time range and the window](explanation/the-time-range-and-the-window.md) | What does a label of the axis of time state? |
| [Panels that the terminal cannot hold](explanation/panels-that-the-terminal-cannot-hold.md) | Why does a panel disappear on a small terminal? |
| [Row panels and the place of a panel](explanation/row-panels-and-the-place-of-a-panel.md) | Why does a row panel hold panels by their place? |
| [Two ways into another program](explanation/two-ways-into-another-program.md) | When does a program use the widgets alone, and when the whole dashboard? |
