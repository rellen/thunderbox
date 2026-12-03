# ADR 0114: A refresh follows a fixed clock

| field | value |
|---|---|
| Status | Accepted. [ADR 0136](0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md) replaces the rule for the phase of the clock of an interval that is a whole count of seconds. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `crates/thunderbox-dashboard/src/runtime.rs`, `crates/thunderbox/src/main.rs`, `crates/thunderbox-dashboard/examples/full_embed.rs` |
| Tests | `sixty_refreshes_of_one_second_take_sixty_seconds_when_each_wake_is_late`, `the_due_moments_do_not_move_when_one_wake_is_late`, `a_wake_that_comes_three_and_a_half_intervals_late_starts_one_refresh`, `a_wake_exactly_one_interval_late_gives_the_next_moment_of_the_clock`, `the_time_until_the_next_refresh_falls_from_the_interval_to_zero`, `a_dashboard_with_no_interval_gives_no_time_until_a_refresh`, `the_time_until_a_refresh_is_none_while_a_set_of_queries_runs`, `a_refresh_that_the_interval_did_not_start_sets_the_clock_from_its_own_start`, `next_due_keeps_the_fixed_clock`, `the_wait_of_the_loop_is_the_smaller_of_one_wake_and_the_time_until_a_refresh`, `the_wait_of_the_loop_is_never_zero`, `the_first_call_of_the_terminal_waits_for_the_time_that_the_loop_chose` |
| Related | [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0101](0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md), ADR 0113 |

## Context

`DashboardRuntime::tick` started a refresh at the first wake after the interval
passed since the last refresh. The loop of the program wakes at least each 100
milliseconds. A refresh was therefore late by a part of that wake, and the next
interval started from that late moment. The lateness added up, and the
dashboard ran slow against the clock of a data source. A data source such as
`sysinfo` samples each second.

A reader measured the fault. The dashboard `dashboards/variables.toml` has
`refresh = "1s"`. The mean time between two frames was 1,026.7 milliseconds in a
debug build, and 1,022.6 milliseconds in a release build. Section 5.2 of
`docs/contributor/architecture.md` holds the method.

## Decision

The runtime keeps the moment when the interval starts the next refresh.

1. **A fixed clock.** After a refresh that the interval started, the next due
   moment is the last due moment plus the interval. It is not the moment of the
   wake plus the interval. A late wake therefore delays one refresh and no
   later refresh.
2. **A wake at the due moment.** `DashboardRuntime::time_until_refresh` returns
   the time until the next due moment. The loop of the program waits for an
   event no longer than that time, and no longer than 100 milliseconds. The
   function `wait_of` chooses the wait. The example `full_embed` holds the same
   function. A program that ignores the method still works. Its refreshes are
   late by a part of its own wait, and the error does not add up.
3. **A loop that fell behind.** A wake can come more than one interval after
   the due moment, because the machine slept or a draw took long. The runtime
   then starts one refresh, and it starts none for each missed interval. The
   next due moment is the first moment of the fixed clock that lies after the
   wake.
4. **A refresh that the interval did not start.** These events start a set of
   queries through `start`: the key `r`, a new variable, a new time range, a
   new marker, a new area, a collapsed row, and a resize. `start` sets the next
   due moment to one interval after its own start. The runtime held this rule before this
   record, and the rule stays. The change does not alter when such a refresh
   runs.
5. **No interval.** A dashboard with no `refresh` starts no refresh by itself.
   `time_until_refresh` returns `None`, and the loop waits 100 milliseconds.
6. **The records 0094 and 0101 hold.** A wake that draws no frame writes no
   byte.

## Consequences

- `time_until_refresh` returns `None` while a set of queries runs, because
  `tick` starts nothing then. A zero would make the loop spin until the set
  ends. The loop also never waits less than 1 millisecond. A wait of zero for
  ever is a fault, and the test `the_wait_of_the_loop_is_never_zero` holds that
  rule.
- A set of queries that takes longer than the interval skips the due moments
  that pass. The refresh that follows starts at the first wake after the set
  ends, and the next due moment lies on the fixed clock again.
- A caller that never calls `time_until_refresh` keeps the old wait, and its
  refreshes stay late by a part of that wait.
- The loop wakes a little more often than before, at each due moment. The
  processor time did not change in a measurable way.

## Measurements

The script starts the program in a pseudo-terminal of 110 by 32 cells, and it
sends no key for 60 seconds. It records the time at which each frame arrives.
The dashboard is `dashboards/variables.toml`, which reads the data source
testdata with `refresh = "1s"`. The table ignores the first gap, which holds the
start of the program. The processor time comes from `getrusage(RUSAGE_CHILDREN)`.

| build | loop | smallest gap | largest gap | mean gap | processor time |
|---|---|---|---|---|---|
| debug | before | 1,016 ms | 1,061 ms | 1,026.7 ms | 0.544 s |
| debug | after | 959 ms | 1,041 ms | 1,000.1 ms | 0.518 s |
| release | before | 1,008 ms | 1,063 ms | 1,022.6 ms | 0.122 s |
| release | after | 954 ms | 1,043 ms | 1,000.1 ms | 0.111 s |

The smallest and largest gaps of the after runs come from the time at which the
script reads the pseudo-terminal. One late read makes one short gap and one
long gap that sum to about 2,000 milliseconds. The mean is the measure of the
clock.

Section 4.3 of `CLAUDE.md` asks for a check of each test. Three changes of the
code each made tests fail:

| change of the code | tests that failed |
|---|---|
| the next due moment from the wake, with no fixed clock | `sixty_refreshes_of_one_second_take_sixty_seconds_when_each_wake_is_late`, `the_due_moments_do_not_move_when_one_wake_is_late`, `a_wake_that_comes_three_and_a_half_intervals_late_starts_one_refresh` |
| the wait of the loop fixed at 100 milliseconds | `the_wait_of_the_loop_is_the_smaller_of_one_wake_and_the_time_until_a_refresh` |
| one refresh for each missed interval | `a_wake_exactly_one_interval_late_gives_the_next_moment_of_the_clock`, `a_wake_that_comes_three_and_a_half_intervals_late_starts_one_refresh`, `next_due_keeps_the_fixed_clock` |

## Designs that the project rejected

- **A shorter fixed wait of the loop, 10 milliseconds.** The loop would wake ten
  times more often, and the mean lateness of a refresh would still be a part of
  the wait. The error would not grow, but the program would pay ten times the
  wakes for it.
- **A refresh on whole seconds of the wall clock.** Nobody asked for it. Two
  dashboards would also load a data source at the same moment.
- **One refresh for each missed interval.** A machine that slept would start a
  burst of sets of queries at once.
