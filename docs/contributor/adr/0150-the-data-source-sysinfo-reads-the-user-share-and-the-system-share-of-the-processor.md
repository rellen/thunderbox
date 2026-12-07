# ADR 0150: The data source sysinfo reads the user share and the system share of the processor

| field | value |
|---|---|
| Status | Accepted. [ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md) replaces the rule for the legend of the panel `user+system`. |
| Recorded | 2026-12-03 |
| Source | The owner of the project answered "/proc/stat now, macOS as memory" and "Replace `cpu now`" on 2026-12-03. |
| Code | `parse_stat`, `from_mac_ticks`, `cpu_shares`, and `read` in `crates/thunderbox-source-sysinfo/src/cpu_times.rs`, `read_cpu` in `crates/thunderbox-source-sysinfo/src/macos_vm.rs`, `record_cpu` in `crates/thunderbox-source-sysinfo/src/sample.rs`, the panel `user+system` in `crates/thunderbox/src/default.toml` |
| Tests | `the_user_ticks_are_user_plus_nice`, `the_system_ticks_are_system_plus_irq_plus_softirq`, `the_total_leaves_out_guest_and_guest_nice`, `the_lines_of_single_cores_are_ignored`, `a_line_from_an_old_kernel_counts_the_missing_fields_as_zero`, `a_line_with_fewer_than_four_fields_gives_nothing`, `a_field_that_is_not_a_number_gives_nothing`, `fields_at_the_limit_of_the_number_give_nothing_and_do_not_panic`, `the_ticks_of_macos_sum_the_cores_and_add_nice_to_user`, `a_last_group_with_fewer_than_four_ticks_is_ignored`, `the_ticks_at_the_limit_of_the_number_do_not_panic`, `two_reads_give_the_user_share_and_the_system_share_of_the_difference`, `a_machine_that_did_nothing_gives_two_shares_of_zero`, `a_count_that_goes_back_gives_no_share`, `a_total_that_did_not_grow_gives_no_share`, `user_and_system_that_grow_more_than_the_total_give_no_share`, `the_sum_of_the_two_shares_never_exceeds_one_hundred`, and `shares_at_the_limits_of_the_number_do_not_panic` in `crates/thunderbox-source-sysinfo/src/cpu_times.rs`; `two_real_reads_of_the_processor_give_shares_inside_the_range`, `many_reads_of_the_processor_do_not_grow_the_memory_of_the_program`, and `the_real_ticks_never_go_back_between_two_reads` in `crates/thunderbox-source-sysinfo/src/macos_vm.rs`; `the_first_cpu_sample_adds_no_share`, `the_second_cpu_sample_adds_the_two_shares_of_the_difference`, `a_cpu_count_that_goes_back_adds_no_point_and_starts_a_new_baseline`, `a_system_with_no_cpu_times_adds_no_point_and_drops_the_baseline`, and `the_shares_of_the_processor_state_their_unit_and_their_limits` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `the_shares_of_the_processor_need_two_samples_and_then_answer_in_percent`, `a_system_with_no_cpu_times_answers_an_empty_series_and_no_error`, `on_this_machine_the_two_shares_stay_inside_the_range_and_fit_in_one_machine`, and `the_list_of_the_queries_holds_the_new_names_of_the_processor` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `the_panel_user_and_system_stands_in_the_place_of_the_panel_cpu_now`, `only_the_panel_user_and_system_stacks_its_series`, and `only_the_panels_cpu_and_user_and_system_state_the_time_labels_in_the_line` in `crates/thunderbox/tests/default_dashboard.rs`; `the_dashboard_inside_the_program_shows_every_type_of_panel` in `crates/thunderbox/src/main.rs` |
| Related | [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0141](0141-testdata-gives-the-share-of-user-code-and-of-system-code-and-sysinfo-waits-for-a-decision.md), [ADR 0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md), [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md) |

## Context

[ADR 0141](0141-testdata-gives-the-share-of-user-code-and-of-system-code-and-sysinfo-waits-for-a-decision.md)
gave the data source `testdata` the two shares of the processor, and it left
one question open: how does the data source `sysinfo` read the share of user
code and the share of system code? The record listed four options. The limit
"no `unsafe` code" blocked the call on macOS. [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md)
then allowed one module with `unsafe` code for the memory statistics of macOS.

The owner answered on 2026-12-03:

- Read `/proc/stat` on Linux. On macOS, call `host_processor_info` with the
  flavor `PROCESSOR_CPU_LOAD_INFO` in the same module, with the same rules as
  ADR 0148.
- The stacked chart of the two shares replaces the stat panel `cpu now` of the
  built-in dashboard. The panel `cpu` keeps its gradient and its form.

## Decision

1. The data source `sysinfo` gains the queries `cpu.user` and `cpu.system`. Each
   one has the unit `percent`, the declared range 0 to 100, and the share of the
   whole machine as its value. The names are the names that `testdata` already
   answers.
2. **Linux.** The function `parse_stat` reads the line `cpu` of `/proc/stat`.
   The user ticks are `user + nice`. The system ticks are
   `system + irq + softirq`. The total is the sum of the fields `user`, `nice`,
   `system`, `idle`, `iowait`, `irq`, `softirq`, and `steal`. The kernel already
   counts `guest` in `user` and `guest_nice` in `nice`, so the total leaves them
   out. A field after `idle` that an old kernel does not write counts as 0. The
   lines `cpu0` and later describe single cores, and the function ignores them.
3. **macOS.** The function `read_cpu` in the module `macos_vm` calls
   `host_processor_info` with `PROCESSOR_CPU_LOAD_INFO`. The call returns four
   counts for each core: user, system, idle, and nice. The data source sums the
   cores. The user ticks are `user + nice`, the system ticks are `system`, and
   the total is the sum of the four counts.
