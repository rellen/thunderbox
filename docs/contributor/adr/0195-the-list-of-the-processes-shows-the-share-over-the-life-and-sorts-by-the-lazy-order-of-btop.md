# ADR 0195: The list of the processes shows the share over the life, and sorts by the lazy order of btop

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | The owner of the project wrote "add a cpu lazy column to processes like btop" on 2026-12-18, and pasted the help text of btop. The owner then chose a column with a lazy order, the lazy order for the built-in dashboard, and limits in the dashboard file with the values of btop as the default. The rule comes from the program btop, by Jakob P. Liljenberg, under the Apache License 2.0: the function `Proc::proc_sorter` in the file `src/btop_shared.cpp` of [btop](https://github.com/aristocratos/btop). |
| Code | `Lift`, `DEFAULT_LIFT_HIGH`, `DEFAULT_LIFT_LOW`, `LIFT_TOP_ROWS`, and `LIFT_MOVES` in `crates/thunderbox-core/src/lift.rs`; `FieldConfig::lift_by` in `crates/thunderbox-core/src/frame.rs`; the fields `Panel::lift` and `Panel::threshold_columns` and their checks in `crates/thunderbox-core/src/dashboard.rs`; `rank` and `lift_column` in `crates/thunderbox-widgets/src/top.rs`; `SheetPanel::lift`, `SheetPanel::threshold_columns`, and `Rule::Largest` in `crates/thunderbox-widgets/src/sheet_panel.rs`; the arm of the top panel in `crates/thunderbox-dashboard/src/view.rs`; `lifetime_share`, `LAZY_WIDTH`, `MIN_AGE_SECONDS`, `ReadRow::start`, and the column `lazy` in `crates/thunderbox-source-sysinfo/src/process.rs`; `ReadProcess::start` in `crates/thunderbox-source-sysinfo/src/process_table.rs`; the column `lazy` of `processes` in `crates/thunderbox-source-testdata/src/lib.rs`; the panel `processes` of `crates/thunderbox/src/default.toml` |
| Tests | The tests of `crates/thunderbox-core/src/lift.rs`, among them `the_lift_gives_the_order_that_the_code_of_btop_gives`. The tests of the fields `lift` and `threshold_columns` in `crates/thunderbox-core/src/dashboard.rs`. The tests `a_threshold_column_*` and `the_column_of_the_dashboard_keeps_its_colour_*` of `crates/thunderbox-widgets/src/reverse_tests.rs`. The tests of `crates/thunderbox-widgets/src/lift_tests.rs`. The tests `the_view_gives_the_field_lift_of_the_panel_to_the_top_panel` and `the_view_gives_the_threshold_columns_of_the_panel_to_the_top_panel` in `crates/thunderbox-dashboard/tests/panels.rs`. The tests of the column `lazy` in `crates/thunderbox-source-sysinfo/src/process.rs` and `crates/thunderbox-source-testdata/src/lib.rs`. The test `the_panel_of_the_processes_takes_the_lazy_order_with_the_limits_of_btop` in `crates/thunderbox/tests/default_dashboard.rs`. The file `docs/contributor/mutants/0195-the-lift-of-the-lazy-order.toml` holds one mutant for each rule. |
| Related | [ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md), [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0174](0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md), [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md), [ADR 0189](0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md), [ADR 0194](0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md), [ADR 0197](0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md), [ADR 0202](0202-the-key-i-reverses-the-order-of-a-table-panel-or-a-top-panel.md) |

## Context

The built-in dashboard put its processes in order by the column `cpu`. That
column holds the share of the processor since the sample before (ADR 0171).
The share of a process changes at each sample, so the rows change their places
at each refresh. A person cannot follow one process in such a list.

The program btop offers the order "cpu lazy". Its help text states the
rule: the order "sorts the processes by cumulative cpu usage over the
processes lifetime. But pushes up processes with current cpu usage over a
certain threshold to the top (to not miss current top process)". The owner of
the project asked for that order.

The code of btop holds the rule in the function `Proc::proc_sorter` of
`src/btop_shared.cpp`. The project read that code on 2026-12-18. btop first
puts the list in order by `cpu_c`, the largest first, with a stable sort.
`cpu_c` is the share over the life of the process. It then runs this loop,
only when the list is not a tree and not reversed. `cpu_p` is the share since
the update before:

```
double max = 10.0, target = 30.0;
for (size_t i = 0, x = 0, offset = 0; i < proc_vec.size(); i++) {
    if (i <= 5 and proc_vec.at(i).cpu_p > max)
        max = proc_vec.at(i).cpu_p;
    else if (i == 6)
        target = (max > 30.0) ? max : 10.0;
    if (i == offset and proc_vec.at(i).cpu_p > 30.0)
        offset++;
    else if (proc_vec.at(i).cpu_p > target) {
        rotate(proc_vec.begin() + offset, proc_vec.begin() + i, proc_vec.begin() + i + 1);
        if (++x > 10) break;
    }
}
```

btop computes `cpu_c` in two ways. These are the facts that the project read
in the code:

- On Linux, `cpu_c` is `cpu_t / max(1.0, uptime * clkTck - cpu_s)`. The time
  `cpu_t` counts ticks of the clock, and `cpu_s` is the start of the process
  in ticks. The value is a ratio, and 1.0 is one whole core.
- On macOS, `cpu_c` is `cpu_t * machTck / (timeNow - cpu_s)`. The top part
  counts nanoseconds, and the lower part counts microseconds. The value is
  therefore 1000 times the ratio of Linux. btop sorts by the value alone, so
  this difference changes no order.

The data source sysinfo already reads the CPU time of each process
(ADR 0180). The list of the kernel of macOS gives the start of each process
in microseconds since 1970, also for a process of another user (ADR 0197).
On every other system, the crate `sysinfo` gives the start in seconds since
1970, with `Process::start_time`.

## Decision

### The column

1. The list of the processes of the data source sysinfo holds the column
   `lazy`. Its value is the CPU time of the process over its age, in percent.
   100 is one whole core, so the value can pass 100.
2. The age is the time from the start of the process to the moment of the
   sample. The program reads both from the clock of the wall, in seconds since
   1970. `lifetime_share` computes the value. The reader of each system gives
   the start in the field `start` of its row, so one value feeds the column on
   each system. On macOS, the list of the kernel gives it (ADR 0197).
3. A process younger than one second takes an age of one second. The rule
   follows the `max(1.0, ...)` of btop on Linux, which also keeps the age
   above 0. A start after the moment of the sample also takes one second.
4. A process that gives no CPU time gets the value 0. On macOS, the program
   reads no CPU time for a process of another user when it does not run as
   root. Such a row therefore stands at the end of the lazy order, as it
   stands at the end of the order of `cpu`.
5. The column stands after the column `cpu` and before the column `cputime`.
   The order of the columns is `pid`, `name`, `user`, `cpu`, `lazy`,
   `cputime`, and `MemB`.
6. The column takes 5 cells. The header `lazy` takes 4 cells, and the header
   of each sortable column keeps one cell more for the arrow of the order
   (ADR 0188). The value writes a whole number with the sign `%`, so 5 cells
   hold a share up to `9999%`. A narrow panel drops the columns at its right
   first, as before: `MemB`, then `cputime`, then `lazy`, then `cpu`.
7. The data source testdata gives an invented column `lazy` with the same
   rules. Each invented process holds an age, so the scenes and the tests show
   the order with no data of a real machine.

### The lift

8. A column states the column that lifts its rows with the hint `lift_by` of
   its configuration. The column `lazy` of both data sources states
   `lift_by = "cpu"`. The top panel knows nothing of a process. It reads the
   hint, and it lifts the rows of any column that states one.
9. A top panel that puts its rows in order by such a column first sorts them,
   the largest first. It then runs `Lift::apply`, which copies the loop of
   btop step by step. The lift runs before the view takes its place in the
   order (ADR 0194). A busy row from the end of the list thus reaches the top,
   and the view at the top shows it.
10. The lift applies when the field `sort` names the column, and when a key of
    the sort selects it. thunderbox draws no tree, so the condition of btop
    "not a tree" is always true here. The key `i` reverses an order
    (ADR 0202), and a reversed order lifts no row, as in btop.
11. A hint that names the column itself, or a column that the frame does not
    hold, lifts no row. A row with no value in the column of the lift never
    moves, and neither does a value that is not finite.
12. A table panel lifts no row. Its keys of the sort give a plain order, and
    its first order is the order of the data.

### The limits

13. The field `lift` of a top panel holds two limits, `high` and `low`. Their
    defaults are 30 and 10, the numbers of btop. A limit that the field does
    not state takes its default.
14. The limit `high` takes each place of the number 30 in the loop: the first
    target, the test of the largest value of the top rows, and the test of the
    row at the offset.
15. The limit `low` takes each place of the number 10: the target after a
    calm top, and the start of the largest value of the top rows. btop starts
    that value at 10 too. With the defaults, the order is the order of btop.
    With other limits, a start at `low` keeps the largest value at the target
    of a calm top.
16. The count of the top rows (6) and the count of the moves (11) stay
    constants of the code, `LIFT_TOP_ROWS` and `LIFT_MOVES`. They are counts
    of rows, and not limits of a share. The owner asked for the limits alone.
17. The program rejects the field `lift` on a panel that is not a top panel. It
    rejects a limit that is negative or not finite, a limit that is not a
    number, and a key other than `high` and `low`. Each error has a test.

### The built-in dashboard

18. The panel `processes` of the built-in dashboard states `sort = "lazy"`,
    with no field `lift`. The column `cpu` stays on the screen.

### The colours of the column cpu

19. The field `threshold_columns` of a top panel names more columns that take
    the thresholds of the panel, by their headers. Such a column takes the
    settings of every other column: the scale, the short form, and the bits
    of the panel. It also takes the thresholds of the panel in place of the
    thresholds of its data source. It takes neither the unit, nor the decimal
    places, nor the gradient of the panel.
20. The rule of ADR 0188 stays. The settings of a top panel follow the column
    of its field `sort`, whichever column a key selects. The field adds the
    thresholds alone, and only to the columns that it names.
21. The panel `processes` of the built-in dashboard states
    `threshold_columns = ["cpu"]`. The thresholds 60 and 85 therefore colour
    both `cpu` and `lazy`, whichever column gives the order. The owner of the
    project wrote "put on cpu too" on 2026-12-18.
22. The program rejects the field on a panel that is not a top panel, and a
    name that is empty. A name that no header shows has no effect, as a name
    of the field `sortable` has none.

## Consequences

- The rows of the built-in panel keep their places for a long time. A process
  that uses more than 10 percent of a core now moves up to the top while the
  top rows are calm.
- The settings of a top panel follow the column of its field `sort`
  (ADR 0188). The thresholds 60 and 85 of the built-in panel therefore colour
  the column `lazy` now. The field `threshold_columns` gives them to the
  column `cpu` too, so a busy process keeps its colour in both columns.
- On macOS, each process of another user shows 0 in both columns `cpu` and
  `lazy`, unless the program runs as root. The rows of those processes stand
  at the end of the list.
- The store of sysinfo keeps no list of the processes (ADR 0047). The column
  adds nothing to the store file.
- A later column that states `lift_by` takes the lift with no change to the
  top panel. The key `i` of ADR 0202 turns the lift off for a reversed list,
  as btop does.
- The allocations of a frame rose by the extra column, and the lift itself
  allocates nothing (ADR 0176). The measurements below give the counts.

## Measurements

The budgets of `crates/thunderbox-dashboard/tests/allocations.rs` changed, and
each count is the count of the test with this change:

| budget | before | after |
|---|---|---|
| `APP_BUDGET` | 8150 | 8217 |
| `APP_LARGE_BUDGET` | 15178 | 15350 |
| `EVERY_KIND_BUDGET` | 3545 | 3625 |

The counts stayed the same with the hint `lift_by` of the data source
testdata removed. The rise therefore comes from the column, and not from the
lift. The key `i` and the field `threshold_columns` changed no count.

A probe read the invented list of testdata at each second of 600 seconds. The
lift changed the order in 114 of those seconds, which is about 19 percent. At
the moment `1767931052000`, the plain lazy order starts with `compiler`,
`browser`, and `database`. The lift puts `indexer` and `player` above them.
The top rows are calm, and each of the two holds more than 10 percent in the
column `cpu`. The scene `lazy` of `scripts/record-demo.py` holds that
moment.

The test `a_sample_gives_this_process_a_share_over_its_life` read the test
process itself on one machine. It gave a CPU time of 387 milliseconds and a
share over the life of 38.7 percent.

## Designs that the project rejected

- **A sort order with no column.** btop names the order "cpu lazy", and it
  shows no column of the share over the life. A person then cannot see why a
  row stands above another row. The owner chose a column.
- **A column with a plain sort.** A plain order by the share over the life
  keeps the rows still. A process that starts to use the processor now has a
  small share over its life. It therefore stays low in the list, and a person
  misses it. The lift is the part of btop that prevents this fault.
- **Fixed thresholds in the code.** The owner asked for the limits in the
  dashboard file, with the values of btop as the default.
- **A ready value from the kernel.** The project measured the kernel of macOS
  on 2026-12-09, and it rejected each value:
  - `sysctl` with `KERN_PROC_ALL` gives the fields `p_pctcpu`, `p_estcpu`, and
    `p_cpticks`. Each field was 0 for every process.
  - `proc_pidinfo` with `PROC_PIDTHREADINFO` gives a decayed share for each
    thread, so a list needs one call for each thread. The call answered for
    none of the 227 processes of other users.
  - `/bin/ps` and `/usr/bin/top` see every process, but the program does not
    start a program at each sample (ADR 0135).
  - On Linux, `/proc/PID/sched` holds the value `se.avg.util_avg`. The file is
    text for debug work, and each thread has its own file. Nobody measured it.
  The share over the life needs only the CPU time and the start, which the
  crate `sysinfo` already gives on each system.
- **Each number of btop as a field.** The counts 6 and 11 are counts of rows.
  A person who changes them changes the shape of the rule, and not its
  limits. The field therefore holds the two limits alone.
- **Thresholds that follow the column of the order.** The thresholds could
  move to the column that a key selects. The column `lazy` then loses its
  colours while `cpu` sorts, and the reverse. The owner asked for the colours
  on both columns at once.
- **Thresholds on every column of numbers.** The thresholds 60 and 85 count
  percent. The columns `cputime` and `MemB` count seconds and bytes, so the
  same thresholds there colour nothing that a person can read. The field
  therefore names each column.
