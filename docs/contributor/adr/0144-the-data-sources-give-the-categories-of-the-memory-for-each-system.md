# ADR 0144: The data sources give the categories of the memory for each system

| field | value |
|---|---|
| Status | Accepted. [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md) replaces the rule for the cache of macOS and the rule for the swap traffic of macOS. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `layers` in `crates/thunderbox-source-sysinfo/src/memory.rs`, `parse_vmstat`, `parse_pressure`, `swap_rate`, `page_size`, and `read` in `crates/thunderbox-source-sysinfo/src/kernel.rs`, `memory_used`, `memory_cache`, `burst`, and `Shape::column` in `crates/thunderbox-source-testdata/src/lib.rs`, `record_kernel`, `record_memory` and `Signal::declared_max` in `crates/thunderbox-source-sysinfo/src/sample.rs`, `crates/thunderbox-source-sysinfo/src/lib.rs` |
| Tests | `the_cache_is_what_the_memory_in_use_and_the_free_memory_leave`, `the_three_layers_add_up_to_the_total_for_every_input`, `a_cache_below_zero_becomes_zero_and_the_free_memory_is_cut`, `a_memory_in_use_above_the_total_is_cut_to_the_total`, `a_machine_with_no_memory_gives_three_empty_layers`, and `a_set_of_numbers_with_a_small_free_memory_gives_a_large_cache` in `crates/thunderbox-source-sysinfo/src/memory.rs`; `a_set_of_numbers_gives_the_store_one_sample_for_each_layer`, `a_set_of_numbers_with_no_swap_area_adds_no_swap_sample`, `a_set_of_numbers_where_used_and_free_overlap_still_adds_up_to_the_total`, `a_swap_in_use_above_the_swap_total_is_cut_to_the_total`, and `a_count_of_bytes_with_a_total_declares_that_total` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `the_three_layers_of_the_memory_add_up_to_the_total_in_the_answer`, `the_answers_of_the_three_layers_declare_the_total_memory_as_their_max`, `the_answer_of_the_swap_in_bytes_declares_the_swap_total_as_its_max`, `a_machine_with_no_swap_area_answers_an_empty_series_and_no_error`, `the_answer_of_a_memory_layer_declares_no_max_for_a_machine_with_no_memory`, `on_this_machine_the_layers_add_up_to_the_declared_total`, and `the_list_of_the_queries_holds_the_new_names_of_the_memory` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `a_normal_text_of_vmstat_gives_both_counters`, `the_order_of_the_lines_of_vmstat_does_not_matter`, `a_text_of_vmstat_with_a_missing_counter_gives_nothing`, `a_name_that_only_starts_like_a_counter_is_not_a_counter`, `a_text_of_vmstat_that_is_not_numbers_gives_nothing`, `a_normal_text_of_pressure_gives_the_some_avg10_value`, `the_pressure_does_not_take_the_full_line`, `the_pressure_does_not_depend_on_the_place_of_the_field`, `a_text_of_pressure_with_a_missing_field_gives_nothing`, `a_text_of_pressure_that_is_not_numbers_gives_nothing`, `a_pressure_outside_the_range_is_cut_to_the_range`, `the_first_sample_gives_no_rate`, `two_counters_give_the_bytes_of_each_second_times_the_page_size`, `a_rate_uses_the_page_size_that_the_caller_gives`, `counters_that_did_not_change_give_a_rate_of_zero`, `a_counter_that_goes_back_gives_no_rate`, `a_time_that_does_not_move_forward_gives_no_rate`, `a_rate_at_the_limits_of_the_number_does_not_panic`, `the_page_size_is_a_power_of_two_of_one_kibibyte_or_more`, and `a_system_that_is_not_linux_gives_no_kernel_numbers` in `crates/thunderbox-source-sysinfo/src/kernel.rs`; `the_first_kernel_sample_adds_a_pressure_and_no_swap_rate`, `the_second_kernel_sample_adds_a_swap_rate_in_bytes_for_each_second`, `a_counter_that_goes_back_adds_no_point_and_starts_a_new_baseline`, `a_system_with_no_kernel_numbers_adds_no_point`, and `the_signals_of_the_kernel_state_their_unit_and_their_limits` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `the_swap_traffic_needs_two_samples_and_then_answers_in_bytes_for_each_second`, `the_pressure_answers_a_percent_from_zero_to_one_hundred`, `a_system_with_no_kernel_numbers_answers_an_empty_series_and_no_error`, `a_system_that_is_not_linux_answers_an_empty_series_for_the_kernel_signals`, and `the_list_of_the_queries_holds_the_new_names_of_the_kernel` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `the_three_layers_of_the_memory_add_up_to_the_total_at_each_point`, `each_query_of_the_memory_states_its_unit_and_its_limits`, `the_series_of_the_memory_stay_inside_their_limits_for_a_long_window`, `a_count_of_bytes_holds_whole_bytes`, `the_pressure_stays_under_its_own_largest_value_and_moves`, `the_swap_traffic_has_two_different_series_that_a_panel_can_draw`, `the_swap_in_use_is_not_the_memory_in_use`, `a_query_of_the_memory_holds_one_series_with_no_label_whatever_the_option_says`, `the_memory_in_use_moves_slowly`, and `the_error_for_an_unknown_query_lists_the_queries_of_the_memory` in `crates/thunderbox-source-testdata/src/lib.rs` |
| Related | [ADR 0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md) |

