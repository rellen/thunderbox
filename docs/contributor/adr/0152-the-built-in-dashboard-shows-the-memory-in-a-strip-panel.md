# ADR 0152: The built-in dashboard shows the memory in a strip panel

| field | value |
|---|---|
| Status | Accepted. [ADR 0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md) replaces the rule for the charts of the panel `memory`. |
| Recorded | 2026-12-03 |
| Source | The owner of the project answered the questions Q4 to Q7 of the memory investigation on 2026-12-03. |
| Code | the panel `memory` in `crates/thunderbox/src/default.toml`, the scene `app` in `scripts/record-demo.py` |
| Tests | `the_panel_memory_is_a_strip_of_four_charts_in_the_place_of_the_gauge`, `the_panel_memory_shows_the_chart_ram_and_a_note_for_the_other_charts`, `the_full_screen_shows_every_chart_of_the_panel_memory_with_one_column`, `only_the_panel_user_and_system_and_the_chart_ram_stack_their_series`, `only_the_network_and_the_swap_traffic_diverge_with_the_way_out_below_the_zero_line`, and `only_the_panels_of_the_network_and_of_the_memory_state_the_short_form_of_a_count_of_bytes` in `crates/thunderbox/tests/default_dashboard.rs`; `the_dashboard_inside_the_program_shows_every_type_of_panel` in `crates/thunderbox/src/main.rs` |
| Related | [ADR 0010](0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md), [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) |

## Context

The user asked for the categories of the memory of Linux and macOS. The user
asked for stacked charts inside a single panel, with the value axes in one
column. ADR
0144 and ADR 0148 give the queries of the memory, and ADR 0149 gives the strip
panel. The built-in dashboard showed the memory as a gauge of the share in use,
from 0 to 100, with the colours of two thresholds.

The owner answered four questions of the investigation:

- Q4: the strip panel replaces the gauge `memory` alone, at the same size. The
  panel shows the first chart, `ram`, and a note for the other charts. The key
  `z` shows them all.
- Q5: the charts are `ram`, `swap`, `swap in and out`, and `pressure`. The
  pressure exists on Linux alone.
- Q6: the free memory is the empty space above the stack, and the total is the
  top of the axis.
- Q7: a chart with no series can leave, and the built-in panel states that
  form.

## Decision

1. The panel `memory` of the built-in dashboard is a panel of the kind
   `strip`. It takes the place and the size of the gauge:
   `grid = { x = 0, y = 7, w = 8, h = 6 }`.
2. The chart `ram` stacks `memory.bytes` (legend `used`) and `memory.cache`
   (legend `cache`). Its unit is `bytes`. The chart states no `max`, so the top
   of its axis is the total memory that the data source declares (ADR 0140,
   decision 6). The empty space above the stack is the free memory.
3. The chart `swap` draws `swap.bytes` (legend `used`) under the swap total that
   the data source declares.
4. The chart `swap in and out` draws `swap.in` above its zero line and
   `swap.out` below it. Its unit is `bytes/s`.
5. The chart `pressure` draws `memory.pressure` (legend `waits`), in percent.
6. The panel states `short = true`, so each count of bytes takes the short
   form, as `15.5Gi`. The chart `pressure` ignores the field.
7. The panel states `empty_chart = "leaves"`. macOS gives no swap traffic and
   no pressure, and a machine with no swap area gives no swap. Each such chart
   leaves, so one panel serves each system.
8. The chart `ram` states the weight 3, and each other chart takes the weight
   1. The chart `ram` then takes three of each six spare rows.
9. The labels of the axis of time stand below the line. In the place of the
   gauge, the panel holds 7 rows on a terminal of 110 by 32 cells. It then
   shows the chart `ram` with 2 rows of plot, and the note
   `3 charts do not fit.`. That is the answer to Q4.
10. The gauge leaves the built-in dashboard. The built-in dashboard then holds
    no gauge and no stat panel. The query `memory` of the data source `sysinfo`
    stays, because another dashboard can read it.

Each other rule of ADR 0010, ADR 0144, and ADR 0149 holds.

## Consequences

- A person reads the memory in use, the cache, and the free memory in one
  chart, against time, in place of one share.
- The colours of the thresholds at 70 and 90 percent leave with the gauge. The
  height of the stack against the total shows the same fact.
- The key `z` shows each chart. On Linux the full screen shows four charts,
  and on macOS it shows `ram` and `swap`.
- The test of the built-in dashboard lists the kinds of panel that the
  dashboard shows. The gauge left that list, and the strip panel joined it.
- The picture `docs/media/demo.gif` of the scene `app` shows the new panel.
- On macOS, `memory.bytes` holds the memory of programs, the wired memory, and
  the compressed memory (ADR 0148). The chart `ram` draws that sum as one band.
  The three parts stay for a later decision.

## Measurements

**The red run.** The tests came first. 7 tests failed against the built-in
dashboard of before: 6 tests of `tests/default_dashboard.rs` and the test of
the kinds of panel of `main.rs`. After the change, each passes.

**The test check.** A reader took each rule out of the file
`default.toml` in turn and ran `cargo test -p thunderbox --no-fail-fast`. Each
rule failed at least one test:

| rule taken out | tests that failed |
|---|---|
| the panel is a strip panel | 41 |
| the panel stands in the place of the gauge | 2 |
| a chart with no series leaves | 1 |
| the panel states the short form | 1 |
| the chart `ram` stacks | 3 |
| the chart `ram` takes the most rows | 1 |
| the way out draws below the zero line | 1 |
| the chart `ram` draws the memory in use and the cache | 4 |
| the chart `pressure` reads the pressure | 1 |
| the charts keep their titles and their order | 2 |

**The panel in its place.** The test
`the_panel_memory_shows_the_chart_ram_and_a_note_for_the_other_charts` draws
the built-in dashboard over the data source testdata, in the area of the panels
of the scene `app` (110 by 30 cells). The numbers are invented:

```
╭memory────────────────────────────╮
│         │ram ■cache ■used        │
│     16Gi│⣀⣀⣀⣠⣄⣀⣀⣀⣀⣀⣄⣀⣀⣀⣤⣤⣤⣤⣤⣶⣤⣤⣄⡀│
│        0│⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡇│
│         └────────────────────────│
│       -2m           -1m       now│
╰──────────────3 charts do not fit.╯
```

**The picture.** The scene `app` records the built-in dashboard over testdata.
The picture `docs/media/demo.gif` holds 206,557 bytes, and the limit of ADR
0130 is 250,000 bytes. It held 207,668 bytes with the gauge.

## Designs that the project rejected

- **The gauge, and a strip panel in another place.** The owner chose to
  replace the gauge alone (Q4), so the built-in dashboard keeps its layout.
- **The time labels in the line of the axis of time.** The axis then takes 1
  row, and the panel of 7 rows shows `ram` and `swap` with 1 row of plot each.
  A stack of two bands in 1 row of braille shows little, and the owner asked
  for the first chart and a note.
- **The free memory as a band of the stack.** The owner chose the empty space
  above the stack (Q6). A third band would also hide the top of the axis.
- **The weight 2 for the chart `ram`.** On the full screen of 110 by 30 cells
  the chart then takes 8 rows of plot, against 10 with the weight 3. The chart
  `ram` holds the most facts of the four.
