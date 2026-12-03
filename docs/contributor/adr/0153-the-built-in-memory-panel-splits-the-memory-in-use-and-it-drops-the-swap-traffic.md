# ADR 0153: The built-in memory panel splits the memory in use, and it drops the swap traffic

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | The owner of the project answered "Drop it, split ram on macOS" on 2026-12-03. |
| Code | the panel `memory` in `crates/thunderbox/src/default.toml`; `parse_meminfo` and `split_of_used` in `crates/thunderbox-source-sysinfo/src/memory.rs`; `MemoryNumbers::with_meminfo`, `record_memory`, and `Sampler::read_memory` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `memory_apps`, `memory_compressed`, and `memory_wired` in `crates/thunderbox-source-testdata/src/lib.rs` |
| Tests | `the_panel_memory_is_a_strip_of_three_charts_in_the_place_of_the_gauge`, `the_built_in_dashboard_holds_no_chart_of_the_swap_traffic`, `the_chart_ram_stacks_apps_wired_compressed_and_cache_from_the_bottom`, `no_target_of_the_chart_ram_counts_a_byte_two_times`, `only_the_network_diverges_with_the_way_out_below_the_zero_line`, `the_panel_memory_shows_the_chart_ram_and_a_note_for_the_other_charts`, `the_full_screen_shows_every_chart_of_the_panel_memory_with_one_column`, and `on_the_full_screen_the_chart_ram_takes_more_rows_than_each_other_chart` in `crates/thunderbox/tests/default_dashboard.rs`; `the_text_of_meminfo_gives_the_anonymous_pages_and_the_zswap_in_bytes`, `a_text_of_meminfo_with_no_zswap_line_gives_a_zswap_of_zero`, `a_text_of_meminfo_with_no_anonymous_pages_gives_nothing`, `a_name_that_only_starts_like_a_line_of_meminfo_is_not_that_line`, `a_line_of_meminfo_that_is_not_a_number_gives_nothing`, `the_programs_and_the_compressed_memory_leave_the_rest_of_the_memory_in_use_as_wired`, `split_of_used_cuts_programs_above_the_memory_in_use_and_leaves_nothing_for_the_other_parts`, `split_of_used_cuts_a_zswap_above_what_the_programs_leave`, and `the_three_parts_add_up_to_the_memory_in_use_for_every_input` in `crates/thunderbox-source-sysinfo/src/memory.rs`; `numbers_with_a_split_add_a_sample_for_each_part`, `record_memory_cuts_a_split_above_the_memory_in_use_in_the_order_programs_wired_compressed`, `a_memory_in_use_above_the_total_cuts_the_parts_to_the_total`, and `numbers_with_the_meminfo_of_linux_hold_a_split_of_the_memory_in_use` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `the_meminfo_of_linux_gives_three_parts_that_add_up_to_the_memory_in_use` and `on_this_machine_the_parts_answer_and_the_layers_add_up` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `the_three_parts_of_the_memory_in_use_add_up_to_the_memory_in_use_at_each_point` and `the_three_parts_move_on_their_own_and_differ_from_the_other_signals` in `crates/thunderbox-source-testdata/src/lib.rs` |
| Related | [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md), [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0152](0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md) |

## Context

The owner asked why the chart `swap in and out` of the built-in memory panel
matters. The answer: the swap traffic shows that a machine is short of memory
now. On Linux the chart `pressure` shows the same fact more directly. macOS
has no pressure number, and it compresses memory before it swaps. The
compressed memory therefore shows the first stage of a shortage on macOS.

The owner chose to remove the chart `swap in and out`, and to let the chart
`ram` show the bands of Activity Monitor: apps, wired, compressed, and cache.

[ADR 0152](0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md)
stacks `memory.bytes` and `memory.cache` in the chart `ram`. On macOS,
`memory.bytes` is the sum of three parts (ADR 0148), so the chart draws that sum
as one band. The data source `sysinfo` gave the three parts on macOS alone, and
the data source testdata gave none.

One file serves both systems. The stack must therefore be right on Linux and on
macOS, and it must not count a byte two times.

## Decision

1. The panel `memory` loses the chart `swap in and out` and its two targets.
   The queries `swap.in` and `swap.out` stay in the data sources and in their
   documents. The built-in dashboard then holds no chart that draws below a zero
   line, except the chart of the network.
2. The chart `ram` stacks four targets, and no other target. From the bottom
   they are `memory.apps`, `memory.wired`, `memory.compressed`, and
   `memory.cache`. The legends are `apps`, `wired`, `compressed`, and `cache`.
   The top of the stack is the memory in use plus the cache. The empty space
   above it is the free memory (ADR 0144 and ADR 0152). The chart `ram` does not
   read `memory.bytes`, because that query already holds the three parts.