## Context

The owner asked for a panel of several charts of the memory. A later change
adds the panel. This change gives the data sources the numbers that the charts
need. The study of that panel found that the data source `sysinfo`
held three memory queries only: `memory`, `memory.bytes`, and `swap`. None of
them splits the memory into the memory in use, the cache, and the free memory.
None of them gives the swap area in bytes, and no answer declared the total
memory as the top of an axis.

The crate `sysinfo` 0.38.4 gives the numbers of the two systems by two
different rules. The study read its source in the Cargo registry:

- On Linux, the memory in use is `MemTotal - MemAvailable`, and the free
  memory is `MemFree`.
- On macOS, the memory in use is `internal - purgeable + wired + compressor`.
  This is the number that Activity Monitor calls Memory Used. The free memory
  is `free - speculative`. The available memory is `active + inactive + free`.

One read of a Mac with 32 GiB of memory showed that the memory in use and the
available memory of the crate overlap on macOS. The memory in use was 25.88 GiB
and the available memory was 14.32 GiB. Their sum is far above the total, so
the available memory cannot be a layer of a stack on macOS. The study
did not measure the same files on Linux.

A panel of several charts also fails as a whole when one target returns an
error. A data source must therefore answer an
empty series, and no error, for a number that the machine cannot give.

## Decision

The data source `sysinfo` gains these queries, beside `memory.bytes`:

| query | what it reports | unit | declared limits |
|---|---|---|---|
| `memory.cache` | The memory that holds data of files and that the system can take back. | `bytes` | 0 to the total memory |
| `memory.free` | The memory that holds nothing. | `bytes` | 0 to the total memory |
| `swap.bytes` | The swap area in use. | `bytes` | 0 to the swap total |
| `swap.in` | The bytes in each second that moved into memory from the swap area. Linux only. | `bytes/s` | 0 and more |
| `swap.out` | The bytes in each second that moved out of memory into the swap area. Linux only. | `bytes/s` | 0 and more |
| `memory.pressure` | The share of time in which at least one task waited for memory. Linux only. | `percent` | 0 to 100 |

The project makes these rules:

1. The function `layers` holds the three layers of the memory, and it reads
   no machine. It receives the total, the memory in use, and the free memory.
   The memory in use is the number of the crate, cut to the total. The free
   memory is the number of the crate, cut to what the memory in use leaves.
   The cache is `total - used - free`. The three layers therefore add up to the
   total, and no layer is below 0. When the two numbers of the crate overlap,
   the function keeps the memory in use and cuts the free memory.
2. The query `memory.bytes` reports the first layer. It equals the old answer
   except on a machine where the memory in use is above the total. Such a
   machine was not seen.
3. The answer of `memory.bytes`, `memory.cache`, and `memory.free` declares the
   total memory as the field `max` of its column. The answer of `swap.bytes`
   declares the swap total. The sampler keeps the totals of the last sample.
   The answer declares the total of the last sample for every point, also for
   a point from before a change of the total.
4. A total of 0 declares no `max`. A machine with no swap area adds no sample
   to `swap` and to `swap.bytes`. The query then answers an empty series and
   no error.
5. The query `memory` keeps its rule: the layer of the memory in use divided by
   the total, as a percent.
