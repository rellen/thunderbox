# ADR 0136: A refresh of a whole count of seconds starts on the whole second

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `crates/thunderbox-dashboard/src/runtime.rs`, `crates/thunderbox/src/main.rs`, `crates/thunderbox/tests/cli.rs`, `crates/thunderbox-dashboard/tests/runtime.rs`, `scripts/record-demo.py` |
| Tests | `the_first_set_of_queries_runs_at_once_and_the_next_one_is_due_at_the_whole_second`, `a_refresh_of_a_whole_count_of_seconds_starts_at_each_whole_multiple_of_the_interval`, `an_interval_that_is_not_a_whole_count_of_seconds_keeps_the_steady_clock`, `a_late_wake_does_not_move_the_whole_second_of_the_next_refresh`, `a_wake_that_comes_some_intervals_late_starts_one_refresh_and_keeps_the_grid`, `a_wake_exactly_one_interval_late_gives_the_whole_second_after_the_wake`, `the_time_until_a_refresh_falls_to_zero_at_the_whole_second`, `a_wall_clock_that_jumps_forward_starts_one_refresh_and_no_burst`, `a_wall_clock_that_jumps_back_delays_the_next_refresh_by_no_more_than_one_interval`, `the_time_until_a_refresh_on_the_wall_clock_is_never_longer_than_one_interval`, `a_set_of_queries_that_the_interval_did_not_start_does_not_move_the_whole_second`, `a_new_value_of_a_variable_does_not_move_the_whole_second`, `an_interval_of_whole_seconds_takes_the_wall_clock_and_each_other_interval_takes_the_steady_clock`, `next_on_the_grid_gives_the_first_whole_multiple_after_a_moment`, `a_refresh_of_one_second_starts_at_the_next_whole_second_of_the_clock_of_the_machine`, `the_screen_waits_for_the_answer_of_a_refresh_that_is_due_now`, `the_screen_waits_for_the_answer_of_the_set_of_queries_that_runs`, `an_answer_that_arrived_after_the_loop_read_the_snapshot_is_near`, `the_screen_waits_for_no_answer_while_no_set_of_queries_runs_and_none_is_due`, `the_frame_of_a_new_second_waits_for_the_answer_of_a_young_set_of_queries`, `the_frame_of_a_new_snapshot_waits_for_the_answer_of_a_young_set_of_queries`, `a_frame_waits_no_longer_than_the_hold`, `a_frame_does_not_wait_while_no_answer_is_near`, `the_frame_of_a_key_and_the_frame_of_a_new_size_do_not_wait`, `the_first_frame_does_not_wait`, `the_loop_wakes_soon_while_a_young_set_of_queries_runs`, `the_loop_wakes_at_once_for_a_frame_that_it_held_when_no_young_set_runs`, `the_hold_leaves_the_wait_alone_when_no_frame_waits_and_no_young_set_runs`, `the_wait_of_a_hold_is_never_zero_and_never_passes_the_end_of_the_hold`, `an_idle_dashboard_that_refreshes_each_second_draws_no_more_than_three_frames_each_second_and_one_more_for_a_key`, `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame` |
| Related | [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0101](0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0114](0114-a-refresh-follows-a-fixed-clock.md), [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md) |

## Context

The program drew two frames each second for a dashboard with `refresh = "1s"`.
A frame is one complete draw of the cells of the screen. The time now of the
title bar changes at each whole second, and that change drew one frame.
ADR 0119 states that rule. The refresh followed the fixed clock of ADR 0114.
The first moment of that clock was the start of the program, so the answer
arrived at another moment of the second. The answer drew the second frame.

A reader measured the fault. The section "Measurements" gives the method. The
program drew 21 frames in 10 seconds. The frame of the time now came a median
of 58 milliseconds after the whole second. The frame of the numbers came 208,
438, and 643 milliseconds after it in three runs. A person saw the time now
and the numbers change at two moments of each second.

The owner of the project decided on 2026-12-03 with the words "Refresh on the
whole second". A refresh interval that is a whole count of seconds starts each
refresh at a whole second of the clock. The numbers and the time now then
change in one frame. The first refresh still runs at once.