3. The order puts the memory that the system cannot give back at the bottom,
   and the cache at the top, next to the free memory. The order of the header
   follows ADR 0140: it lists the top band first, so it reads `cache`,
   `compressed`, `wired`, and `apps`.
4. The data source `sysinfo` gives the three parts on Linux too, so that
   `memory.apps + memory.wired + memory.compressed` equals `memory.bytes` on
   each system. On Linux the rule is this:

   | query | rule |
   |---|---|
   | `memory.apps` | `AnonPages` of `/proc/meminfo`, cut to the memory in use |
   | `memory.compressed` | `Zswap` of `/proc/meminfo`, cut to what `memory.apps` leaves of the memory in use. It is 0 when the file has no line `Zswap`. |
   | `memory.wired` | The memory in use less the two other parts. It is never below 0. |

   The memory in use stays `MemTotal - MemAvailable` (ADR 0144). The name
   `wired` is the name of the macOS band. On Linux it holds the memory of the
   kernel, the shared memory, and each other page that the system cannot take
   back. The sampler reads `/proc/meminfo` one time at each sample.
5. The function `record_memory` cuts the three parts in the order apps, wired,
   compressed, so that their sum never exceeds `memory.bytes`. On macOS the three
   parts already add up to the memory in use. The cut changes nothing there,
   unless the memory in use rose above the total.
6. A system that gives no split answers an empty series for the three parts. The
   chart `ram` then draws the cache alone. A system gives no split when it is
   neither Linux nor macOS, when `/proc/meminfo` has no line `AnonPages`, and
   when the macOS call fails.
7. The data source testdata answers the three queries. The memory of programs
   is a share of `memory.bytes` between 45 and 65 percent, and the series
   number 40 006 moves it. The compressed memory is a share between 3 and 15
   percent, and the series number 40 007 moves it. The wired memory is what both
   leave, so the three parts add up to `memory.bytes` at each point and each
   holds whole bytes. The numbers 40 000 to 40 005 belong to the other memory
   signals. The comment of each function states the number.
8. The weights stay as they are: the chart `ram` takes the weight 3, and each
   other chart takes the weight 1. The chart `ram` then takes three of each five
   spare rows. Take the full screen of 110 by 30 cells. The chart `ram` takes 14
   rows with its header, the chart `swap` takes 6, and the chart `pressure`
   takes 8, which includes the axis of time. The weight 2 gives 12, 7, and 9.
9. In the place of the gauge, the panel holds 6 rows of the grid and 7 rows on a
   terminal of 110 by 32 cells. It shows the chart `ram` with 2 rows of plot and
   the note `2 charts do not fit.`. The panel is 36 cells wide, so the header of
   the chart `ram` has room for the title and one mark for each band. It has no
   room for the names. The key `z` shows the names and the values.

This record replaces these rules of ADR 0152 for the charts of the panel
`memory`:

- decision 2, the bands of the chart `ram`;
- decision 4, the chart `swap in and out`;
- the words about the swap traffic in decision 7;
- decision 8, three of each six spare rows;
- the count of charts in decision 9.

Each other rule of ADR 0152 holds.
This record also replaces the rule of ADR 0148 that only macOS gives the three
parts. Each other rule of ADR 0148 and of ADR 0144 holds.

## Consequences

- On Linux and on macOS, one chart shows five kinds of memory: the memory of
  programs, the wired memory, the compressed memory, the cache, and the free
  memory.
- A person who wants the swap traffic reads `swap.in` and `swap.out` in a
  dashboard of their own. The built-in dashboard shows the pressure on Linux. On
  macOS it shows the compressed band and the swap area in use.
- The key `z` shows three charts on Linux and two charts on macOS.
- The header of the chart `ram` in the panel of the `app` scene shows four marks
  and no name. A person must press `z` to read the names. A later change to the
  form of the header, for example a short name for each band, can improve this.
  [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md)
  states the form today.
- On a system with no split, the chart `ram` shows the cache alone, and no
  band shows the memory in use.
- The sampler reads one more file on Linux at each sample. Nobody measured the
  cost.
- The picture `docs/media/demo.gif` of the scene `app` shows the new panel. The
  scene `strip` reads `dashboards/strip.toml`, which holds no query of the memory,
  so its picture stays as it is.

## Measurements

