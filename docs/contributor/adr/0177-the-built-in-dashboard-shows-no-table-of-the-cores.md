# ADR 0177: The built-in dashboard shows no table of the cores

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | new |
| Code | `crates/thunderbox/src/default.toml`, `crates/thunderbox-dashboard/tests/app_scene.toml`, `crates/thunderbox-dashboard/tests/allocations.rs`, `scripts/record-demo.py` |
| Tests | `the_dashboard_inside_the_program_shows_every_type_of_panel` and `the_dashboard_inside_the_program_is_correct` in `crates/thunderbox/src/main.rs`; `the_panel_of_the_processes_holds_the_third_row_alone`, `each_panel_of_the_default_dashboard_stays_on_a_terminal_of_110_by_32_cells`, and `the_panel_of_the_processor_states_a_gradient_over_0_to_100` in `crates/thunderbox/tests/default_dashboard.rs`; the three budget tests of `crates/thunderbox-dashboard/tests/allocations.rs` |
| Related | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0163](0163-the-time-column-of-the-table-of-the-built-in-dashboard-keeps-8-cells.md), [ADR 0174](0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md) |

## Context

The built-in dashboard held a table panel with the title `the most recent rows
for each core`. The table stood at the left of the third row of the grid, and
it held 10 of the 24 columns of the grid. The panel `processes` held the other
14 columns. Each row of the table held one sample: the time, and the load of
each core as a whole percent.

The grid panel `core charts` stands in the fourth row. It draws one cell for
each core, and each cell holds the load of the core as a small chart and as a
whole percent. The table therefore showed the same numbers as the grid, and
the grid shows their history as a chart too.

The owner of the project asked on 2026-12-16 to remove the table. The table
does not give enough value next to the grid `core charts`.

## Decision

1. The built-in dashboard holds no table panel. It holds seven panels.
2. The panel `processes` holds the whole third row of the grid:
   `grid = { x = 0, y = 13, w = 24, h = 6 }`.
3. The test of the types of panel in `crates/thunderbox/src/main.rs` leaves the
   table panel out of its list. It asserts that no table panel stays, as it
   does for the stat panel and the gauge panel.
4. This record supersedes ADR 0163, which kept the time column of that table
   at 8 cells. It also replaces the part of item 7 of ADR 0108 that gave that
   table a gradient.

## Consequences

- The panel `processes` is 110 cells wide on a terminal of 110 columns. The
  columns `name` and `user` share the extra width in the ratio 3 to 1.
- The scene `app` no longer needs the data source `cores`. The file
  `app_scene.toml` loses that source and the change that pointed the table at
  it. The scene no longer selects the table with the key `Tab`.
- The budgets of the scene `app` fall from 8,481 to 8,174 and from 15,406 to
  14,686 allocations. The budget of the frame with a panel of each kind stays
  at 3,521, and that frame still holds a table panel.
- No scene and no file of `dashboards/` draws a table panel now. The reference
  page of the table panel shows its form in examples alone. The test of ADR
  0176 still counts a table panel in the frame of each kind.
- The top panel draws the same sheet as the table panel (ADR 0174). The
  program still shows that widget at each start.
- No panel of the built-in dashboard states a pattern on the query
  `cpu.cores` now. The test `the_default_dashboard_names_each_core_by_its_position`
  read the names of the table and of the grid `cores`. It now reads the grid
  alone. The tests of `legend.rs` in `thunderbox-core` cover a pattern.

## Measurements

The allocations of one frame, with the test of ADR 0176 and a counter of the
bytes that the test does not keep. macOS arm64, debug build:

| frame | allocations before | allocations after | bytes after, release 1.100.1 | bytes after, release 1.88.0 |
|---|---|---|---|---|
| the scene `app` on 110 by 32 cells | 8,481 | 8,174 | 1,610,394 | 1,610,466 |
| the scene `app` on 200 by 60 cells | 15,406 | 14,686 | 4,075,482 | 4,075,554 |
| a panel of each kind on 110 by 32 cells | 3,521 | 3,521 | 631,059 | 634,299 |

The panels that the renderer keeps, from a probe that called `places` of
`crates/thunderbox-dashboard/src/grid.rs` on the real built-in dashboard at a
width of 110 cells:

| terminal rows | before | after |
|---|---|---|
| 10 | 1 panel, 2 targets | 1 panel, 2 targets |
| 11 | 4 panels, 13 targets | 4 panels, 13 targets |
| 12 | 5 panels, 7 targets | 4 panels, 6 targets |
| 13 or more | 8 panels, 18 targets | 7 panels, 17 targets |

The check of section 4.3 of `CLAUDE.md`:

| change | tests that failed |
|---|---|
| Put the old `default.toml` back, with the table. | `the_dashboard_inside_the_program_is_correct`, `the_dashboard_inside_the_program_shows_every_type_of_panel`, `each_panel_of_the_default_dashboard_stays_on_a_terminal_of_110_by_32_cells`, `the_panel_of_the_processor_states_a_gradient_over_0_to_100`, and the two budget tests of the scene `app` |
| Give the panel `processes` its old place, `x = 10` and `w = 14`, with no table. | `the_panel_of_the_processes_holds_the_third_row_alone` |

The budget tests did not fail for the second change. A narrower panel
`processes` made the same count of allocations.

The picture `docs/media/demo.gif` of the scene `app` holds 165,528 bytes. The
old picture held 191,924 bytes, and the limit of ADR 0130 is 250,000 bytes.

## Designs that the project rejected

- **Keep the table.** The owner of the project measured no value in it next to
  the grid `core charts`. The table also cost 307 of the 8,481 allocations of a
  frame of the scene `app`.
- **Keep the table, and make it narrower.** The table showed one column for
  each core. A narrower table drops columns on a machine of many cores, and it
  still repeats the numbers of the grid.
- **Give the freed columns to a new panel.** The owner asked for a removal,
  and no other panel of the dashboard needs the room. The list of the
  processes shows more of each name in the wider panel.