ADR 0114 rejected a refresh on whole seconds, because nobody asked for it. The
owner now asks for it. ADR 0114 also named a cost of that design, and the
section "Consequences" of this record states that cost.

This record uses three terms:

- The wall clock is the clock of the machine that tells the time of day. A
  person can set it, so it can jump forward and back.
- A steady clock is a clock that counts the time that passes. No person can
  set it.
- The grid of an interval is a set of moments of the wall clock. Each moment
  is a whole multiple of the interval after the Unix epoch. The Unix epoch is
  the start of the year 1970 in UTC.

## Decision

The runtime selects the clock of the refreshes from the interval.

1. **Two clocks.** An interval that is a whole count of seconds follows the
   wall clock. The intervals `1s`, `5s`, and `1m` are examples. Each other
   interval follows the steady clock of ADR 0114, with the rules of that
   record. The intervals `500ms` and `1500ms` are examples. The type `Due` in
   `runtime.rs` holds the due moment of each kind, and `Due::first` selects
   the kind.
2. **The grid.** A refresh of the wall clock is due at each moment of the grid
   of its interval. An interval of 1 second is due at each whole second. An
   interval of 5 seconds is due at the seconds 0, 5, 10, and so on of each
   minute. An interval of 1 minute is due at the second 0 of each minute.
3. **The first set of queries runs at once.** The runtime starts the first set
   when it starts, as before. The next refresh is due at the first moment of
   the grid after that start.
4. **A late refresh keeps the grid.** A wake is one pass of the loop of the
   program. A wake that comes late starts the refresh, and the next refresh is
   due at the first moment of the grid after that wake. A wake that comes more
   than one interval late starts one refresh. ADR 0114 states the same rule
   for its clock.
5. **A set of queries that the interval did not start does not move the
   grid.** Each of these events starts such a set at once, as before:
   - the key `r`;
   - a new time range;
   - a new value of a variable;
   - a new marker;
   - a new area;
   - a collapsed row.

   The due moment of the wall clock stays where it is. ADR 0114 moves the due
   moment of the steady clock after such a set, and that rule stays for the
   steady clock.
6. **A wall clock that jumps.** The due moment is never later than the first
   moment of the grid after the present moment of the wall clock. Two rules
   follow:
   - A wall clock that jumps forward passes the due moment. The runtime
     starts one refresh, and the next one is due at the first moment of the
     grid after the new time. The runtime starts no burst of refreshes.
   - A wall clock that jumps back leaves the due moment far away. The runtime
     starts no refresh for the jump. It takes the first moment of the grid
     after the new time as the due moment, and it keeps that moment. The
     runtime therefore waits no longer than one interval after the jump.
7. **The runtime compares the wall clock, in whole milliseconds.** `tick`
   starts a refresh when `now_ms` reaches the due moment. A refresh therefore
   never starts before its whole second. The runtime reads `now_ms` again when
   it starts the set, and it gives that moment to each data source. The
   present moment of each query therefore lies on that second or after it.
8. **A test drives both clocks.** The type `Moment` holds one moment of the
   steady clock and one moment of the wall clock. `tick_at`,
   `time_until_refresh_at`, and `new_at` take a `Moment`, and the public
   methods pass `Moment::now()`. The public interface does not change.
9. **The loop holds a frame for an answer.** A refresh starts at the whole
   second, and the answer of the data source arrives a short time later. The
   loop of the program draws no frame while an answer is near. An answer is
   near in these two conditions:
   - a refresh is due now, so the call of `tick` that follows starts it;
   - a set of queries runs, and its age is less than 100 milliseconds.

   The constant `FRAME_HOLD` holds that time, and it equals one wake. The
   functions `answer_age` and `holds_frame` in `main.rs` hold the rule. The
   loop holds no frame of a key and no frame of a new size, so each of those
   reaches the screen at once. The loop also holds no first frame.
