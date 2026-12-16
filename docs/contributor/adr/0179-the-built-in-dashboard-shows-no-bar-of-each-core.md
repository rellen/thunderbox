# ADR 0179: The built-in dashboard shows no bar of each core

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | A request of the owner of the project, on 2026-12-16. |
| Code | `crates/thunderbox/src/default.toml`, `crates/thunderbox-dashboard/tests/app_scene.toml`, `crates/thunderbox-dashboard/tests/allocations.rs`, `scripts/record-demo.py` |
| Tests | `the_dashboard_inside_the_program_shows_every_type_of_panel` and `the_dashboard_inside_the_program_is_correct` in `crates/thunderbox/src/main.rs`; `the_panels_memory_and_network_hold_the_second_row_in_equal_halves`, `each_panel_of_the_default_dashboard_stays_on_a_terminal_of_110_by_32_cells`, `the_default_dashboard_names_each_core_by_its_position`, `the_panel_network_draws_its_time_axis_on_its_zero_line_at_the_size_of_the_scene_app`, `the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app`, `the_panel_network_keeps_its_time_axis_on_its_zero_line_while_it_shows_a_group`, `the_panel_memory_shows_the_charts_ram_and_swap_and_a_note_for_the_other_chart`, `the_panel_memory_is_a_strip_of_three_charts_in_the_place_of_the_gauge`, `each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal`, and `the_legends_and_the_header_of_ram_keep_their_form_at_each_moment_of_the_scene_app` in `crates/thunderbox/tests/default_dashboard.rs`; the two budget tests of the scene `app` in `crates/thunderbox-dashboard/tests/allocations.rs` |
| Related | [ADR 0121](0121-a-part-of-a-grid-can-draw-a-bar-and-the-built-in-panel-cores-is-a-grid.md), [ADR 0132](0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md), [ADR 0146](0146-a-bar-of-a-grid-that-is-too-thin-leaves-the-cell.md), [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md), [ADR 0173](0173-a-panel-can-write-its-legend-values-as-whole-numbers-of-at-most-three-digits.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0177](0177-the-built-in-dashboard-shows-no-table-of-the-cores.md) |

## Context

The built-in dashboard held a grid panel with the title `cores`. It stood in the
middle of the second row, between the panels `memory` and `network`, and it held
8 of the 24 columns of the grid. Each cell of the grid held the name of a core,
a bar, and the load as a whole percent. The cells filled a column from the top
before they started the next column, and the panel took up to three columns.

The grid panel `core charts` stands in the fourth row. It draws one cell for
each core, and each cell holds the load of the core as a small chart and as a
whole percent. The panel `cores` therefore showed the same numbers as the grid
`core charts`, and the grid shows their history as a chart too.

The owner of the project asked on 2026-12-16 to remove the panel `cores`. The
owner stated that the panel gives no value over the panel `core charts`. The
owner did not state a layout for the second row. The layout below is a decision
of the person who made the change, and a later record can change it.

## Decision

1. The built-in dashboard holds no panel `cores`. It holds six panels. It still
   holds one grid panel, which is `core charts`.
2. The panel `memory` holds the left half of the second row, and the panel
   `network` holds the right half:
   - `memory`: `grid = { x = 0, y = 7, w = 12, h = 6 }`
   - `network`: `grid = { x = 12, y = 7, w = 12, h = 6 }`

   The second row then holds two panels of equal width. No column of the row
   stays empty.
3. The comments of `default.toml` that named the panel `cores` leave. The
   comment of the panel `core charts` no longer states that the panel `cores`
   draws no line.
4. The test of the types of panel in `crates/thunderbox/src/main.rs` still
   lists the grid panel, because the panel `core charts` is a grid. Its comment
   states that the panel `cores` left the dashboard.
5. This record replaces item 6 of ADR 0121, which made the built-in panel
   `cores` a grid with a bar part. It replaces no other item of ADR 0121. A grid
   part can still draw a bar (items 1 to 5 and 7 of ADR 0121), and the bar gauge
   panel stays (item 8). ADR 0121 therefore keeps its status. ADR 0132 and ADR
   0146 keep their status too. The rules of the plan of the columns and of the
   thin bar live in the grid panel, and not in the dashboard.

## Consequences

- The panels `memory` and `network` are 53 and 55 cells wide on a terminal of
  110 columns. They were 36 and 37 cells wide.
- The legend of the panel `network` shows the names with the values on 110
  columns, for example `■in  56/s ■out  82/s`. It showed the triangles and the
  values before. A terminal of 44 columns still gives the legend `■▼ ■▲`, and
  a terminal of 54 columns gives the legend `■in ■out`. The tests that read
  these forms now draw the panel at the width that gives the old size.
- The header of the chart `ram` lists the names of the four bands on 110
  columns: `ram ■cache ■compressed ■wired ■apps`. It showed the sum and the
  total (`ram 9.4Gi of 16Gi`) before. A terminal of 72 columns gives the panel
  36 cells and the old form. The tests read both forms.
