# ADR 0196: The loop reads the size of the terminal one time and takes each later size from a resize event

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18. The profile of ADR 0193 found the cost. |
| Code | `first_size`, `size_after`, and `draw_loop` in `crates/thunderbox/src/main.rs`, and `Screen::launch` in `crates/thunderbox/tests/cli.rs` |
| Tests | `a_resize_event_gives_a_new_frame_with_the_new_size`, `the_last_resize_event_of_a_burst_gives_the_size`, `a_wake_with_no_resize_event_keeps_the_size_and_draws_no_frame`, `the_loop_starts_the_reader_of_the_events_before_it_reads_the_size`, `a_new_size_of_the_terminal_reaches_the_screen_at_once`, `a_new_size_with_no_signal_reaches_the_screen_with_the_frame_of_the_next_second`, and the mutants of `docs/contributor/mutants/0196-the-size-of-the-terminal.toml` |
| Related | [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0136](0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md), [ADR 0183](0183-one-script-of-the-project-measures-the-frames-and-the-processor-time-of-the-program.md), [ADR 0193](0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md) |

## Context

ADR 0094 made the size of the terminal a fact of each frame. The loop read
the size at the start of each wake, and the loop wakes at least ten times each
second. Section 5.1 of `docs/contributor/architecture.md` gave the reason. A
resize event alone was not enough, because a terminal can change its size
between the start of the program and its first read.

The profile of ADR 0193 showed the cost. The stacks under
`crossterm::terminal::size` held 42 percent of the processor time of the
program with `dashboards/variables.toml`, and 9 percent with the built-in
dashboard. That profile used the template Time Profiler of xctrace on macOS.
The function `__open` alone held 36 percent and 8 percent. samply on Linux
gave 21 percent with `dashboards/variables.toml`. The program uses little of
the processor on that dashboard, so the gain of processor time is small.

These facts of crossterm 0.29.0 and ratatui 0.30.2 shape the decision. A
reader can find each one in the source of the crate:

1. On Unix, `crossterm::terminal::size` opens the file `/dev/tty`, reads the
   size with the request `TIOCGWINSZ`, and closes the file. It holds no copy
   of the size. The open is the system call that costs the most.
2. The reader of the events of crossterm starts at the first call to
   `event::poll` or `event::read`. It then takes the signal `SIGWINCH` through
   the crate `signal-hook`. The program does not turn on the feature
   `use-dev-tty`, so macOS and Linux use the same reader, which waits with the
   crate `mio`.
3. When the signal arrives, the reader reads the size with
   `crossterm::terminal::size`, and it gives an `Event::Resize` with the
   columns and the rows. Raw mode does not stop the signal. Raw mode turns off
   the signals that a key sends, such as `SIGINT` for the key `Ctrl+C`. The
   kernel sends `SIGWINCH` for a new size in each mode.
4. `signal-hook` joins the signals that arrive before the reader reads them.
   Several resizes then give one event, with the size at the moment of the
   read. That size is the newest size. Several resizes across a read give
   several events, and the last one holds the newest size.
5. The kernel ties each session of processes to at most one terminal, the
   terminal of the session. It sends `SIGWINCH` only to the programs of the
   session whose terminal changed its size. A program that draws on another
   terminal gets no signal and no event.
6. `ratatui::Terminal::draw` calls `autoresize` on a terminal of the whole
   screen. That function reads the size with the backend, so each frame that
   the loop draws reads the size one time.

## Decision

The loop reads the size of the terminal one time, before its first wake, and
it takes each later size from a resize event:

1. `first_size` calls `event::poll` with a wait of zero, and then it reads the
   size one time. The poll starts the reader of crossterm, so a resize after
   the poll gives an event, also a resize before the read. The poll leaves each
   event in the queue.
2. `size_after` takes the size of the last `Event::Resize` of the events of a
   wake. A wake with no such event keeps the size that the loop knows. A wake
   reads no size from the terminal.
3. The size stays a fact of `Facts`, and a new size draws a frame at once. An
   `Event::Resize` also counts as an applied event, as before. `holds_frame`
   holds no frame of a new size, as ADR 0136 states.
4. The draw of ratatui keeps its own read of the size for each frame. The
   terminal keeps the viewport of the whole screen. Each frame therefore takes
   the true size, also when no event arrived.
5. The program adds no read at an interval. The title bar shows the time now,
   so the loop draws a frame each second, and the read of rule 4 comes with
   that frame. A terminal that sends no signal therefore shows a new size with
   the frame of the next second.