4. The rules of ADR 0148 hold for this call. Each `unsafe` block holds one call
   and a `// SAFETY:` comment. The module releases the port of
   `mach_host_self`, and it frees the array that the kernel returns with
   `vm_deallocate` after it copies the numbers. No type of `libc` leaves the
   module. The module now holds 7 `unsafe` blocks in product code. Two
   helpers, `host_port` and `release_port`, serve both calls.
5. A share is the difference of two reads of the ticks, divided by the
   difference of the totals. The first read gives no point. The function
   `cpu_shares` gives no share in three cases: a count went back, the total did
   not grow, or the user ticks and the system ticks grew more than the total.
   The counter of one core on macOS has 32 bits and can wrap, so a wrap costs
   one point. The next step uses the new read as its start.
6. A system that is neither Linux nor macOS, and a read that fails, add no
   point. The query then returns an empty series and no error.
7. The built-in dashboard shows a stacked chart in the place of the stat panel
   `cpu now`. The chart is a time series panel with `stack_series = true`, the
   unit `percent`, the range 0 to 100, and two targets: `cpu.user` first, so it
   lies at the bottom, and `cpu.system` on top. The upper edge of the top band is
   the whole share of use. The panel takes the grid place of `cpu now`:
   8 of 24 columns and 7 rows, at the right of the panel `cpu`.
   - The title is `user+system`, which is 11 cells. The legend does not fit.
     The panel holds 7 rows, and the legend needs a quarter of the height of the
     plot or less. The title therefore names the bands in the order of the
     stack. The key `z` shows the legend on the whole screen. The title
     `cpu by kind` would give no hint of the order.
   - The panel states `time_labels = "in the line"`, as the panel `cpu` does, so
     both plots have the same height and the same axis of time.
   - The panel states no gradient, because a stack with a gradient is an error.
8. The test of the built-in dashboard that asks for each type of panel no longer
   lists the stat panel, because the built-in dashboard holds none. The test
   `the_dashboard_inside_the_program_shows_every_type_of_panel` now also asserts
   that no stat panel stays. The page `docs/user/reference/panels/stat.md` and
   `dashboards/rows.toml` still demonstrate the stat panel.

### What of ADR 0141 still holds

ADR 0141 now has the status Superseded by this record. Its rules 1 and 2 hold:
the data source `testdata` gives `cpu.user` and `cpu.system`, and the file
`dashboards/stacked.toml` holds the example. Its rule 3 ends. The data source
`sysinfo` gains the two queries, and the built-in dashboard no longer keeps its
panel `cpu now`. This record answers both questions of that record. The system
share counts `system`, `irq`, and `softirq`. The sum of the two shares can
differ a little from the query `cpu`, as the next section states.

### The sum of the two shares and the query `cpu`

The query `cpu` comes from the crate `sysinfo`, and the two new queries come from
the ticks that this data source reads. The reads happen in the same sample, but
the two reads are not the same moment.

- On Linux, the crate `sysinfo` counts the steal ticks as busy time. This record
  counts the steal ticks in the total only. The
  difference on Linux is therefore about the share of steal time. It is
  INFERRED from the source of the crate, and nobody measured it.
- On macOS the two sums should agree, and the difference is the time between the
  two reads.

A reader must know that `user + system` can be a little smaller than `cpu`, and
the sum never exceeds 100.

## Consequences

- A person who runs the program alone sees where the time of the processor
  goes, on Linux and on macOS. The panel shows `no data` for one second after
  the start, because the first sample gives no share.
- The built-in dashboard shows no stat panel. A person who wants a large number
  writes the panel in a dashboard file, as the reference page of the stat panel
  shows.
- The data source `sysinfo` reads one more file on Linux at each sample, and it
  makes one more call on macOS. The call on macOS ends within microseconds, and
  nobody measured the read of `/proc/stat` on Linux. The Linux rule is not
  measured.
- The scene `app` shows the new panel. The other scenes of the project do not
  read the built-in dashboard.

## Measurements

- On 2026-12-03, on one Mac, 60 samples one second apart gave the query `cpu` and
  the two new queries. The difference `cpu - user - system` had a mean of
  -0.006 percentage points, a mean of the absolute value of 0.034, and a largest
  absolute value of 0.294. The load of the machine was high during the run, with
  values of `cpu` from 53 to 100 percent.
- On the same Mac, 3000 calls of `read_cpu` in a row did not grow the resident
  memory of the test program by 16 MiB or more. The test
  `many_reads_of_the_processor_do_not_grow_the_memory_of_the_program` holds the
  check. The author took out the `vm_deallocate` call, and the test failed.
- The author took each rule of this record out of the code in turn. Each time,
  at least one test failed. Section 4.3 of `CLAUDE.md` states the step.
- A picture of the scene `app` shows the two bands in the panel at the right of
  the panel `cpu`. The size of `docs/media/demo.gif` is under the limit of
  [ADR 0130](0130-a-picture-stays-under-250-kilobytes.md).

## Designs that the project rejected

These designs were rejected before this record, in ADR 0141 and by the owner:

- **Wait for the crate `sysinfo` to make the two numbers public.** The time of a
  release is not known, and the owner chose the direct read.
- **A run of `iostat -w 1` or `top` on macOS.** The cost is a program started at
  each sample, or one thread that reads its lines.
- **A crate with a safe interface.** The owner chose one module with `unsafe`
  code for the memory in ADR 0148, and the same module serves the processor.
- **The title `cpu by kind` for the panel.** It does not name the bands, and the
  panel is too small for a legend.
