# ADR 0163: The time column of the table of the built-in dashboard keeps 8 cells

| field | value |
|---|---|
| Status | Superseded by [ADR 0177](0177-the-built-in-dashboard-shows-no-table-of-the-cores.md) |
| Recorded | 2026-12-08 |
| Source | new |
| Code | the panel `the most recent rows for each core` in `crates/thunderbox/src/default.toml` |
| Tests | `the_table_of_the_cores_shows_a_whole_time_when_the_machine_has_16_cores` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md) |

## Context

The owner added the line `widths = { time = 8 }` to the table `the most recent
rows for each core`. The table has one column for the time and one column for
each core. The column time had no width, so it was a flex column.

A flex column needs 4 cells at the least. A machine with 16 cores gives the
table 17 columns. At 110 columns of terminal, the flex columns shrink to that
smallest width, and the time column cuts the time.

## Decision

1. The table states `widths = { time = 8 }`. The column time keeps 8 cells,
   which is the width of `HH:MM:SS`.
2. The flex columns share the rest of the width.
3. A test draws the built-in dashboard with 16 cores at 110 columns. It
   asserts that the first row of data holds a whole `HH:MM:SS`.

## Consequences

- The test failed when the line was gone. The first row read
  `│16:2.  49%  66%  48%  67%  34%  40%  37%   │`.
- The scene `app` shows 4 cores. Its table draws the same widths with the line
  and without it, so the picture of that scene stays correct.
- The core columns of a machine with many cores can drop decimal places
  earlier, because the time column takes 8 cells.

## Designs that the project rejected

- **A flex time column (the form of before).** The column shrinks to 4 cells
  when the table holds many cores, and it cuts the time. The first row of the
  test above showed `16:2.`.
