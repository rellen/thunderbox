# ADR 0101: The program shows each frame at once with a synchronized update

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-30 |
| Source | new |
| Code | `crates/thunderbox/src/main.rs`, the type `SynchronizedUpdate` and the function `draw_frame`, and `crates/thunderbox-dashboard/examples/full_embed.rs`, the copy of that type and the function `draw_wake` |
| Tests | `the_guard_writes_the_start_before_the_draw_and_the_end_after_it`, `the_guard_flushes_the_writer_when_the_draw_returns`, `the_guard_writes_the_end_when_the_draw_returns_an_error`, and `the_guard_writes_the_end_when_the_draw_panics` (in `main.rs` and in `full_embed`), `each_frame_of_an_idle_dashboard_lies_inside_a_synchronized_update`, `the_frame_of_a_burst_of_three_keys_lies_inside_a_synchronized_update`, `a_dashboard_that_never_refreshes_writes_no_start_of_an_update_while_nobody_acts`, `a_wake_that_draws_writes_the_frame_between_the_start_and_the_end`, `a_wake_with_no_change_writes_no_byte`, `a_wake_whose_draw_returns_an_error_writes_the_end`, and `a_wake_whose_draw_panics_writes_the_end` (in `full_embed`) |
| Related | [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0071](0071-the-program-draws-only-on-a-terminal.md) |

## Context

A frame is one complete draw of the cells of the screen. A wake is one pass of
the loop of the program. ADR 0094 states both terms.

Before this decision, `draw_frame` called `terminal.draw` and nothing else. The
loop of `full_embed` did the same. The standard output of Rust holds a buffer
of 1024 bytes, so a frame of 9,081 bytes reaches the terminal in nine writes or
more. A terminal can draw the bytes of each write as they arrive. It can then
show the top of the new frame over the lower part of the old one.

Nobody measured such a screen, and nobody reported one. The fault is inferred.
These facts are measured:

- The program wrote no start and no end of a synchronized update.
- A read of the output never held more than 1024 bytes.
- ratatui 0.30.2 writes no sequence of that mode.

A synchronized update is a mode of a terminal. The sequence `ESC [?2026h`
starts the mode, and `ESC [?2026l` ends it. A terminal that knows the mode
keeps the last complete screen while the mode is on. It shows the new screen
when the mode ends. A terminal that does not know the mode ignores both
sequences. That last fact is inferred.

## Decision

1. Each frame that the program draws starts a synchronized update before the
   draw, and it ends the update after the draw.
2. A guard type holds the rule. `SynchronizedUpdate::begin(writer)` queues the
   start. `Drop` writes the end and flushes the writer. It ignores an error of
   that write. The type is generic over `std::io::Write`, so a unit test gives
   it a writer of the test.
3. `draw_frame` makes the guard with `io::stdout()`. That handle shares one
   buffer with the backend of ratatui, so the bytes keep their order. The guard
   exists only on the path that draws a frame. A wake that draws no frame writes
   no byte, as ADR 0094 requires.
4. The end reaches the writer on each way out of a frame: a draw that returns,
   a draw that returns an error, and a panic inside the draw. `Drop` runs in
   the unwind, and no `Cargo.toml` sets `panic = "abort"`.
5. The panic hook that ratatui installs runs before the unwind drops the guard.
   The hook restores the terminal and writes the message while the mode is
   still on. The end follows in the unwind. The program installs no second
   hook.
6. `crates/thunderbox-widgets/examples/panel_embed.rs` stays as it is. It is
   the smallest example, and it draws one panel. It does not use the mode.
7. The program always writes the two sequences. It has no option, no
   environment variable, and no query to the terminal.
8. The end comes before `ratatui::restore` on a return and on an error,
   because the guard ends inside `draw_frame`. On a panic the order is the
   restore of the hook, and then the end.
9. `full_embed.rs` follows the same rule with a copy of the guard. The
   libraries hold no code that controls a terminal, so no library crate
   exports the guard.

Three traps shaped the code:

- The function `sync_update` of crossterm takes a closure, and it skips the end
  when the closure panics. The answer: the guard uses no closure.
- The hook of a panic runs before the guard drops. The answer: the project
  accepts that order, as item 5 states.
- The end and `ratatui::restore` can come in two orders. The answer: the guard
  lives inside `draw_frame`, as item 8 states.

## Consequences

- Each frame holds 16 more bytes, because each of the two sequences holds 8
  bytes.