6. The functions `parse_vmstat` and `parse_pressure` read the text of
   `/proc/vmstat` and of `/proc/pressure/memory`. They read no machine. They
   return `None` for a text that lacks a field or that holds no number. The
   function `read` calls them, and only Linux compiles the version of `read`
   that opens the files. Every other system compiles a version that returns no
   numbers.
7. The queries `swap.in` and `swap.out` report the counters `pswpin` and
   `pswpout` of `/proc/vmstat`. The data source multiplies the difference of a
   counter by the page size, and it divides the result by the seconds between
   the two samples. This is the rule of the network rate.
   - The first sample adds no point, because one counter gives no rate.
   - A counter that goes back adds no point. A restart of the machine makes a
     counter go back. The network rate writes 0 for such a step. This rule
     writes no point, because a 0 would say that no data moved, and nobody knows
     that. The data source keeps the new counters as the next baseline.
   - A sample that gives no counter drops the baseline. A step after a lost
     number adds no point either.
   - A time that does not move forward adds no point.
8. The page size comes from the function `page_size` of the crate `rustix`,
   with its feature `param`. The function is safe. Section 4.5 of the study
   inferred that the feature `param` is the one to use. The file
   `Cargo.toml` of `rustix` 1.1.4 confirms it, because it lists `param` as a
   feature. The crate is already in `Cargo.lock`, because the crate
   `crossterm` uses it. The lock file therefore gains one line for the new link
   and no package. The sampler reads the page size one time.
9. The query `memory.pressure` reports the field `avg10` of the line `some`.
   The line `some` states the share of time in which at least one task waited
   for memory. The line `full` states the share of time in which every task
   that was not idle waited. The line `some` rises before the line `full`, so it
   is the first sign of a shortage. The field `avg10` is a mean of 10 seconds.
   The kernel computes it, so the data source needs no second read and no rule
   for a counter that goes back. A chart that refreshes each second draws a
   smooth line from it. The data source cuts the value to the range 0 to 100,
   and it ignores a value that is not a finite number.
10. A file that the system does not give adds no point, and the query returns
    an empty series. A kernel before version 4.20, and a kernel built without
    the pressure files, therefore give no pressure.
11. The sampler reads the two files at each sample. A read of one file does not
    start a program. Nobody measured the cost of the reads on Linux.

12. The data source `testdata` answers the seven queries of the memory with
    invented series. The numbers hold no data of a machine.
    - The invented machine has 16 Gi of memory and 4 Gi of swap.
    - The memory in use and the cache move slowly. Together they stay under 95
      percent of the total, so the free memory is never 0.
    - The free memory is the total less the other two layers. The three layers
      hold whole bytes, so they add up to the total exactly.
    - The swap area in use stays between 5 and 55 percent of the swap total.
    - `swap.in` and `swap.out` rest at 0, and they rise in bursts up to 20 Mi
      each second. Each has its own series of numbers.
    - `memory.pressure` rests at 0, and it rises in bursts up to 30 percent.
    - The columns declare the same units and limits as the sysinfo columns.
      A layer declares the total as its largest value. The swap area declares
      the swap total, and the pressure declares 100. The two rates declare no
      largest value.
    - Each query holds one series with no label, whatever the option `series`
      states. The data source `testdata` gives numbers on every system. A test
      and a scene can therefore draw the memory panel with no data of a
      machine.

### The rule of each system

| category | Linux | macOS |
|---|---|---|
| total | `MemTotal` | `hw.memsize` |
| used | `MemTotal - MemAvailable` | App Memory + Wired + Compressed, which is the rule of Activity Monitor |
| free | `MemFree` | `free_count - speculative_count` |
| cache | `MemAvailable - MemFree`, by the rules above. It holds the page cache and the reclaimable memory of the kernel, less a reserve. | `total - used - free`. It holds the cached files, the speculative pages, and the pages that stand in no category. |
| swap total and swap used | `SwapTotal`, and `SwapTotal - SwapFree` | `sysctl vm.swapusage` |
| swap in and swap out | `pswpin` and `pswpout` of `/proc/vmstat`, times the page size | not given yet |
| pressure | `some avg10` of `/proc/pressure/memory` | not given |

The faults of each rule:

