# ADR 0144: The data sources give the categories of the memory for each system

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `layers` in `crates/thunderbox-source-sysinfo/src/memory.rs`, `record_memory` and `Signal::declared_max` in `crates/thunderbox-source-sysinfo/src/sample.rs`, `crates/thunderbox-source-sysinfo/src/lib.rs` |
| Tests | `the_cache_is_what_the_memory_in_use_and_the_free_memory_leave`, `the_three_layers_add_up_to_the_total_for_every_input`, `a_cache_below_zero_becomes_zero_and_the_free_memory_is_cut`, `a_memory_in_use_above_the_total_is_cut_to_the_total`, `a_machine_with_no_memory_gives_three_empty_layers`, and `a_set_of_numbers_with_a_small_free_memory_gives_a_large_cache` in `crates/thunderbox-source-sysinfo/src/memory.rs`; `a_set_of_numbers_gives_the_store_one_sample_for_each_layer`, `a_set_of_numbers_with_no_swap_area_adds_no_swap_sample`, `a_set_of_numbers_where_used_and_free_overlap_still_adds_up_to_the_total`, `a_swap_in_use_above_the_swap_total_is_cut_to_the_total`, and `a_count_of_bytes_with_a_total_declares_that_total` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `the_three_layers_of_the_memory_add_up_to_the_total_in_the_answer`, `the_answers_of_the_three_layers_declare_the_total_memory_as_their_max`, `the_answer_of_the_swap_in_bytes_declares_the_swap_total_as_its_max`, `a_machine_with_no_swap_area_answers_an_empty_series_and_no_error`, `the_answer_of_a_memory_layer_declares_no_max_for_a_machine_with_no_memory`, `on_this_machine_the_layers_add_up_to_the_declared_total`, and `the_list_of_the_queries_holds_the_new_names_of_the_memory` in `crates/thunderbox-source-sysinfo/src/lib.rs` |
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

### The rule of each system

| category | Linux | macOS |
|---|---|---|
| total | `MemTotal` | `hw.memsize` |
| used | `MemTotal - MemAvailable` | App Memory + Wired + Compressed, which is the rule of Activity Monitor |
| free | `MemFree` | `free_count - speculative_count` |
| cache | `MemAvailable - MemFree`, by the rules above. It holds the page cache and the reclaimable memory of the kernel, less a reserve. | `total - used - free`. It holds the cached files, the speculative pages, and the pages that stand in no category. |
| swap total and swap used | `SwapTotal`, and `SwapTotal - SwapFree` | `sysctl vm.swapusage` |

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
- **macOS, the swap total grows.** macOS adds swap files when it needs them.
  The top of the swap axis therefore moves, and a point from before a growth
  is lower than it looks against the new top.

### What this change does not give on macOS

The crate `sysinfo` does not give App Memory, Wired, and Compressed apart, nor
the swap traffic. A call of `host_statistics64` needs `unsafe` code, or a crate
that holds that code. The owner asked for an examination of a safe crate for
that call. A later record decides. This change adds no code for it.

## Consequences

- A panel of several charts can stack `memory.bytes`, `memory.cache`, and
  `memory.free` under the total memory. The data source declares that total.
- The query `swap.bytes` has its own top, so a chart of it does not share the
  axis of the memory.
- A query that this machine cannot answer returns an empty series. A panel
  that draws it writes `no data`. No error reaches the panel.
- The available memory of the crate is not a query. It overlaps the memory in
  use on macOS.
- No picture changes. No scene draws these queries yet. The built-in dashboard
  uses `memory`, `swap`, and no query of this record.

## Measurements

- The study read the source of the crate `sysinfo` 0.38.4 in the Cargo
  registry. It found the rules of the two systems that the table above holds.
- On 2026-12-03, the author took each rule of this record out of the code in
  turn. Each time, `cargo test --no-fail-fast` named at least one test that
  failed. Section 4.3 of `CLAUDE.md` states the step.
