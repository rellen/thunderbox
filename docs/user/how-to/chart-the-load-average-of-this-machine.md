# Chart the load average of this machine

This guide adds a time series panel that draws the load average of this
machine. The load average is the mean count of the tasks that run or that wait
for a core. The data source `sysinfo` keeps it as three series:

- `load.1m`, the load average for 1 minute;
- `load.5m`, the load average for 5 minutes;
- `load.15m`, the load average for 15 minutes.

The title bar of the program shows the newest value of each, as
`load 1.52 1.34 1.20`. The built-in dashboard of floc draws no chart of the load. A
dashboard file of your own can draw one, and the store file keeps the history.

## Add the panel

1. Write this dashboard file. It declares the data source `sysinfo`, and it
   holds one time series panel with one target for each series:

   ```toml
   title = "load"
   refresh = "2s"

   [time]
   from = "now-1h"
   to = "now"

   [source.machine]
   kind = "sysinfo"
   history = "24h"

   [[panel]]
   title = "load average"
   kind = "timeseries"
   grid = { x = 0, y = 0, w = 24, h = 10 }
   decimals = 2
   min = 0.0

   [[panel.target]]
   source = "machine"
   expr = "load.1m"
   legend = "1m"
   [[panel.target]]
   source = "machine"
   expr = "load.5m"
   legend = "5m"
   [[panel.target]]
   source = "machine"
   expr = "load.15m"
   legend = "15m"
   ```

2. Run the program with the file:

   ```
   thunderbox load.toml
   ```

3. Read the chart. The three lines show the last hour. The line `1m` moves
   first after a change of the work of the machine, and the line `15m` moves
   last.

The program saves the samples to the store file of this machine, so a restart
keeps the chart. A store file that an earlier release of the program wrote
holds no series of the load. The chart then starts at the start of the new
program, and the other series keep their history.

## Choose the form of the numbers

The load average has no unit. The panel therefore writes each value as a plain
number, as it does for a series with no unit. The field `decimals = 2` writes
two decimal places, as the title bar does. A load of 317 then reads `317.00`,
and a load of 0.5 reads `0.50`.

The field `min = 0.0` keeps the bottom of the axis at 0. The panel takes the
top of the axis from the values, because a load average has no upper limit. A
machine with 10 cores is full at a load of 10, so a line above 10 shows tasks
that wait for a core.

## Read a long window

A window of 24 hours holds 86,400 samples of each series. The panel asks for
fewer points, so the data source divides the window into steps. Each step
keeps its largest sample. A spike of the load that lasts a few seconds
therefore stays in the chart of a whole day.

## A machine with no load average

Linux and macOS give a load average. A system that gives none adds no sample
to the three series. The panel then shows `no data`, and it never draws a
value of 0 for such a system. The page
[Sysinfo data source](../reference/data-sources/sysinfo.md#the-load-average)
states the rules.
