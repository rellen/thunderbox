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

## Show the time of another zone

1. Run the program with the name of the zone in the environment variable `TZ`:

   ```
   TZ=Europe/Paris thunderbox dashboard.toml
   ```

2. Read the offset at the right end of the title bar. A name that no zone has
   gives UTC, and the title bar then writes the offset `+00:00`.

The section
[Time zone of a local clock](../reference/time-ranges.md#time-zone-of-a-local-clock)
states where the program reads the zone, and the other forms of the variable.

## Know the limits of the field

- The program reads the zone one time. Start the program again after you give
  the machine another time zone. Daylight saving time moves the clock of a place
  forward for the summer. Its start and its end need no restart.
- The field changes the text on the screen alone. Write each fixed moment of the
  table `[time]` as a count of milliseconds after the Unix epoch on each clock.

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