10. **The loop wakes early for the answer.** While a set of queries is younger
    than 100 milliseconds, the loop waits for a time equal to the age of the
    set. The wait is 1 millisecond or more, and it never passes the end of the
    hold. The function `hold_wait` holds the rule. An answer that comes after
    3 milliseconds therefore reaches the screen about 4 milliseconds after the
    start of its set. A set that takes 100 milliseconds costs about 8 wakes.
11. **The example `full_embed` needs no change.** Its loop calls `tick` and
    `time_until_refresh`, so its refreshes start on the whole second with no
    change of its code. Its frame holds no text that reads a clock. Each
    refresh cost one frame before this record, and it costs one frame now.
12. **Each other rule of ADR 0114 holds.** This record replaces the rule of
    ADR 0114 for the phase of the clock, and only for an interval that is a
    whole count of seconds. The phase is the place of the due moments inside
    the interval.

## Consequences

- An idle dashboard with `refresh = "1s"` draws one frame each second, and the
  time now and the numbers change together. A data source that needs more
  than 100 milliseconds for its answer costs two frames each second: one for
  the time now, and one for the answer.
- Each program on one machine refreshes at the same moment. Two dashboards
  that read one server send their queries together. ADR 0114 named that cost.
  A dashboard that must not follow the grid can state an interval that is not
  a whole count of seconds, for example `1001ms`.
- A set of queries can start a short time before a refresh of the grid. A
  program that starts 50 milliseconds before a whole second runs its first two
  sets 50 milliseconds apart. The key `r` 50 milliseconds before a whole
  second does the same.
- A refresh starts as much as 1 millisecond after its whole second, plus the
  time that the loop needs to wake. The runtime compares whole milliseconds, so a
  wake before the whole second starts no refresh.
- For each set of queries, the loop wakes as many as 8 more times. A wake
  that draws no frame writes no byte. The processor time of the program still
  fell from 2.31 percent to 1.19 percent, because the program draws about half
  as many frames. The section "Measurements" gives the method.
- While a set of queries runs, a frame that only a clock or a snapshot
  changed can come as much as 100 milliseconds late. Before this record, the
  frame of the time now could come one wake late, which is the same time.
- A program that embeds a dashboard and draws a clock of its own draws two
  frames each second, as `thunderbox` did. Such a program can copy the three
  functions of rule 9 and rule 10.
- No screen changes, so no picture changes. Only the moments of the frames
  change. After the rebase on `main`, one new picture of the scene `app` held
  210,222 bytes in 27 frames. The picture of the repository holds 207,668
  bytes in 36 frames. The last frame of each picture before the end of the
  program shows the same screen, so the picture of the repository stays. A
  picture of fewer frames can hold more bytes, because the data of testdata
  differs in each picture.
- The scene `app` of `scripts/record-demo.py` stated that each second key came
  at the moment of a refresh. ADR 0130 gives the same reason for the pauses of
  0.5 seconds. That reason held for the old phase. It does not hold now,
  because the recorder starts at any moment of a second. The pauses stay, and
  this change corrects the comment of the scene.
- The test `an_idle_dashboard_that_refreshes_each_second_draws_about_three_frames_each_second`
  has a new name:
  `an_idle_dashboard_that_refreshes_each_second_draws_no_more_than_three_frames_each_second_and_one_more_for_a_key`.
  Its limit stays at three frames each second and a margin of two, so a slow
  machine passes it. The test also sends the key `Tab`, and it asks for the
  frame of that key within 400 milliseconds.
- The test `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame` holds rule 9. It reads the rows that each frame writes. It
  asks that 2 of about 6 frames that change the title bar also change a
  panel. It reads no time of a frame.
- The count of 12 frames and the time of 11 milliseconds of the section
  "Measurements" are measurements. No test compares against them, because a
  slow machine of a shared workflow changes them. A test with a limit of 80
  milliseconds and a test with a limit of 7 frames in 5 seconds held them
  before the rebase on `main`. The project replaced both tests, because a
  tight limit of time fails on such a machine by chance.
- The tests of ADR 0114 drive the steady clock with an interval of one second.
  The function `runtime_of_one_second` gives that clock to its runtime, so the
  numbers of those tests stay round.

## Measurements