- A terminal that does not know the mode draws as before. This is inferred.
- The tests prove the bytes. They cannot prove what a terminal shows. They
  cannot prove the panic path of the real program either, because no input
  makes the program panic inside a draw.
- No test reaches the error path of `draw_frame` itself. The tests of the
  guard cover the return, the error, and the panic of a draw that a test
  supplies. A change that moves the guard of `draw_frame` after its first `?`
  therefore passes every test.
- A program that embeds the dashboard copies the guard of `full_embed`, and
  the function `draw_wake` that makes it. A change to one copy of the guard
  must reach the other copy.
- No picture changes. agg 1.9.0 wrote GIF files with the same bytes from two
  casts, one with the two sequences around each frame and one without them.
  agg ignores the mode, so every scene draws the same screen.

## Measurements

All measurements ran on macOS arm64, with the `dev` profile and release
1.100.0, in a pseudo-terminal of 110 by 32 cells. The program read
`dashboards/variables.toml` and received no key for 10 seconds. `full_embed`
ran for 5 seconds. Each pair ran one after the other, with a binary built from
`main` at `009b840` and a binary of this change.

| program | bytes | frames | starts | ends | largest frame |
|---|---|---|---|---|---|
| `thunderbox` before | 37,957 | 10 | 0 | 0 | 9,081 |
| `thunderbox` after | 36,228 | 10 | 10 | 10 | 9,086 |
| `full_embed` before | 28,379 | 6 | 0 | 0 | 10,820 |
| `full_embed` after | 28,141 | 6 | 6 | 6 | 11,123 |

The bytes of a run differ from run to run, because the data of the dashboard
differs. That difference is larger than the 16 bytes of each frame. The counts
of starts and ends equal the count of frames in every run.

The test of the rules of section 4.3 of `CLAUDE.md` gave these results:

| change | tests that failed |
|---|---|
| delete the start | the guard test of the order, and the three tests of `tests/cli.rs` |
| delete the end | the guard tests of the order, of the error, and of the panic, and two tests of `tests/cli.rs` |
| delete the flush | the guard tests of the flush, of the error, and of the panic |
| write the start on a wake that draws no frame | the three tests of `tests/cli.rs` |
| skip the end while the thread panics | the guard test of the panic |

The same changes to the copy in `full_embed` failed the same guard tests.

## Correction of 2026-12-16

The first form of this record held two faults:

- The context named a frame of 8,311 bytes. No measurement of this record
  holds that number. The largest frame of the table above holds 9,081 bytes,
  so the context now names that frame.
- No test reached the line of the loop of `full_embed` that made the guard. A
  change that deleted that line passed every test. The loop now calls the
  function `draw_wake`, which compares the facts and makes the guard. Four
  tests of the example call that function with a writer of the test and a
  terminal with a fixed area.

The test of the rules of section 4.3 of `CLAUDE.md` gave these results for
`draw_wake`:

| change | tests that failed |
|---|---|
| delete the start | `a_wake_that_draws_writes_the_frame_between_the_start_and_the_end`, `a_wake_whose_draw_returns_an_error_writes_the_end`, and `a_wake_whose_draw_panics_writes_the_end` |
| write the start before the comparison of the facts | `a_wake_with_no_change_writes_no_byte` |
| forget the guard when the draw returns an error | `a_wake_whose_draw_returns_an_error_writes_the_end` |
| end the update only after the draw returns | `a_wake_whose_draw_panics_writes_the_end` |

The line of the loop that calls `draw_wake` with `io::stdout()` is still a
line that no test reaches.

A probe in release 1.100.0 showed the order of a panic. The hook ran first. The
panic message followed. The guard dropped after that, and `catch_unwind`
returned last.

tmux 3.8 answered the question `ESC [?2026$p` with `ESC [?2026;2$y`. The
answer means that tmux knows the mode, and that the mode is off.

## Designs that the project rejected

- `SynchronizedUpdate::sync_update` of crossterm with a closure. A panic inside
  the closure skips the end.
- A second panic hook that ends the update before the hook of ratatui runs. The
  hook needs more code, and it gains a message that shows a moment later. It
  helps only when no unwind follows, and the workspace never aborts.
- An option that turns the mode off, and a query to the terminal. No terminal
  showed a fault, so those options solve no known problem.
- The mode in `panel_embed`. The smallest example stays small. A program that
  embeds the whole dashboard copies `full_embed`.
- A guard in a library crate. The libraries hold no code that controls a
  terminal.