- The scene `app` presses the key `Tab` one time less, because the selection
  does not stop at the panel `cores`.
- No panel of the built-in dashboard draws a bar part now. The `half_bars`
  scene and the how-to guide "Show one row of small charts for each core" still
  show the bar. The guide keeps the panel as an example that a person writes
  in a dashboard file.
- Ten tests that drew the panel `cores` left with it. Five tests read the
  columns, the cell, and the gradient of the panel. Five tests read the balance
  of its columns and its bars. The grid panel keeps its own tests of these
  rules in `thunderbox-widgets`.
- The test `the_default_dashboard_names_each_core_by_its_position` reads the
  first frame of the grid `core charts`, which holds the target `load`.

## Measurements

The allocations of one frame, with the test of ADR 0176 and a counter of the
bytes that the test does not keep. macOS arm64, debug build. The bytes are the
bytes of the counted frame, which is the second draw:

| frame | allocations before | allocations after | bytes after, release 1.100.1 | bytes after, release 1.88.0 |
|---|---|---|---|---|
| the scene `app` on 110 by 32 cells | 8,174 | 8,110 | 1,762,287 | 1,762,359 |
| the scene `app` on 200 by 60 cells | 14,686 | 15,089 | 4,564,773 | 4,564,845 |
| a panel of each kind on 110 by 32 cells | 3,521 | 3,521 | 631,059 | 634,299 |

The count of the two releases was equal for each frame. The count on 200 by 60
cells rose, and the bytes of the two scenes rose too. The wider panels `memory`
and `network` draw more cells and more text. Nobody measured that cause. ADR 0177 gave 1,610,394 and
4,075,482 bytes for release 1.100.1 before this change.

The panels that the renderer keeps, from a probe that called `places` of
`crates/thunderbox-dashboard/src/grid.rs` on the real built-in dashboard at a
width of 110 cells. The probe is not part of the code:

| terminal rows | before | after |
|---|---|---|
| 10 | 1 panel, 2 targets | 1 panel, 2 targets |
| 11 | 4 panels, 13 targets | 3 panels, 12 targets |
| 12 | 4 panels, 6 targets | 4 panels, 6 targets |
| 13 or more | 7 panels, 17 targets | 6 panels, 16 targets |

On 12 rows the renderer drops the panels `memory` and `network`, and it keeps
`cpu`, `user+system`, `processes`, and `core charts`.

The check of section 4.3 of `CLAUDE.md`:

| change | tests that failed |
|---|---|
| Put the old `default.toml` back, with the panel `cores`. | `the_dashboard_inside_the_program_is_correct`, `each_panel_of_the_default_dashboard_stays_on_a_terminal_of_110_by_32_cells`, `the_default_dashboard_names_each_core_by_its_position`, `the_panels_memory_and_network_hold_the_second_row_in_equal_halves`, `the_panel_memory_is_a_strip_of_three_charts_in_the_place_of_the_gauge`, `the_panel_memory_shows_the_charts_ram_and_swap_and_a_note_for_the_other_chart`, `the_panel_network_draws_its_time_axis_on_its_zero_line_at_the_size_of_the_scene_app`, `the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app`, `the_panel_network_keeps_its_time_axis_on_its_zero_line_while_it_shows_a_group`, `each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal`, `the_legends_and_the_header_of_ram_keep_their_form_at_each_moment_of_the_scene_app`, and the two budget tests of the scene `app` |
| Keep the panel out, and give `memory` and `network` their old places, `x = 0` and `x = 16` with `w = 8`. | `the_panels_memory_and_network_hold_the_second_row_in_equal_halves`, `the_panel_memory_is_a_strip_of_three_charts_in_the_place_of_the_gauge`, `the_panel_memory_shows_the_charts_ram_and_swap_and_a_note_for_the_other_chart`, `the_panel_network_draws_its_time_axis_on_its_zero_line_at_the_size_of_the_scene_app`, `the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app`, `the_panel_network_keeps_its_time_axis_on_its_zero_line_while_it_shows_a_group`, `each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal`, `the_legends_and_the_header_of_ram_keep_their_form_at_each_moment_of_the_scene_app`, and the two budget tests of the scene `app` |

The picture `docs/media/demo.gif` of the scene `app` holds 151,233 bytes. The
old picture held 165,528 bytes, and the limit of ADR 0130 is 250,000 bytes.

## Designs that the project rejected

- **Keep the panel `cores`.** The owner of the project asked for the removal.
  The panel repeated the numbers of the grid `core charts`.
- **Leave the 8 freed columns empty.** The panels `memory` and `network` would
  keep their old size, and the middle of the second row would show nothing. An
  empty block of 8 columns uses the screen worse than a wider panel does.
- **Give the freed columns to one panel only.** One panel would then be wider
  than the other. Nothing in the data of the two panels gives a reason to
  prefer one of them. Equal halves treat both panels in the same way.