The script starts a debug build of the program in a pseudo-terminal of 110 by
32 cells. A pseudo-terminal is a terminal that a program simulates. The script
gives the program `dashboards/variables.toml`, which reads the data source
testdata with `refresh = "1s"` and draws a title bar. It sends no key for 10
seconds, and it then sends `q`. It counts each end of a draw, as the method of
ADR 0094 does. It also records the time of the wall clock at which each frame
arrives, and the rows that each frame writes. A frame that writes row 1 changes
the title bar, and a frame that writes a row between the first and the last
changes the numbers. The project does not hold the script.

Each number is the median of three runs. The runs of the programs alternated.
Each run started only when the load average of one minute was below 8. The
load average at the start of the runs was 4.0 to 7.95 on 10 cores.

| program | frames in 10 seconds | frames that wrote a cell | time from the whole second to the frame of the time now | time from the whole second to the frame of the new numbers | processor time |
|---|---|---|---|---|---|
| before this record | 21 | 21 | 58 ms | 208, 438, and 643 ms in the three runs | 2.31 percent |
| the grid, with no hold | 22 | 22 | 16 ms | 125 ms | 2.63 percent |
| the second of the newest snapshot in the title bar | 12 | 12 | 113 ms | 113 ms | 1.38 percent |
| after this record: the grid, and the hold | 12 | 12 | 11 ms | 11 ms | 1.19 percent |

Two of the 12 frames belong to the start of the program. Each of the other 10
frames holds the new second and the new numbers. The 11 milliseconds hold the
wake, the answer of the data source, and the draw of a debug build. The time of
the numbers before this record depends on the moment at which the program
started, so each run gives another number.

The same method ran again after the rebase on `main`, with the same limit of
the load average. The table gives the three runs of each program. The load
average at the start of the runs was 4.37 to 6.95.

| program | frames in 10 seconds | time from the whole second to the frame of the new numbers | processor time |
|---|---|---|---|
| `main` at commit `0241924` | 19, 21, and 21 | 344, 427, and 607 ms | 1.64, 2.02, and 2.14 percent |
| `main` with this record | 12, 12, and 12 | 13, 14, and 11 ms | 1.76, 1.69, and 1.12 percent |

The medians are 21 frames before this record, 12 frames after it, and 13
milliseconds. They match the table above within 2 milliseconds. The first run
of `main` drew 19 frames, because that program took longer to start, and its 10
seconds held 9 whole seconds.

A second measurement used a data source that answers slowly. A script acted
as a Prometheus server. It answered the first query at once, and each later
query after 2.5 seconds. The dashboard held one chart with
`refresh = "1s"`. The run lasted 10 seconds, with the same method and the
same limit of the load average.

| program | frames in 10 seconds | frames that changed the title bar |
|---|---|---|
| before this record | 24 | 11 |
| the second of the newest snapshot in the title bar | 14 | 4 |
| after this record: the grid, and the hold | 17 | 11 |

A third measurement ran the example `full_embed` with the same method. The
example draws no title bar.

| program | frames in 10 seconds | frames that wrote a cell | time from the whole second to the frame of the new numbers |
|---|---|---|---|
| before this record | 11 | 10 | 190, 454, and 696 ms in the three runs |
| after this record | 12 | 10 | 110 ms |

Each refresh of the example costs one frame, before and after this record. The
example draws the answer one wake after the start of the refresh. Two frames of
each run belong to the start of the example. A run before this record holds 9
refreshes, because the first one comes one interval after the start. A run
after this record holds 10, one for each whole second. A frame that wrote no
cell shows an answer that changed no number on the screen.

Section 4.3 of `CLAUDE.md` asks for a check of each test. Each change of the
code below made the tests of its row fail. The command was
`cargo test --no-fail-fast -p thunderbox-dashboard -p thunderbox`, because no
other crate depends on those two. Each row names a count when more than three
tests failed. The runs had a load average of 38 to 141 on 10 cores. A test of
a pseudo-terminal can fail because of such a load. A run of the code with no
change passed every test under a load average of 115. After the rebase on
`main`, some mutations ran again on the new tests, under a load average of 7
to 15. These are the mutations of the rows that name
`the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame`, and of the
two last rows. The
test of the program passes in about 1 run of 10 under the steady clock,
because the program can start near a whole second. No test holds the rule of
the row "the loop ignores the wait of the hold". The time of 11 milliseconds is
a measurement, and a slow machine of a shared workflow changes it.

