# Show the local time

This guide makes a dashboard show the local time of the machine. A dashboard
shows each time of day in Coordinated Universal Time (UTC) by default. UTC is
the time of day at longitude 0, with no time zone. A time zone is the set of
rules that gives a place its local time.

## Add the field `clock`

1. Add the field `clock` at the top of the dashboard file, above the first
   table:

   ```toml
   title = "local time"
   clock = "local"
   ```

2. Run the program with your dashboard file.
3. Read the time now at the right end of the title bar. The text ends with the
   offset of the local time from UTC.

This dashboard file is a complete example. It reads the test data, so it needs
no other program:

```toml
title = "local time"
clock = "local"
refresh = "1s"

[time]
from = "now-5m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "wave"
kind = "timeseries"
grid = { x = 0, y = 0, w = 16, h = 8 }

[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "rows"
kind = "table"
grid = { x = 16, y = 0, w = 8, h = 8 }

[[panel.target]]
source = "test"
expr = "sine"
```

This title bar is an example at a width of 100 cells, on a machine that is 11
hours ahead of UTC:

```
local time  now-5m to now  refresh 1000 ms                                           01:03:22 +11:00
```

The offset `+11:00` states that the local time is 11 hours ahead of UTC. A
machine that is 3 hours and 30 minutes behind UTC shows `-03:30`.

## Find each local time on the screen

One field selects the clock of every time of day of the dashboard:

- The time now of the title bar is a local time.
- The time column of a table panel holds local times. The column `time` of the
  panel `rows` of the example shows them.
- Press `Left` to hold an earlier window. The window moves back by half of its
  width. The title bar then names the two moments of the window in local time:

  ```
  local time  00:55:52 to 01:00:52 +11:00  refresh 1000 ms                             01:03:22 +11:00
  ```

- The labels of the chart then hold local times, as `00:55:52` does. A chart
  that writes its labels in the line of the axis of time holds local times
  too.
- Press `z` to show the selected panel on the whole screen. That panel also
  holds local times.
- The status row names the same two moments, with the same offset:

  ```
  The panels hold 00:55:52 to 01:00:52 +11:00. Press f to follow the clock behind, or 0 to return.
  ```

A label of a chart and a cell of a table hold the time alone. The title bar and
the status row name the offset.

## Know where the program reads the time zone

The program reads the time zone of the machine one time, when it first draws a
local time. It reads these places in this order:

1. The environment variable `TZ`, when the machine sets it.
2. The file `/etc/localtime`, which Linux and macOS both hold.
3. No zone. The program then shows UTC, and the title bar writes the offset
   `+00:00`.

The variable `TZ` holds the name of a zone, as `Europe/Paris` does. This command
runs the program one time in that zone:

```
TZ=Europe/Paris thunderbox dashboard.toml
```

- The program reads the file of a named zone from the machine. It searches
  the directories `/usr/share/zoneinfo`, `/share/zoneinfo`, and `/etc/zoneinfo`.
- The variable can also hold the rules of a zone themselves, in the form that
  the C library reads. The text `AAA-10BBB,M10.1.0,M4.1.0/3` is an example. It
  names a standard time that is 10 hours ahead of UTC, and a daylight saving
  time from October to April. The program then needs no file.
- A variable `TZ` that names no zone gives UTC, and the program then does not
  read the file `/etc/localtime`. The title bar writes the offset `+00:00`.

## Know the limits of the field

- The offset belongs to each moment. Daylight saving time is a rule that moves
  the clock of a place forward for the summer. A place with that rule holds two
  offsets in one year, and a moment of July shows the offset of July.
  A window that holds a change of the offset writes both offsets, as in
  `02:30:00 +11:00 to 02:30:00 +10:00`.
- A change of the offset reaches the screen while the program runs. The program
  needs no restart for the start or the end of daylight saving time.
- The program reads the zone one time. Start the program again after you give
  the machine another time zone.
- A terminal of fewer than 5 rows holds no title bar. The sentence of the
  status row still names the offset of a held window.
- The labels that state a distance from the present moment, as `-5m`, do not
  change.
- Press `f` to make a held window follow the clock behind. The title bar then
  names each end as a distance from the present moment, as
  `now-6m to now-2m`. That text holds no time of day, so it is the same on
  each clock.
- The field changes the text on the screen alone. A moment in the table
  `[time]` of a dashboard file stays a count of milliseconds after the Unix
  epoch.
- A program that holds a dashboard gets the same field. The method
  `DashboardView::with_zone` of the crate `thunderbox-dashboard` gives the view
  another zone.

## Pages for the facts and the reasons

- [The dashboard file](../reference/dashboard-file.md#field-clock) states the
  field `clock`.
- [The command line](../reference/command-line.md#title-bar) states the texts of
  the title bar and of the status row.
- [Time ranges](../reference/time-ranges.md#clock-of-a-dashboard) states the
  form of each time of day.
- [Show an earlier window](show-an-earlier-window.md) gives the keys that hold a
  window.
- [ADR 0137](../../contributor/adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md)
  states the reason for each rule, and it names the library that reads the
  time zone.