- **Linux, not measured.** No Linux machine measured the three numbers.
  ADR 0104 sets the form for such a rule: the rule ships, and this record marks
  it as not measured. The sentence `cache = MemAvailable - MemFree` is INFERRED
  from the kernel document `proc.rst`. The cache can be below 0 on a machine
  with little cache, and the clamp of the rule 1 then holds the sum at the
  total. A person with a Linux machine can report a case where a layer looks
  wrong.
- **macOS, measured on one Mac.** The cache holds more than the cached files.
  It also holds the speculative pages and the pages that stand in no category.
  The study counted 0.9 to 1.1 GiB of such pages on one Mac.
- **Linux, the swap traffic and the pressure, not measured.** Nobody read
  the two files on a Linux machine. The format of `/proc/pressure/memory`
  comes from the kernel document `psi.rst`. No kernel document lists the fields
  of `/proc/vmstat`. That `pswpin` and `pswpout` count pages is INFERRED from
  their names, and from the node exporter, which reads them. A kernel before
  4.20, or a kernel built without the pressure files, gives no pressure.
- **macOS, the swap total grows.** macOS adds swap files when it needs them.
  The top of the swap axis therefore moves, and a point from before a growth
  is lower than it looks against the new top.

### What this change does not give on macOS

The crate `sysinfo` does not give App Memory, Wired, and Compressed apart, and
it does not give the swap traffic. A call of `host_statistics64` gives these
numbers, and that call needs `unsafe` code, or a crate that holds such code.
The owner asked for an examination of a safe crate for that call. A later record
decides. This change adds no code for it. The queries `swap.in` and `swap.out`
therefore answer an empty series on macOS.

macOS has no number that means the same as the pressure of Linux. The query
`memory.pressure` therefore answers an empty series on macOS.

## Consequences

- A panel of several charts can stack `memory.bytes`, `memory.cache`, and
  `memory.free` under the total memory. The data source declares that total.
- The query `swap.bytes` has its own top, so a chart of it does not share the
  axis of the memory.
- A query that this machine cannot answer returns an empty series. A panel
  that draws it writes `no data`. No error reaches the panel.
- The available memory of the crate is not a query. It overlaps the memory in
  use on macOS.
- A panel that draws `swap.in`, `swap.out`, or `memory.pressure` shows
  `no data` on macOS. A later change can make the panel leave the chart on that
  system.
- The test of the Linux read runs on Linux only. The tests of the parsers and
  of the rate run on every system, with made-up text.
- No picture changes. No scene draws these queries yet. The built-in dashboard
  uses `memory`, `swap`, and no query of this record.

## Measurements

- The study read the source of the crate `sysinfo` 0.38.4 in the Cargo
  registry. It found the rules of the two systems that the table above holds.
- On 2026-12-03, a window of 365 days and a window of the widest range gave
  2000 points for each of the seven invented queries. No value was below 0 or
  above its declared limit. The test
  `the_series_of_the_memory_stay_inside_their_limits_for_a_long_window` holds
  this check.
- On 2026-12-03, the author took each rule of this record out of the code in
  turn. Each time, `cargo test --no-fail-fast` named at least one test that
  failed. Section 4.3 of `CLAUDE.md` states the step.

## Designs that the project rejected

No reader measured a fault in these designs. Each one fails a rule that the
owner set on 2026-12-03, or it costs more than the chosen design.

- **The option `series` for the queries of the memory.** A second series of the
  memory would hold a second machine, and the sysinfo queries hold one. The
  queries of the memory therefore ignore the option.
- **A program started at each sample**, such as `vmstat`. The owner rejected it.
  The study measured 1.25 ms of processor time for each start of `vm_stat` on a
  Mac, against less than 0.001 percent for a call in the process.
- **`unsafe` code to read the page size.** The owner forbids it, and `rustix`
  gives the same number with a safe call.
- **A fixed page size of 4096 bytes.** Some machines with an Arm processor use
  larger pages, and the rate would then be wrong by that factor, with no error.
  No test holds the page size, because a test cannot state the page size of the
  machine that runs it.
- **The file `/proc/self/smaps` for the page size.** It needs a parser and a
  read of a file that can be large, and it fails when a system hides the file.
- **The field `total` of the line `some` for the pressure.** It gives the share
  of the last second, but it needs two reads, and a rule for a counter that goes
  back.
- **The line `full`, or the field `avg60`.** The line `full` rises later than
  the line `some`. The field `avg60` follows a change too slowly for a chart of a
  few minutes.