| change of the code | tests that failed |
|---|---|
| each interval takes the steady clock | 12 tests, with `a_refresh_of_a_whole_count_of_seconds_starts_at_each_whole_multiple_of_the_interval` and `a_refresh_of_one_second_starts_at_the_next_whole_second_of_the_clock_of_the_machine`. `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame` failed in 5 of 5 runs of that test alone. |
| each interval takes the wall clock | `an_interval_that_is_not_a_whole_count_of_seconds_keeps_the_steady_clock`, `an_interval_of_whole_seconds_takes_the_wall_clock_and_each_other_interval_takes_the_steady_clock` |
| the first due moment lies one interval after the start | 5 tests, with `a_late_wake_does_not_move_the_whole_second_of_the_next_refresh` and `a_new_value_of_a_variable_does_not_move_the_whole_second` |
| the next due moment is the last one plus one interval | `a_wall_clock_that_jumps_forward_starts_one_refresh_and_no_burst`, `a_wake_that_comes_some_intervals_late_starts_one_refresh_and_keeps_the_grid`, `a_wake_exactly_one_interval_late_gives_the_whole_second_after_the_wake` |
| a wall clock that moved back keeps the far due moment | `a_wall_clock_that_jumps_back_delays_the_next_refresh_by_no_more_than_one_interval`, `the_time_until_a_refresh_on_the_wall_clock_is_never_longer_than_one_interval` |
| `tick` does not keep the due moment after a jump back | `a_wall_clock_that_jumps_back_delays_the_next_refresh_by_no_more_than_one_interval` |
| a set of queries that an event starts moves the due moment of the wall clock | 6 tests, with `a_set_of_queries_that_the_interval_did_not_start_does_not_move_the_whole_second` and `a_new_value_of_a_variable_does_not_move_the_whole_second` |
| a moment on the grid gives itself as the next moment | 5 tests, with `next_on_the_grid_gives_the_first_whole_multiple_after_a_moment` |
| a refresh is due 1 millisecond after the moment of the grid | 10 tests, with `the_time_until_a_refresh_falls_to_zero_at_the_whole_second` |
| `Moment::now` gives 0 for the wall clock | `a_refresh_of_one_second_starts_at_the_next_whole_second_of_the_clock_of_the_machine` |
| the start of the runtime starts no set of queries | 73 tests, with `the_first_set_of_queries_runs_at_once_and_the_next_one_is_due_at_the_whole_second` and `an_interval_that_is_not_a_whole_count_of_seconds_keeps_the_steady_clock` |
| a refresh that is due now holds no frame | `the_screen_waits_for_the_answer_of_a_refresh_that_is_due_now`, `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame` |
| an answer that arrived after the read of the snapshot is not near | `an_answer_that_arrived_after_the_loop_read_the_snapshot_is_near` |
| `answer_age` ignores the age of the set that runs | `the_screen_waits_for_the_answer_of_the_set_of_queries_that_runs` |
| each wake of a dashboard with an interval finds an answer near | 4 tests, with `the_screen_waits_for_no_answer_while_no_set_of_queries_runs_and_none_is_due` |
| `holds_frame` never holds a frame | `the_frame_of_a_new_second_waits_for_the_answer_of_a_young_set_of_queries`, `the_frame_of_a_new_snapshot_waits_for_the_answer_of_a_young_set_of_queries`, `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame` |
| a wake with no answer near holds the frame | 22 tests, with `a_frame_does_not_wait_while_no_answer_is_near` and `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame` |
| the hold has no end | `a_frame_waits_no_longer_than_the_hold` |
| the hold lasts 5 seconds | `a_frame_waits_no_longer_than_the_hold`, `the_loop_wakes_soon_while_a_young_set_of_queries_runs` |
| the hold also holds the frame of a key | `the_frame_of_a_key_and_the_frame_of_a_new_size_do_not_wait` |
| the hold also holds the frame of a new size | `the_frame_of_a_key_and_the_frame_of_a_new_size_do_not_wait` |
| the hold also holds the first frame | `the_first_frame_does_not_wait` |
| the wait of a young set is always 1 millisecond | `the_loop_wakes_soon_while_a_young_set_of_queries_runs` |
| the wait of a young set can pass the end of the hold | `the_loop_wakes_soon_while_a_young_set_of_queries_runs`, `the_wait_of_a_hold_is_never_zero_and_never_passes_the_end_of_the_hold` |
| the wait of a young set can be zero | `the_loop_wakes_soon_while_a_young_set_of_queries_runs`, `the_wait_of_a_hold_is_never_zero_and_never_passes_the_end_of_the_hold` |
| a frame that the loop held waits for a whole wake when no young set runs | `the_loop_wakes_at_once_for_a_frame_that_it_held_when_no_young_set_runs` |
| `hold_wait` gives a wait when no frame waits and no young set runs | `the_hold_leaves_the_wait_alone_when_no_frame_waits_and_no_young_set_runs` |
| the loop never holds a frame | `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame` |
| the loop ignores the wait of the hold | No test. The section "Measurements" gives the time of this design. |
| the loop draws a frame on each wake | 27 tests, with `an_idle_dashboard_that_refreshes_each_second_draws_no_more_than_three_frames_each_second_and_one_more_for_a_key` |
| the loop does not count the events | 4 tests, with `an_idle_dashboard_that_refreshes_each_second_draws_no_more_than_three_frames_each_second_and_one_more_for_a_key` and `a_key_reaches_the_screen_at_once` |