**The Linux rule is not measured.** No Linux machine ran the read. The
formulas come from the kernel document of `/proc/meminfo`, and the tests read
made-up text of that file. The code of `read_memory` for Linux runs on Linux
alone, and the test `on_this_machine_the_parts_answer_and_the_layers_add_up`
checks it there. Section 4.1 of `CLAUDE.md` states why a machine that holds no
Linux cannot run it. A person with a Linux machine can report a case where a
band looks wrong, with the lines `MemTotal`, `MemAvailable`, `AnonPages`, and
`Zswap`.

**The zram device.** The file `/proc/meminfo` does not show the memory that a
zram device holds, so a machine that compresses with zram shows 0 in the band
`compressed`. That memory then stands in the band `wired`. It is INFERRED that
this is so.

**The red run.** The tests came first. The first run failed in three places:

- `thunderbox-source-sysinfo`: 13 of 204 tests failed. The two functions
  `parse_meminfo` and `split_of_used` and the method `with_meminfo` held no code
  yet, and `record_memory` did not cut the parts.
- `thunderbox-source-testdata`: 9 of 50 tests failed, because the three queries
  did not exist.
- `thunderbox` (`tests/default_dashboard.rs`): 7 tests failed against the
  built-in dashboard of before. The test of the full screen that compares the
  rows of the chart `ram` passed at once, because the weights did not change.
  The check of the weight below shows that the test holds the rule.

After the change each of them passes.

**The test check.** A reader took each rule out of the code in turn and ran
`cargo test --no-fail-fast` for the crates that the rule reaches. Each rule
failed at least one test:

| rule taken out | tests that failed |
|---|---|
| the bands `apps` and `wired` change their order | 3 |
| the stack holds `memory.bytes` in place of `memory.compressed` | 3 |
| the chart `ram` takes the weight 1 | 2 |
| a chart of the swap traffic returns | 4 |
| a legend changes its name | 2 |
| the chart `ram` does not stack | 2 |
| `record_memory` does not cut the parts in order | 2 |
| `split_of_used` lets the zswap overlap the programs | 3 |
| `split_of_used` does not cut the programs | 2 |
| `parse_meminfo` counts 1000 bytes in a `kB` | 3 |
| `parse_meminfo` reads `Zswapped` for `Zswap` | 3 |
| `with_meminfo` adds no split | 2 |
| testdata: the wired memory forgets the compressed part | 2 |
| testdata: the compressed memory takes the series number of the apps | 1 |
| testdata: the memory of programs does not move on its own | 1 |

The first run of the last two rules failed no test, so the reader added the
second half of the test `the_three_parts_move_on_their_own_and_differ_from_the_other_signals`.

**The panel in its place.** The test
`the_panel_memory_shows_the_chart_ram_and_a_note_for_the_other_charts` draws the
built-in dashboard over the data source testdata. The numbers are invented:

```
╭memory────────────────────────────╮
│       │ram ■■■■                  │
│   16Gi│⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣠⣀⣀⣀⣀⣄⣤⣤⣄⣠⣤⣤⣤⡄│
│      0│⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡇│
│       └──────────────────────────│
│     -2m           -1m         now│
╰──────────────2 charts do not fit.╯
```

**The picture.** The scene `app` records the built-in dashboard over testdata.
The new `docs/media/demo.gif` holds 206,720 bytes, and the limit of ADR 0130 is
250,000 bytes. The old picture held 204,329 bytes.

## Designs that the project rejected

- **Design (b): the three parts, the cache, and a fifth target for the rest of the
  memory in use.** On Linux the fifth target would hold the whole memory in use
  and the three parts would stay empty. The chart would then draw different
  bands on each system, and a person could not compare the two. The legend would
  also need a fifth name.
- **The bands as they are, with `memory.bytes` in the stack as well.** The
  stack would count each byte of the memory in use two times, on macOS and on
  Linux.
- **A band of the free memory.** ADR 0152 rejected it, and the same fault holds:
  a third band would hide the top of the axis.
- **A split of the Linux memory by `SUnreclaim`, `KernelStack`, and
  `PageTables`.** The investigation of the memory names these fields as the
  nearest parts of the wired memory. A sum of such fields can exceed the memory
  in use, and it leaves a part with no name. The rest of the memory in use, after
  the programs and the zswap, has no such fault.
- **The weight 2 for the chart `ram`.** On the full screen of 110 by 30 cells the
  chart then takes 12 rows, against 14 with the weight 3. Four bands need the
  room.
- **Short legends that fit the header of the panel.** The four names need 35
  cells, and the header has 26. No name of four bands fits there with the title.
  The owner chose the form of the header in ADR 0149, so this record leaves it.
