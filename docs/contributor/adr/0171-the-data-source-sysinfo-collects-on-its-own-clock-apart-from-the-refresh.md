# ADR 0171: The data source sysinfo collects on its own clock, apart from the refresh

| field | value |
|---|---|
| Status | Accepted. [ADR 0224](0224-the-sum-of-the-network-adds-the-rate-of-each-interface-that-two-reads-hold.md) replaces the rule for the sample that gives the first rate of an interface. |
| Recorded | 2026-12-08 |
| Source | The owner of the project wrote "implement a separation of collection rate and display refresh rate - by default collection / calculation should be 1000ms and display refresh 2000ms" on 2026-12-08. The owner then wrote "there should be an option to sample when a panel asks, or at some custom rate, and set the process list to sample when its panel asks", and then "yes, make the process list default 2s", on the same day. |
| Code | `Shared`, `Shared::record`, `Shared::record_processes`, `Shared::publish`, `Plan`, `Plan::next`, `Plan::moment_of`, `Clock`, `run`, `Collector`, `Collector::store`, `Collector::processes`, and `LEAD_MS` in `crates/thunderbox-source-sysinfo/src/collect.rs`; `SysinfoSource`, `Schedule`, `Part`, `StoreSampler`, `start_part`, `SysinfoSource::from_declaration`, `SysinfoSource::ready_store`, `SysinfoSource::ready_list`, `SysinfoSource::collect_schedule`, `SysinfoSource::processes_schedule`, `duration_option`, `schedule_option`, `MIN_SAMPLE_GAP`, `COLLECT`, `PROCESSES_OPTION`, `QUERY_MODE`, `DEFAULT_COLLECT`, `DEFAULT_PROCESSES`, `MIN_INTERVAL_MS`, `MAX_INTERVAL_MS`, and `SCHEDULE_VALUES` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `ProcessList`, `ProcessSampler::sample`, `ProcessSampler::sample_if_due`, and `ProcessSampler::take_list` in `crates/thunderbox-source-sysinfo/src/process.rs`; `History::take_from` in `crates/thunderbox-source-sysinfo/src/history.rs`; the function `sysinfo` in `crates/thunderbox/src/sources.rs`; the field `refresh` and the comment above `[source.machine]` in `crates/thunderbox/src/default.toml` |
| Tests | `the_history_holds_one_sample_for_each_interval_while_no_query_runs`, `the_collector_wakes_the_lead_before_each_moment_of_the_grid`, `a_sample_carries_the_moment_of_its_grid_or_the_moment_of_a_late_read`, `the_first_moment_of_the_grid_keeps_the_floor_after_the_first_sample`, `the_next_moment_after_a_sample_on_the_grid_is_the_next_moment_of_the_grid`, `a_late_wake_takes_one_sample_and_no_burst`, `a_wall_clock_that_jumps_back_waits_no_longer_than_one_interval`, `the_list_of_the_processes_takes_a_list_at_each_interval_with_the_moment_of_its_read`, `the_clock_of_the_machine_waits_for_the_time_and_ends_at_the_stop`, and `a_query_can_take_the_lock_of_the_store_while_the_collector_reads_the_machine` in `crates/thunderbox-source-sysinfo/src/collect.rs`; `a_declaration_with_no_option_collects_each_second_and_takes_a_list_each_2_seconds`, `a_declaration_gives_each_part_the_schedule_that_it_states`, `the_options_collect_and_processes_accept_each_end_of_their_range`, `the_options_collect_and_processes_return_an_error_for_a_duration_below_250_ms`, `the_options_collect_and_processes_return_an_error_for_a_duration_above_one_minute`, `the_options_collect_and_processes_return_an_error_for_a_text_that_is_not_a_duration`, `the_options_collect_and_processes_return_an_error_for_a_value_that_is_not_a_text`, `a_declaration_with_another_option_returns_an_error`, `in_the_mode_query_a_query_takes_a_sample_and_no_thread_starts`, `in_the_mode_query_the_first_query_of_a_temperature_takes_a_sample_at_once`, `in_the_mode_query_a_query_of_the_processes_takes_a_list_and_no_thread_starts`, `in_the_mode_of_an_interval_a_query_of_the_processes_takes_no_list`, `in_the_mode_of_an_interval_a_query_of_the_processes_reads_the_last_list`, `the_first_query_of_the_processes_starts_the_thread_of_the_list_and_no_thread_of_the_store`, `a_new_data_source_holds_one_sample_and_runs_no_thread`, `the_first_query_of_a_signal_starts_the_collector`, `the_collector_stops_when_the_data_source_is_dropped`, `a_query_takes_no_sample`, `a_query_of_the_temperature_asks_the_collector_for_the_sensors`, and `a_query_of_the_interfaces_asks_the_collector_for_each_interface` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `take_from_moves_each_staged_sample_and_leaves_the_staging_empty` in `crates/thunderbox-source-sysinfo/src/history.rs`; `build_gives_a_sysinfo_source_the_collection_that_its_declaration_states`, `build_returns_the_error_of_the_option_collect`, `build_returns_the_error_of_the_option_history`, and `the_dashboard_inside_the_program_refreshes_each_2_seconds_and_takes_the_default_schedules` in `crates/thunderbox/src/sources.rs`; `the_title_bar_of_the_built_in_dashboard_reads_refresh_2000_ms` and `a_dashboard_with_no_refresh_refreshes_on_no_clock_and_its_sysinfo_source_collects_each_second` in `crates/thunderbox/src/main.rs`; `the_panel_of_the_processes_lists_the_process_that_runs_this_test` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0037](0037-the-refresh-continues-while-the-window-stands-still.md), [ADR 0038](0038-a-sysinfo-sample-carries-the-moment-of-the-machine.md), [ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md), [ADR 0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md), [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [ADR 0136](0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md), [ADR 0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md), [ADR 0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md), [ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md), [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md) |

## Context

A reader measured these facts on `main` at `c6cb774`:

1. The field `refresh` of a dashboard sets the time between two sets of
   queries. A dashboard that states no `refresh` refreshes on no clock.
2. The built-in dashboard `crates/thunderbox/src/default.toml` stated
   `refresh = "1s"`. Its title bar read `refresh 1000 ms`.
3. The data source sysinfo took a sample only when a query asked, and it took
   no sample within 250 ms of the sample before (`MIN_SAMPLE_GAP`). The query
   stamped the sample with `QueryRequest::now` (ADR 0038). The refresh of the
   screen therefore also set how often the program read the machine, and how
   fine the history was (ADR 0160, context fact 2).
4. The module comment of the crate stated "This crate starts no task of its
   own". The trait `DataSource` gives a data source no place to stop a task,
   but a type can stop its own thread in `Drop`.
5. The data source testdata computes each value from the time, and the data
   source prometheus asks a server that collects by itself. Neither collects.
6. One sample of the machine took 0.6 to 1.1 ms. A sample that also read the
   sensors took 62 to 126 ms. A release build measured 20 samples of each kind
   on a Mac under a load average of about 30.
7. ADR 0135 holds the rule of the owner that no program starts at each sample.
8. The query of `processes` took a list of the processes when a panel asked,
   at most one each 250 ms. It held the one lock of the data source for that
   read. One list of 1,015 processes took 13.6 ms in a release build. The other
   queries of the data source in the same refresh waited for that lock. The
   runtime publishes the answers of a refresh when the last query ends.

The owner asked for a collection of 1 second and a refresh of the screen of
2 seconds. The owner then asked for an option of two modes, for the store and
for the list of the processes. The first mode samples when a panel asks. The
second mode samples at a rate that a person states. The owner chose a rate of
2 seconds as the default of the list.

## Decision

1. **Two options.** A declaration of the kind `sysinfo` accepts the option
   `collect` for the store and the option `processes` for the list of the
   processes. Each option takes one of two values, and the type `Schedule`
   holds the value:
   - a duration from `"250ms"` to `"1m"`, in the form of the option
     `history`, with both ends in the range. This is the mode of an interval;
   - the text `"query"`, in lowercase letters. This is the mode `query`.

   The default of `collect` is `"1s"`, and the default of `processes` is
   `"2s"`. The constants `DEFAULT_COLLECT` and `DEFAULT_PROCESSES` of `lib.rs`
   are the one place of each default.
2. **The errors.** One function, `duration_option`, reads the durations of the
   three options, and it writes the errors in the form of the errors of
   `history`. The options `collect` and `processes` name both values:

   ```
   the option processes of a sysinfo source holds "100ms", and the value must be "query" or a duration from 250ms to 1m
   ```

   A text that is neither `"query"` nor a duration adds the reason of
   `parse_duration_ms`. Any other option returns
   `a sysinfo source has no option "NAME"; it takes history, collect, and processes`.
3. **The mode `query`.** A query takes a sample when a panel asks, on the path
   of the query. It takes no sample within 250 ms of the sample before. No
   thread runs for that part. For the store, this mode keeps each rule before
   this record:
   - the first query takes the first sample;
   - the sample carries the moment `now` of the query (ADR 0038);
   - the first query of a temperature takes a sample at once (ADR 0104,
     rule 5).

   For the list, the query takes the list, as before (ADR 0047).
4. **The first sample in the mode of an interval.** Each constructor,
   `SysinfoSource::new` and `SysinfoSource::from_declaration`, takes the first
   sample of the store on the thread of the caller. The first query therefore
   gets a point.
5. **The collector is a thread.** In the mode of an interval, the first query
   of a signal of the store starts a thread named `thunderbox-sysinfo`. The
   thread owns the `Sampler`, and it takes a sample at each interval, whether a
   query asks or not. The store therefore holds one sample for each interval. A
   query of `processes` starts no thread of the store, and a data source that
   no panel asks starts no thread.
6. **The stop.** The data source holds the sender of a channel and the handle
   of the thread. The thread waits with `recv_timeout` on the receiver of that
   channel. A drop of the data source drops the sender, so the wait ends at
   once. `Drop` then joins the thread, so the thread ends before the drop
   returns.
7. **The lock.** The thread reads the machine into a second `History` that it
   owns, with no lock. It then takes the lock of the shared store, and
   `History::take_from` moves the new samples into that store. It also writes
   the totals of the sample. A query never waits for a read of the machine.
8. **A query takes no sample.** In the mode of an interval, a query reads the
   store. The thread owns the sampler, so a query cannot take a sample.
9. **The grid.** The moments of the samples are the whole multiples of the
   interval on the wall clock, counted from the Unix epoch. The thread wakes
   200 ms before each such moment (`LEAD_MS`), and it reads the machine.
10. **The moment of a sample.** A read that starts inside the lead gives the
   sample the moment of its grid. Each other read gives the sample the moment
   of the read: a read after the moment of the grid because the wake came
   late, and a read before the lead because the wall clock moved back. The
   moment of a sample is therefore never earlier than its read, and never more
   than 200 ms later. In the mode of an interval, this replaces the rule of
   ADR 0038 that a query stamps the new sample with `now`. The intent of
   ADR 0038 holds: no sample carries a moment of a window in the past.
11. **The next moment.** After a sample at the moment `last`, the next moment
    is the later of two moments of the grid. The first is the first moment at
    or after `last` plus 250 ms. The second is the first moment whose wake lies
    after the present moment. When the first moment lies more than one
    interval, plus 250 ms, plus the lead, after the present moment, the wall
    clock moved back. The thread then takes the second moment alone.
12. **The sensors.** A query of `temperature.cores` sets a flag. In the mode
    of an interval, the thread starts the reads of the sensors before its next
    sample. The first answer of that query therefore holds no point. In that
    mode, this replaces rule 5 of ADR 0104, "The first such query forces a
    sample and a read". The reads still come one time each 5 seconds.
13. **The network interfaces.** A query of `network.rx.interfaces` or
    `network.tx.interfaces` sets a second flag, and it takes no sample. The
    thread calls `Sampler::start_interfaces` before its next sample. Rule 11 of
    [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
    therefore holds: a data source that no panel asks for the interfaces
    records no interface. The first sample after the flag gives no rate, so an
    interface appears at the second sample of the thread after the query.
14. **The list of the processes.** In the mode of an interval, which is the
    default with 2 seconds, the first query of `processes` starts a second
    thread, named `thunderbox-processes`. That thread owns the
    `ProcessSampler`, and it takes a list on the grid of its own interval, 200
    ms before each moment. A query reads the last list, and it takes none. The
    list carries the moment of its read, and not the moment of the grid: a
    window shows the list only when it holds that moment, so a list with a
    later moment could miss a refresh. The first answer holds no row. The list
    has a lock of its own, which the thread holds only to replace the list. The
    list keeps no past, as ADR 0047 states.
15. **The thread of the list keeps its clock.** The thread takes a list at each
    interval until the data source drops, also while no panel asks for the
    list. The thread of the store follows the same rule.
16. **The field `refresh` keeps its rules.** It sets the sets of queries and
    the panels that a set draws, as before. A dashboard with no `refresh` still
    refreshes on no clock.
17. **The built-in dashboard.** `default.toml` states `refresh = "2s"`. Its
    table `[source.machine]` states neither `collect` nor `processes`, so it
    takes both defaults: a sample each second, and a list each 2 seconds.
    Comments name each value and its reason.
18. **No thread starts a program.** The thread of the store calls
    `Sampler::sample`, which reads the crate `sysinfo`, files of the kernel, and
    the call of `macos_vm` (ADR 0148). The thread of the list calls
    `ProcessSampler::sample`, which asks the program `id` for a name only as
    ADR 0135 states: one time for each number of a user. ADR 0135 holds.

Each other rule of ADR 0038, ADR 0047, ADR 0104, and ADR 0160 holds.

### Details that this record decided

The request of the owner did not state these details:

1. **A thread, and not a task of tokio.** The tests of
   `crates/thunderbox/src/main.rs` build the sources outside the async runtime
   (`runtime_of`). The tests of the crate run each query with a `block_on` that
   holds no runtime. A program that embeds the crate need not hold a runtime of
   tokio. A thread needs none of these, and a read of 126 ms then blocks no
   worker of the runtime.
2. **The thread starts at the first query.** A dashboard that declares the
   source and shows no panel of it then costs one sample at the start, and no
   thread. After the first query the thread runs until the drop, also while no
   panel asks. A panel inside a collapsed row then finds a whole history when
   the row opens.
3. **The lead is 200 ms.** The read with the sensors took up to 126 ms. A
   lead of 200 ms is less than the floor of 250 ms. No wake therefore lies on
   a moment of the grid of any interval in the range.
4. **The upper end of the range is 1 minute.** It equals the shortest history,
   so each store holds at least two samples of a series. A person who wants
   24 hours of history at a small cost can state `collect = "1m"`: 1,441
   samples of each series.
5. **The list of the processes takes the mode of an interval by default.** The
   owner chose 2 seconds. A list of 1,015 processes took 13.6 ms, and in the
   mode `query` each refresh waited for that read before it showed its
   answers. With the thread, a refresh of the built-in dashboard ends in
   1.2 ms in place of 15 ms (see "Measurements"). The share of a process covers
   a fixed interval of 2 seconds, whatever the refresh is. The cost is the
   first answer, which holds no row.
6. **The list and the store take two threads.** Each thread runs the loop
   `run` with one job and one grid. One thread for both would need a loop
   with two grids. It would also need a wake for the first query of the second
   part, because that query can arrive during a wait. A thread costs little
   beside a list of 13.6 ms.
7. **The mode `query` takes the text `"query"`.** The value names the event
   that takes the sample: a query. A duration and this text never meet, so one
   option holds both modes.
8. **The built-in dashboard states no `collect` and no `processes`.** The
   scene `app` of `scripts/record-demo.py` replaces the two lines
   `[source.machine]` and `kind = "sysinfo"`. A third line, `collect = "1s"` or `processes = "2s"`,
   would stay under the table of testdata. Testdata returns an error for an
   option that it does not know.
9. **The loop takes a clock.** `run` takes a `Clock` with two methods: the
   present moment of the wall clock, and a wait. The thread passes the clock of
   the machine. A test passes a made-up clock, as `tick_at` and `Moment` of the
   runtime do (ADR 0136, rule 8). The paused clock of tokio does not reach a
   thread.
10. **No test counts the samples of a thread on the clock of the machine.**
   The tests of the loop drive a made-up clock. A separate test checks the two
   answers of the clock of the machine: a wait that reaches its time, and a
   wait after the stop. The program reads each mode through
   `SysinfoSource::collect_schedule` and `SysinfoSource::processes_schedule`,
   so its tests check the options with no wait. A test that counted the
   samples of a real thread over 2 seconds could return an error on a machine
   under load.

### The parts that read the time between frames

The brief of this change named seven parts. Each part keeps its rule with a
refresh of 2 seconds and a collection of 1 second:

1. **The clock of the title bar.** The time now still changes each second.
   `BarFacts` holds the second, and `must_draw` draws a frame for a new second.
   The program therefore still draws about one frame each second. The numbers
   change in every second frame. A clock that changed each 2 seconds would read
   as a clock that stopped.
2. **The sentence about the age of the numbers.** The row writes
   `The numbers are N seconds old.` at an age of 5 seconds or more. The age
   counts from the moment when the set of queries asked. A refresh of 2 seconds
   keeps the age below 5 seconds, so the row stays quiet, as before. The age
   does not count from the newest sample, which is never older than the moment
   of the ask.
3. **The window that follows the clock.** The runtime names the window at the
   start of each set of queries. The window therefore moves by 2 seconds in
   each frame that holds new numbers. The status row names a window behind the
   present moment by the same rule as before.
4. **The steady rules of the charts (ADR 0113, ADR 0155, ADR 0158).** A moment
   keeps its step, so a chart moves by whole columns of dots, or by whole cells,
   as before. Each refresh now adds two samples. A refresh of a whole count of
   seconds starts on the whole second. The sample of that second is in the
   store 103 ms or more before it (see "Measurements"). The newest point
   therefore stands in the last column, as it did when the query took the
   sample. A frame between two refreshes draws the same snapshot, so a chart
   does not move in that frame.
5. **The band of the percentile end (ADR 0167).** `KeptAxes` in
   `crates/thunderbox-dashboard/src/kept.rs` keeps an end from one frame to
   the next. Rule 11 of ADR 0167 states that the rule gives the same end when
   it runs two times on the same values. A frame between two refreshes draws
   the same values, so it changes no end. The band therefore needs no change.
   The data still holds one sample each second, so a burst of one second still
   reaches the percentile.
6. **The footprint of the program (ADR 0127).** `OwnUsage` reads the share of
   the processor and the memory of the program at most one time each second, on
   the loop of the program. That read does not depend on the refresh. The share
   now also counts the thread of the collector, which belongs to the same
   process.
7. **`DashboardRuntime::plot_dots_of` (ADR 0023).** The method reads the width
   of a panel, the marker, and the label column. It reads no time, so a refresh
   of 2 seconds changes no point limit. A round step of 1 second holds one
   sample in each step at a collection of 1 second. A step that is shorter than
   the collection holds no sample in some columns, and the chart draws its line
   across them (ADR 0155, rule 5).

## Consequences

- The built-in dashboard sends half the sets of queries, and its title bar
  reads `refresh 2000 ms`. The program uses less of the processor. In the last
  three rounds, `main` at `598e76f` used 2.28 to 2.47 percent of one processor.
  This change used 1.35 to 1.77 percent with the list at the query, and 1.20 to
  1.63 percent with the list on its thread each 2 seconds. Each version takes
  one list each 2 seconds, and the difference of the last two lies inside the
  noise of the machine. The section "Measurements" holds each run.
- A refresh of the built-in dashboard waits for no read of the processes. A
  set of queries took 15.0 ms on `main` and 14.9 ms with the list at the query,
  because each set waited for a list of 13.6 ms. It took 1.2 ms with the list
  on its thread.
- The first answer of `processes` holds no row, because the thread of the list
  has taken no list yet. The thread takes its first list 250 ms or more after
  that query, on the next whole multiple of 2 seconds. The panel `processes`
  of the built-in dashboard therefore shows `no data` for 2 to 4 seconds after
  the start. The first list reports a share of 0 for each process, and the list
  after it reports the shares.
- A person who wants the rule before this record states `collect = "query"`
  and `processes = "query"`.
- The history of a sysinfo source no longer depends on the refresh. A
  dashboard that states neither option keeps its refresh, and its source
  collects each second. A dashboard that refreshes faster than its collection
  draws the same newest sample more than one time. Such a dashboard can state a
  shorter `collect`.
- A dashboard that refreshed each 250 ms took 4 samples each second before
  this change, and it now takes one. Each dashboard of the project that reads
  sysinfo refreshes each second or each 2 seconds.
- The first answer of `temperature.cores` holds no point, and the next refresh
  holds the temperature. The built-in dashboard shows the temperature of each
  core from its second refresh, up to 2 seconds after the start.
- The rule of count of ADR 0160 now guards against a caller that gives many
  samples one moment. The collector keeps the gap of 250 ms, so it never meets
  the rule.
- [ADR 0037](0037-the-refresh-continues-while-the-window-stands-still.md)
  keeps its decision. Its first reason no longer holds in the mode of an
  interval, because the store fills without a query. Its status names this
  record.
- [ADR 0038](0038-a-sysinfo-sample-carries-the-moment-of-the-machine.md),
  [ADR 0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md),
  and [ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md)
  each name this record in their status. Each names the rule that this record
  replaces in the mode of an interval. The mode `query` keeps their rules.
- The items 1.10 and 3.5 of `docs/contributor/open-findings.md` named the
  distance between two samples as the refresh. This change repairs both
  facts. Item 1.10 leaves that file, and item 3.5 keeps its fact about the
  swap.
- The scene `app` reads `default.toml`, so its title bar now reads
  `refresh 2000 ms`, and its panels move each 2 seconds. No scene reads the
  data source sysinfo (`machine_fault` of `scripts/record-demo.py`), so the
  collection and the thread of the list reach no picture.

## Measurements

**The processor time.** A release build of each commit ran the built-in
dashboard in a pseudo-terminal of 110 by 32 cells. A script waited 5 seconds,
read the processor time of the program with `/bin/ps -o time=`, waited 60
seconds, and read the time again. The two builds ran in turn, and other work
ran on the machine, with a load average from 16 to 32:

| build | refresh | collection | processor time in 60 s | share of one processor |
|---|---|---|---|---|
| `main` at `c6cb774` | 1 s | at each query | 1.19 s | 1.98 percent |
| `main` at `c6cb774` | 1 s | at each query | 1.23 s | 2.05 percent |
| this change | 2 s | 1 s | 0.79 s | 1.32 percent |
| `main` at `c6cb774` | 1 s | at each query | 1.29 s | 2.15 percent |
| this change | 2 s | 1 s | 0.83 s | 1.38 percent |

The same script measured the change again after a rebase onto `main` at
`598e76f`. That `main` holds the groups of series of ADR 0169. The load average
lay from 2 to 15:

| build | refresh | collection | processor time in 60 s | share of one processor |
|---|---|---|---|---|
| `main` at `598e76f` | 1 s | at each query | 1.02 s | 1.70 percent |
| this change | 2 s | 1 s | 0.65 s | 1.08 percent |
| `main` at `598e76f` | 1 s | at each query | 1.06 s | 1.77 percent |
| this change | 2 s | 1 s | 0.74 s | 1.23 percent |

The same script measured three builds in turn, three rounds, after the option
`processes` arrived. The load average lay from 3 to 36. The column `list`
names the mode of the list of the processes:

| build | refresh | collection | list | share of one processor in the three rounds |
|---|---|---|---|---|
| `main` at `598e76f` | 1 s | at each query | at each query | 2.28, 2.47, and 2.28 percent |
| this change | 2 s | 1 s | `"query"` | 1.77, 1.55, and 1.35 percent |
| this change | 2 s | 1 s | `"2s"`, the default | 1.63, 1.20, and 1.33 percent |

**The time of one list of the processes.** A temporary test of a release build
took 21 lists, 250 ms apart, on a machine of 1,015 processes. One list took
13.6 ms as the median, and from 13.2 ms to 15.0 ms.

**The time of a set of queries.** A temporary test ran the built-in dashboard
in a release build, with the data source of the machine. It waited for the
thread of the list, and then it started 21 refreshes, 300 ms apart. It timed
each from `refresh` to the end of the set:

| build | list | median | from | to |
|---|---|---|---|---|
| `main` at `598e76f` | at each query, under the one lock of the data source | 15.0 ms | 13.7 ms | 75.0 ms |
| this change | `"query"`, under a lock of the list alone | 14.9 ms | 13.7 ms | 23.0 ms |
| this change | `"2s"`, on its thread | 1.2 ms | 1.2 ms | 2.4 ms |

On `main`, the other queries of the data source waited for the lock of the list
read, and the set waited for the last query. With `"query"`, the other queries
take another lock and wait for nothing, but the set still waits for the query
of the list. With the thread, no query reads the processes.

**The time of one sample.** A temporary test of a release build took 20
samples of each kind, 250 ms apart. A plain sample took 0.6 to 1.1 ms. A sample
that read the sensors took 62 to 126 ms.

**The end of each sample against its moment.** A temporary test ran the loop of
the collector for 20 samples on the clock of the machine. The sensors were on,
and the interval was 1 second. Each sample carried a whole second. Each sample
reached the store 103 to 198 ms before its whole second. The three samples that
read the sensors reached it 103, 123, and 124 ms before.

**The column of the newest point.** A computation took a chart with the exact
step of a window of 2 minutes on 132 columns of dots. It took 10,000 refreshes
of 2 seconds on whole even seconds, and each window ended 2 ms after its
second:

| moment of the newest sample | refreshes whose newest point leaves the last column |
|---|---|
| the moment of the grid, which this record takes | 0 of 10,000 |
| the moment of the read, 200 ms before the second | 4,000 of 10,000 |
| the moment of the read, on a round step of 1 second | 10,000 of 10,000 |

## Designs that the project rejected

- **A field `collect` on the dashboard.** The data sources prometheus and
  testdata do not collect, so the field would mean nothing to them. Two
  sysinfo sources of one dashboard could not state two intervals.
- **A sample at each query.** The refresh then sets the history. A refresh of
  2 seconds would give one sample each 2 seconds, and the owner asked for one
  each second.
- **A task of tokio.** Each constructor would need a runtime. The tests of
  `crates/thunderbox/src/main.rs` and of the crate build the source with no
  runtime. A read of up to 126 ms would also block a worker of the runtime.
- **A thread that starts with the data source.** A dashboard that declares the
  source and shows no panel of it would read the machine each second for no
  reader.
- **A thread on a free clock.** A thread that counts its interval from its own
  start takes its samples at a phase that differs from one run to the next. A
  phase near the whole second races the refresh, so the newest point jumps
  between two columns from one frame to the next. Each other phase puts the
  newest point up to one second before the right edge.
- **The moment of the read, with the lead.** The newest point then stands
  200 ms before the end of the window. The table of "Measurements" shows the
  result. The point leaves the last column in 4,000 of 10,000 refreshes on an
  exact step, and in each refresh on a round step of 1 second.
- **A lock over the read.** A query would wait up to 126 ms for a read with
  the sensors. The test
  `a_query_can_take_the_lock_of_the_store_while_the_collector_reads_the_machine`
  fails on this design.
- **The thread of the list stops while no panel asks.** The list keeps no
  past, so a list that no panel reads is lost work: 13.6 ms each 2 seconds,
  about 0.7 percent of one processor. A thread that stopped would give, at its
  return, a share over the whole pause, or a list with a share of 0 for each
  process. It would also need a rule for the time without a query. The thread
  of the store keeps its clock for the history, and the list follows the same
  rule.
- **The list on the thread of the store, at the interval of the store.** The
  list would cost 13.6 ms each second at the default, and the owner chose
  2 seconds for the list.
- **The mode `query` as the default of the list.** Each refresh then waits for
  a list of 13.6 ms. The owner chose a rate of 2 seconds.
- **The moment of the grid for the list.** A query shows the list only when
  its window holds the moment of the list. A list can carry a moment 200 ms
  after its read. A refresh that starts inside those 200 ms would then miss
  the list, and the panel would show `no data` for that refresh. The key `r`
  can start such a refresh.
- **The first query of a temperature reads the sensors itself.** That query
  would take a sample, and it would take 62 to 126 ms.
