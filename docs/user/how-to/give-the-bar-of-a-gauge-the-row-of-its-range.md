# Give the bar of a gauge the row of its range

This guide gives the range row of a gauge panel to its bar. A meter of a gauge
holds a range row below the bar. That row writes the smallest value of the
range at the left, and the largest value at the right. A gauge with 2 rows
inside its border then gives one row to the bar and one row to the range.

A gauge that shows a percent from 0 to 100 often needs no range row, because a
reader knows the two ends already. The field `range_row` removes the row, and
the bar takes it.

## Remove the range row

1. Find the gauge panel in your dashboard file. The kind of the panel must be
   `gauge`.
2. Add the line `range_row = false` to the panel.
3. Run the program with your dashboard file.

This dashboard file reads the test data, so it needs no server. The two gauges
read the same query, and each has 2 rows inside its border. The first gauge
states no field, and the second gauge states `range_row = false`:

```toml
title = "meters"
refresh = "1s"

[source.test]
kind = "testdata"

[[panel]]
title = "with the range row"
kind = "gauge"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 12, h = 4 }

[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "range_row = false"
kind = "gauge"
unit = "percent"
min = 0
max = 100
range_row = false
grid = { x = 12, y = 0, w = 12, h = 4 }

[[panel.target]]
source = "test"
expr = "sine"
```

Run the program in a terminal of 6 rows to see both gauges with 2 rows inside
the border. The first row of the terminal holds the title bar, and the last
row holds the status row. The first gauge draws a bar of one row and the range
row below it. The second gauge draws a bar of two rows. The page
[Gauge panel](../reference/panels/gauge.md#range-row) shows a picture of this
dashboard.

## Know the limits

- Only a gauge panel reads the field `range_row`. The program rejects the
  field on a panel of another kind, with the value `true` or `false`.
- A gauge that states `range_row = true`, and a gauge that states no field,
  draw the range row.
- The field changes no other part of a meter. A gauge of two series or more
  still draws the name of each series above its bar, when the meter holds 2
  rows or more.
- A gauge that states the field shows no number for the two ends of its range.
  Add the field only when a reader knows the range.

## Pages for the facts and the reasons

- [Gauge panel](../reference/panels/gauge.md#range-row) states each rule of
  the range row.
- [The dashboard file](../reference/dashboard-file.md) lists the field
  `range_row` in the table of the panel fields.
- [Architecture decision record 0199](../../contributor/adr/0199-a-gauge-can-hide-its-range-row-and-give-the-row-to-the-bar.md)
  states why the field is a boolean that only a gauge reads.