The tests of `crates/thunderbox/tests/cli.rs` start the program in a
pseudo-terminal. `Screen::launch` now makes that pseudo-terminal the
terminal of the session of the program, with the request `TIOCSCTTY`. The
kernel then sends `SIGWINCH` for a new size, as the terminal of a shell does.
`Screen::start_with_no_signal` keeps the old form, which sends no signal, for
the test of rule 5.

## Consequences

- The program reads the size one time for each frame, one time for each
  resize, and one time at the start. It read the size one time for each wake
  and one time for each frame before. A dashboard that refreshes each second
  draws about one frame each second, and the loop wakes at least ten times
  each second.
- A terminal that sends no signal shows a new size up to one second late. The
  frame of the next second then draws the whole screen at the new size.
- The fact `size` of `Facts` holds the size that the loop knows. It can differ
  from the size of the terminal until the next resize event. Rule 4 gives each
  frame the true size, so the screen does not show that difference.
- A later change can stop the count of a resize event as an applied event. The
  fact `size` then still draws the frame of a new size at once.
- A later change that sets a fixed viewport removes the read of rule 4. It
  then needs a read at an interval, or a terminal with no signal keeps the old
  size. The section below records that design.
- The example `crates/thunderbox-dashboard/examples/full_embed.rs` still reads
  the size on each wake. This record does not change the example.

## Measurements

The method: `python3 scripts/profile.py --backend xctrace --seconds 60` on
macOS, with a release build that holds the tables of the source lines. The
input is the input of ADR 0193: `dashboards/variables.toml`, and the built-in
dashboard with `--no-store`, in a pseudo-terminal of 110 by 32 cells. Each
build ran two times on each dashboard. The share of the size is the part of
the processor time in the samples that falls in a stack under
`crossterm::terminal::sys::unix::size`.

The builds are the commit before this change and the commit of this change.
The two builds ran in turns. Other programs loaded the machine heavily during
each run, so the share of the processor of a run changes from one run to the
next. Each line of the table gives the two runs:

| dashboard | share of the size, before | share of the size, after | share of `__open`, before | share of `__open`, after |
|---|---|---|---|---|
| `dashboards/variables.toml` | 28 and 36 percent | 5 and 1 percent | 21 and 29 percent | 4 and 1 percent |
| the built-in dashboard | 5.0 and 4.5 percent | 1.2 and 0.9 percent | 4.1 and 4.2 percent | 1.1 and 0.8 percent |

The processor share of the program fell by 27 percent with
`dashboards/variables.toml`, and by 7 to 14 percent with the built-in
dashboard. The share after the change stays in the stacks of `autoresize`,
which is the read of rule 4 of the decision.

The template System Trace of xctrace records each system call of the program.
A copy of the runner of `scripts/measure.py` started each build, and xctrace
recorded it for 10 seconds with `--attach`. The calls `open`, `ioctl`, and
`close` came in groups of three, one group for each read of the size:

| dashboard | reads of the size each second, before | reads of the size each second, after | wakes each second |
|---|---|---|---|
| `dashboards/variables.toml` | 12.1 | 1.1 | 11 |
| the built-in dashboard | 12.6 | 1.9 | 11 |

Before the change, each read came from `draw_loop` and from `autoresize`. After
the change, each read came from `autoresize` alone. The count of the reads
fell by 91 percent and by 85 percent. A fixed viewport would remove the reads
that remain, which are the share of the size in the column "after" above.

`python3 scripts/measure.py --runs 3 --seconds 15 --actions 5` compared the two
builds with `dashboards/variables.toml`. Each build drew the same count of
frames. The median delay from a new size to the next frame was about 1
millisecond for each build. The resize event draws that frame at once.

## Designs that the project rejected

- **A read of the size on each wake.** ADR 0094 took this design. It is
  correct, and it costs one open of `/dev/tty` on each wake. Rule 1 of the
  decision answers its reason, the resize before the first read.
- **A read at a fixed interval, for example each 2 seconds.** The read of
  each frame already gives that safety, and the clock draws a frame each
  second. A read at an interval adds reads and no new safety.
- **A fixed viewport, with `Terminal::resize` at each resize event.** A fixed
  viewport removes the read of each frame. A terminal with no signal then
  keeps the old size until the next event, so the design needs a read at an
  interval in addition. `ratatui::try_init_with_options` also does not start
  the alternate screen, so the program must start it and end it itself. The
  clear of a fixed viewport reads the size at each resize as well. The gain is
  the share of the size after this change, which the table above gives.
- **A backend that keeps a copy of the size.** A type that wraps the backend
  of crossterm and answers `size` from a copy also removes the read of each
  frame. The trait `Backend` holds many methods, and the type must call the
  backend of crossterm for each of them. It also needs the safety of a read
  at an interval.
