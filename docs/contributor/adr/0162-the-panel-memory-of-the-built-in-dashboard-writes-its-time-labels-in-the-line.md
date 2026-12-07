# ADR 0162: The panel memory of the built-in dashboard writes its time labels in the line

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-07 |
| Source | new |
| Code | the panel `memory` in `crates/thunderbox/src/default.toml` |
| Tests | `only_the_panels_cpu_and_user_and_system_and_memory_state_the_time_labels_in_the_line`, `the_panel_memory_writes_its_time_labels_in_the_line_of_its_axis_of_time`, and `the_panel_memory_shows_the_charts_ram_and_swap_and_a_note_for_the_other_chart` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0152](0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md), [ADR 0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md) |

## Context

The owner looked at the panel `memory` in a real terminal. The owner wrote
`memory x-axis labels can be inline with axis`, and gave the form
`--- -1m ---`.

The panel `memory` is a strip panel. Only its last chart draws the axis of
time (ADR 0149). The panel stated no `time_labels`, so the labels `-2m`,
`-1m`, and `now` stood in a row below the line. That row cost one of the 6
rows of the panel. The panels `cpu` and `user+system` already write their
labels in the line (ADR 0142).

A reader drew the panel at the size of the scene `app` with the field. A strip
panel accepts the field and draws the labels in the line, so no new feature is
needed.

## Decision

1. The panel `memory` of the built-in dashboard states
   `time_labels = "in the line"`, with the same comment as the panel `cpu`.
2. The last chart of the strip writes its labels in the line of its axis of
   time. The row below the line belongs to the plots of the panel.
3. No other panel changes.

## Consequences

- The panel of 6 rows gains one row. At the size of the scene `app` it now
  draws the charts `ram` and `swap`, and its note reads `1 chart does not
  fit.`. It drew the chart `ram` and the note `2 charts do not fit.` before.
- The line of the axis reads `└ -2m ───── -1m ─────── now`. The labels hold
  the same texts as before.
- The records ADR 0152 and ADR 0153 show the panel with the old form. Each
  record keeps its decision, and this record changes the screen only.
- A later change to the number of rows of the panel must keep the test of the
  line.

## Designs that the project rejected

- **The labels below the line (the form of before).** The labels take one row
  of a panel of 6 rows. The chart `swap` did not fit beside the chart `ram`,
  and the note counted 2 charts.