## Designs that the project rejected

- **The grid, with no hold.** The refresh starts on the whole second, and the
  loop draws as before. The loop draws the frame of the time now at the wake
  that starts the refresh. It draws the answer one wake later. The program
  drew 22 frames in 10 seconds, as the table above shows. The two frames of
  each second lay about 110 milliseconds apart: 16 milliseconds and 125
  milliseconds after the whole second.
- **The title bar shows the second of the newest snapshot.** The time now
  takes the moment at which the newest set of queries started. The time now
  and the numbers then change in one frame, with no hold. The program drew 12
  frames in 10 seconds. Two faults follow. The frame came 113 milliseconds
  after the whole second, because the loop read the answer one wake after the
  start. The time now also stands still while a data source answers slowly.
  With the slow data source of the second measurement, the title bar changed
  in 4 frames of 10 seconds. A person reads a clock that stands still as a
  program that stopped.
- **A hold that waits one whole wake for the answer.** The loop holds the
  frame, and it then waits 100 milliseconds as before. The mutation "the loop
  ignores the wait of the hold" of the table above is this design. The
  program still drew 12 frames in 10 seconds, and each frame held the new
  second and the new numbers. Each such frame came 109, 111, and 111
  milliseconds after the whole second in three runs, in place of 11
  milliseconds. The load average was 6.15 to 6.83 at the start of the runs.
- **A due moment that the runtime computes again on each wake.** The runtime
  took the smaller of two moments: the due moment, and the first moment of the
  grid after the present moment. It did not keep the result. After a jump
  back, the first moment of the grid after the present moment always lies
  after the present moment. No refresh then started until the wall clock reached the
  old due moment. The test
  `a_wall_clock_that_jumps_back_delays_the_next_refresh_by_no_more_than_one_interval`
  failed for that design. `tick` now keeps the new due moment. The mutation
  "`tick` does not keep the due moment after a jump back" of the table above
  is this design.
- **A due moment on the steady clock, which the runtime computes from the wall
  clock after each refresh.** The project did not build this design, so no
  reader measured it. The two clocks of a machine do not run at the same rate.
  A refresh of such a design can therefore start a short time before its
  whole second on the wall clock. The time now of the title bar then still
  shows the second before. The data source also reads a present moment before
  the moment of the grid.
- **A longer hold.** A hold of more than one wake makes the frame of the time
  now later than it was before this record. The project did not measure such
  a hold.
