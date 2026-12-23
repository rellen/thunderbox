# ADR 0148: A module of the data source sysinfo reads the memory statistics of macOS with unsafe code

| field | value |
|---|---|
| Status | Accepted. [ADR 0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md) replaces the rule that only macOS gives the three parts of the memory in use. [ADR 0197](0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md) allows `unsafe` code in a second module, `macos_procs`, with the same rules. [ADR 0213](0213-the-data-source-sysinfo-gives-each-core-the-letter-of-its-type-and-floc-shows-it.md) allows `unsafe` code in one more module, `macos_cores`, with the same rules. |
| Recorded | 2026-12-03 |
| Source | The owner of the project answered "Own module with unsafe" on 2026-12-03. |
| Code | `read` in `crates/thunderbox-source-sysinfo/src/macos_vm.rs`, `VmCounts` in `crates/thunderbox-source-sysinfo/src/vm_counts.rs`, `layers_from_cache` in `crates/thunderbox-source-sysinfo/src/memory.rs`, `MemoryNumbers::with_vm` and `Sampler::read_vm` in `crates/thunderbox-source-sysinfo/src/sample.rs` |
| Tests | `the_real_call_gives_counts_that_the_machine_can_hold`, `the_memory_in_use_agrees_with_the_crate_sysinfo`, `a_second_call_succeeds_and_the_counters_do_not_go_back`, and `many_calls_leave_the_count_of_send_rights_as_it_was` in `crates/thunderbox-source-sysinfo/src/macos_vm.rs`; `the_memory_of_programs_is_internal_less_purgeable_in_bytes`, `the_wired_memory_and_the_compressed_memory_are_their_pages_in_bytes`, `the_cache_is_external_plus_purgeable_in_bytes`, `the_memory_in_use_is_programs_plus_wired_plus_compressed`, `purgeable_pages_above_internal_pages_leave_zero_for_programs`, `the_counts_at_the_limits_of_the_number_do_not_panic`, `the_swap_counters_are_the_swapins_and_the_swapouts`, and `the_counted_pages_add_up_the_categories_of_vm_stat` in `crates/thunderbox-source-sysinfo/src/vm_counts.rs`; `the_free_memory_is_what_the_memory_in_use_and_the_given_cache_leave`, `the_layers_with_a_given_cache_add_up_to_the_total_for_every_input`, and `a_given_cache_above_what_the_memory_in_use_leaves_is_cut` in `crates/thunderbox-source-sysinfo/src/memory.rs`; `numbers_with_a_given_cache_take_the_free_memory_from_what_the_other_layers_leave`, `numbers_with_a_split_add_a_sample_for_each_part`, `numbers_with_no_split_add_no_sample_for_a_part`, `the_counts_of_macos_replace_the_memory_in_use_and_the_cache`, and `the_parts_of_the_memory_state_their_unit_and_their_limits` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `the_counts_of_macos_give_the_three_parts_of_the_memory_in_use`, `the_layers_on_macos_take_the_memory_in_use_and_the_cache_from_the_counts`, `a_system_with_no_counts_answers_an_empty_series_for_the_parts_of_the_memory`, `the_counts_of_macos_give_the_swap_traffic_in_bytes_for_each_second`, `on_macos_the_real_counts_answer_the_parts_and_the_layers_add_up`, `on_macos_the_real_counters_give_a_swap_rate_that_is_not_negative`, and `the_list_of_the_queries_holds_the_new_names_of_macos` in `crates/thunderbox-source-sysinfo/src/lib.rs` |
| Related | [ADR 0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md), [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [ADR 0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md) |

## Context

[ADR 0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md)
left two gaps on macOS. The crate `sysinfo` does not give the swap traffic, and
it does not give the memory in use as three parts. The two gaps made a panel of
several charts of the memory show `no data` for two charts on macOS. The
record asked for an examination of a crate with a safe interface, and a later
record to decide.

An agent examined the crates on 2026-12-03. The kernel call that gives the
numbers is `host_statistics64` with the flavor `HOST_VM_INFO64`. The program
`vm_stat` prints the same structure.

| way | what the agent found |
|---|---|
| the crate `system-memory` 0.2.1 | One author, and 166 downloads of this release. It is a wrapper of 113 lines around the same `unsafe` call. It adds two entries to `Cargo.lock`: `system-memory` and `mach2` 0.6.0. |
| the program `vm_stat` each 5 seconds | No `unsafe` code and no new entry. It starts a program at each read, it parses text, and the chart moves in steps of 5 seconds. |
| the crate `systemstat` 0.2.8 | It gives no swap traffic, and it adds 9 entries to `Cargo.lock`. It does not release the port that `mach_host_self` returns, so each call leaks one send right. |
| a direct call with the crate `libc` | `libc` 0.2.189 already stands in `Cargo.lock`, and it declares `host_statistics64`, `vm_statistics64`, and `HOST_VM_INFO64`. The call needs about 20 lines of `unsafe` code. |

The call took 965 ns on one Mac, in a probe of the agent that used the crate
`system-memory`. That is under 0.0001 percent of one processor at one call each
second. The counts matched the output of `vm_stat` read a few seconds apart.

## Decision

The owner chose the direct call. The project makes these rules:

1. The module `macos_vm` of the crate `thunderbox-source-sysinfo` calls
   `mach_host_self`, `host_statistics64` with `HOST_VM_INFO64`, and
   `mach_port_deallocate`. The module compiles on macOS only. Each call
   releases the port that `mach_host_self` returned.
2. The module `macos_vm` is the only module of the product code that holds
   `unsafe` code. This record replaces the limit "no `unsafe` code" for that one
   module. The tests of the crate keep their own `unsafe` code, which is the
   waker of the helper that runs a future.
3. Each `unsafe` block holds one call. A `// SAFETY:` comment before the block
   states why the call is sound. The crate turns on the lint
   `clippy::undocumented_unsafe_blocks` with `#![deny(...)]` at the top of
   `lib.rs`, so a block with no comment stops the build.
4. The function `read` returns the plain structure `VmCounts`, or the code of
   the kernel. No type of `libc` leaves the module. The module `vm_counts` holds
   the structure and the conversions to bytes. It holds no `unsafe` code, and it
   compiles on every system, so a test gives it made-up counts.
5. The dependency `libc` is a direct dependency of the crate, for macOS alone.
   `Cargo.lock` gains one line for the new link and no package.
6. The crate `libc` marks `mach_host_self` and `mach_task_self_` as deprecated.
   It names the crate `mach2`, which is a new package. The module allows the
   `deprecated` lint, and it states why. The crate `libc` does not declare
   `mach_port_deallocate`. The module declares that one function, with the
   smallest `extern "C"` item.
7. The sampler reads the counts once for each sample. It uses them for the
   swap counters and for the memory. When the call fails, the sampler keeps the
   numbers of the crate `sysinfo` of [ADR 0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md).
   It then adds no point to the queries that only macOS gives.

### The numbers and their formulas

Each count is a number of pages. The page size comes from `rustix`, as in ADR
0144.

| query | formula | source |
|---|---|---|
| `memory.apps` | `(internal - purgeable)` times the page size | The crate `sysinfo` and the program `htop` use this rule. |
| `memory.wired` | `wire_count` times the page size | The field of `vm_statistics64`. |
| `memory.compressed` | `compressor_page_count` times the page size | The field of `vm_statistics64`. That it equals the line Compressed of Activity Monitor is INFERRED. |
| `swap.in`, `swap.out` | the difference of `swapins` and `swapouts` between two samples, times the page size, divided by the seconds | The rate rule of ADR 0144 rule 7. That the counters count pages is INFERRED. |

The three queries `memory.apps`, `memory.wired`, and `memory.compressed` have
the unit `bytes`. Each one declares the total memory as the largest value of its
column. A system that gives no counts answers an empty series and no error. The
query `memory.pressure` stays empty on macOS, because macOS has no number that
measures the same thing.

### The layers of the memory on macOS

This rule replaces the rule of ADR 0144 for the cache of macOS.

| layer | rule |
|---|---|
| `memory.bytes` | `memory.apps + memory.wired + memory.compressed`. This is Memory Used of Activity Monitor. It is the same number as `used_memory` of the crate `sysinfo`. |
| `memory.cache` | `(external + purgeable)` times the page size. This is Cached Files of Activity Monitor. That rule is INFERRED, because Apple does not publish the formulas. |
| `memory.free` | The total less the two layers above. |

The function `layers_from_cache` cuts the layers so that they add up to the
total and no layer is below 0.

The fault of the rule: the free memory holds more than the free pages. It also
holds the speculative pages, and the pages that stand in no category. The study
before ADR 0144 counted 0.9 to 1.1 GiB of such pages on one Mac. ADR 0144 put
those pages in the cache. This rule puts them in the free memory, so that the
cache equals one named line of Activity Monitor.

The crate `sysinfo` gives an available memory that overlaps the memory in use
on macOS. This rule does not read it.

ADR 0144 keeps each other rule. Linux keeps the rule of that record. The
decision of ADR 0135 stays as it is: the owner chose the empty cell for a user
that has no name for the reasons that ADR 0135 states. This record does not
reach it.

## Consequences

- A panel of several charts shows the swap traffic and the three parts of the
  memory in use on macOS. Only `memory.pressure` stays empty there.
- The project holds `unsafe` code in one module of about 80 lines. A review
  reads that module alone.
- A new release of macOS can add a field to `vm_statistics64`. The call asks for
  the size of the structure that `libc` knows, and a larger structure of the
  system leaves the new fields unread.
- The module compiles on macOS alone, so the Linux job of the workflow cannot
  check it. The macOS jobs of the matrix check it.
- Linux has no query of the three parts. A panel that draws them shows `no data`.
- The data source `testdata` gives no query of the three parts yet.

## Measurements

- On 2026-12-03, `cargo test` on one Mac ran the real call 200 times, and the
  count of the send rights of the host port did not grow. The test
  `many_calls_leave_the_count_of_send_rights_as_it_was` holds the check. The
  author took the release out of the code, and the test failed.
- On the same Mac, the memory in use of the module and `used_memory` of the
  crate `sysinfo` agreed to within 10 percent of the total memory. The test
  `the_memory_in_use_agrees_with_the_crate_sysinfo` holds the check. The two
  numbers come from two calls, so they differ a little.
- On the same Mac, the pages of the categories of `vm_stat` did not add up to
  more than the memory of the machine. The test
  `the_real_call_gives_counts_that_the_machine_can_hold` holds the check.
- The study of the agent measured the call at 965 ns, as stated above.
- No macOS release other than the one of this Mac ran the module. A person with
  another release can report a count that looks wrong.

## Designs that the project rejected

- **The crate `system-memory` 0.2.1.** The owner rejected it. One author and 166
  downloads of the release make the adoption risk high. The crate only moves the
  same `unsafe` call out of sight, and it adds two entries to `Cargo.lock`.
- **The program `vm_stat` each 5 seconds.** It adds no `unsafe` code, but it
  starts a program at each read and parses text that Apple can change. The chart
  moves in steps of 5 seconds, and the cost is about 0.03 percent of one
  processor, against under 0.0001 percent for the call.
- **The crate `systemstat`.** It gives no swap traffic, it adds 9 entries to
  `Cargo.lock`, and it leaks one send right at each call.
- **No change.** The gap stays: two charts of the memory panel would show `no
  data` on macOS.
