# ADR 0141: Testdata gives the share of user code and of system code, and sysinfo waits for a decision

| field | value |
|---|---|
| Status | Superseded by [0150](0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md) |
| Recorded | 2026-12-03 |
| Source | new |
| Code | The shapes `CpuUser` and `CpuSystem` in `crates/thunderbox-source-testdata/src/lib.rs`. `dashboards/stacked.toml`. |
| Tests | `the_share_of_user_code_and_the_share_of_system_code_add_to_no_more_than_92`, `the_shares_of_the_processor_carry_the_unit_percent_and_the_range_0_to_100`, `the_share_of_system_code_does_not_follow_the_share_of_user_code`, and `query_returns_an_error_for_an_unknown_signal` in `crates/thunderbox-source-testdata/src/lib.rs`. `the_example_file_draws_the_share_of_system_code_on_top_of_the_share_of_user_code` in `crates/thunderbox-dashboard/tests/stacked.rs`. `each_file_under_dashboards_loads` in `crates/thunderbox-core/tests/dashboards.rs`. |
| Related | [ADR 0010](0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md), [ADR 0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md), [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [ADR 0140](0140-a-chart-can-stack-its-series.md) |

## Context

The user asked for an example of the stacked chart of ADR 0140. The example is
a panel that shows the whole share of the processor as two parts in percent:
the share of user code and the share of system code.

The data source `sysinfo` answers the query `cpu` with the whole share. It has
no query for the two parts. The owner set these limits on 2026-12-03, with
ADR 0135:

- the project holds no `unsafe` code;
- no program starts at each sample. One run of `ps` each second cost 2.4
  percent of one processor, and the owner rejected it;
- a read of a file each second is in order;
- a new crate needs the evidence of `docs/contributor/research.md` and a
  decision of the owner.

The module comment of `crates/thunderbox-source-sysinfo/src/lib.rs` also
states this rule: "This crate starts no task of its own". The trait
`DataSource` gives the crate no place to stop such a task.

## The ways to read the two shares

| way | system | `unsafe` in this project | new crate | program | test on both systems |
|---|---|---|---|---|---|
| the crate `sysinfo` 0.38.4 | both | no | no | no | Not possible. The crate gives the whole share alone. `CpuValues` holds `user` and `system` on Linux, and the code for macOS reads `CPU_STATE_USER` and `CPU_STATE_SYSTEM`, but both are `pub(crate)`. |
| the file `/proc/stat` | Linux | no | no | no | A parser of a text runs on both systems. The read of the file runs on Linux alone. |
| `host_statistics` or `host_processor_info` through the crate `libc` | macOS | yes | no | no | The call runs on macOS alone. |
| `top` or `iostat`, one run for each sample | macOS | no | no | one start each second | A parser of a text runs on both systems. |
| `iostat -w 1`, one run for the whole session | macOS | no | no | one start, and a thread that reads its lines | A parser of a text runs on both systems. |
| a crate with a safe interface | macOS | no | yes | no | The crate decides. Nobody examined such a crate, because none is on the machine of the author, and the rules of the work forbade a fetch. |

## Measurements

The author measured each program on macOS with `getrusage(RUSAGE_CHILDREN)`
over 20 runs.

| program | processor time of one run | share of one processor at one run each second |
|---|---|---|
| `iostat -n 0 -c 1` | 3.53 ms | 0.35 percent |
| `true`, which does nothing | 3.23 ms | 0.32 percent |
| `iostat -n 0 -w 1 -c 11`, one process for 10 seconds | 6.7 ms in all | 0.067 percent |

- `top -l 1` did not run in the sandbox of the session that measured. It wrote
  `error: while gathering a libtop sample.`
- One run of `iostat -c 1` gives the average since the start of the machine. A
  share of the last second needs two lines, so such a program runs for one
  second.
- Most of the time of one run of `iostat` is the start of a program, as the run
  of `true` shows.
- Nobody measured the read of `/proc/stat`, because no Linux machine was at
  hand.

## Decision

1. **The data source testdata gives the two shares.** The query `cpu.user`
   returns a share of user code between 5 and 65 percent. The query
   `cpu.system` returns a share of system code between 2 and 27 percent, and
   it does not follow `cpu.user`. The sum stays between 7 and 92 percent, so a
   stacked chart of the two stays inside 0 to 100. Each value depends on its
   own moment alone, as for each other signal of testdata. The two names are
   the names that a later query of the data source `sysinfo` can take.
2. **The file `dashboards/stacked.toml` holds the example.** The panel `cpu`
   stacks the two shares on an axis of 0 to 100 percent. The panel `cpu with
   no stack` draws the same two series with no stack. The panel `three series`
   stacks three series. Each panel reads testdata, so the file and its picture
   show no data of a machine.
3. **The data source `sysinfo` gains no query.** No way inside the limits of
   the owner gives both numbers on macOS. The built-in dashboard therefore
   keeps its panel `cpu` and its panel `cpu now`.

## Consequences

- The scene `stacked_chart` records `dashboards/stacked.toml`. It shows the
  example of the user with made-up values.
- A person who runs the program alone sees no stacked chart, because the
  built-in dashboard does not change.
- The text of the error of testdata for a query of another name now names
  `cpu.user` and `cpu.system`.

## Designs that the project rejected

- **The queries of `sysinfo` on Linux alone.** The built-in dashboard serves
  macOS and Linux. On macOS such a panel shows an error or no data. The
  question below keeps this design open as one step of option 2.

## The question that remains

How must the data source `sysinfo` read the share of user code and the share
of system code? The work is worth the example of the user on the built-in
dashboard, and a panel that tells a busy program from a busy system. These are
the options, with the recommendation first:

1. **Ask the authors of the crate `sysinfo` to make the two numbers public,
   and take the next release.** The crate already reads both numbers on both
   systems, with its own `unsafe` code. This project then holds no `unsafe`
   code, no new crate, and no program. The time of a release is not known.
2. **Read `/proc/stat` on Linux now.** The queries then return an error on
   macOS, and the built-in dashboard cannot show the panel.
3. **Allow one `unsafe` call of `host_statistics` on macOS**, beside the read
   of `/proc/stat` on Linux.
4. **Allow one run of `iostat -w 1` for the whole session on macOS**, with a
   thread that reads its lines. It costs 0.067 percent of one processor. It
   changes the rule "This crate starts no task of its own".

The author recommends option 1. It keeps every limit of the owner, and the
crate already holds the numbers. Option 2 can come first if the owner wants
the queries on Linux before that release.

The next design must answer these questions:

- Which fields of the processor time does the share of system code count?
  `/proc/stat` holds `system`, `irq`, and `softirq` apart. `top` on Linux shows
  them apart.
- Does the sum of the two shares equal the query `cpu`? Two reads at two
  moments can differ by a small amount.
