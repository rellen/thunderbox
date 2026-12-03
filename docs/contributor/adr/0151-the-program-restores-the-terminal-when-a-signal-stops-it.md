# ADR 0151: The program restores the terminal when a signal stops it

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `crates/thunderbox/src/stop.rs`, `run`, `draw_loop`, and `main` in `crates/thunderbox/src/main.rs`, `signal-hook` in `Cargo.toml` and in `crates/thunderbox/Cargo.toml` |
| Tests | `a_signal_returns_128_plus_its_number`, `no_flag_set_means_no_signal_seen`, `a_flag_set_names_its_signal`, `two_flags_set_name_the_first_signal_of_the_list`, `a_wake_with_no_key_and_no_signal_goes_on`, `a_wake_with_the_stop_key_ends_the_loop_with_code_0`, `a_wake_with_a_signal_ends_the_loop_with_the_code_of_the_signal`, and `a_signal_wins_over_the_stop_key_in_the_same_wake` in `crates/thunderbox/src/stop.rs`; `the_key_q_ends_the_output_with_the_restore_of_the_terminal`, `the_signal_term_restores_the_terminal_and_returns_143`, `the_signal_hup_restores_the_terminal_and_returns_129`, `the_signal_int_restores_the_terminal_and_returns_130`, and `the_signal_quit_restores_the_terminal_and_returns_131` in `crates/thunderbox/tests/cli.rs`; `a_second_signal_of_the_same_kind_ends_a_process_that_never_reads_its_flags` in `crates/thunderbox/tests/second_signal.rs` |
| Related | [ADR 0071](0071-the-program-draws-only-on-a-terminal.md), [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0101](0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md) |

## Context

The program puts the terminal into raw mode and into the alternate screen. Raw
mode is the mode in which the terminal passes each key to the program at once.
The alternate screen is a second screen that the program draws on. The program
restores the terminal when the draw loop ends, and it restores the terminal in
its panic path. The loop ends after the key `q`, the key `Esc`, or the key
`Ctrl+C`. Raw mode turns `Ctrl+C` into a key, so no signal comes from it.

Before this record, the program held no handler for a signal. A signal is a
message that the system sends to a process. A handler is a function that the
system calls when a signal comes. These signals stop a process:

- `SIGTERM` comes from the command `kill` and from a tool that restarts a
  program.
- `SIGHUP` comes when the terminal closes.
- `SIGINT` and `SIGQUIT` come from the command `kill -INT` and the command
  `kill -QUIT`.

Each of these ended the process at once. The terminal then stayed in raw mode
and on the alternate screen, and it showed no cursor. The owner met this fault
with a script that restarts the program each time the branch `main` moves.

## Decision

1. The program registers a handler for `SIGHUP`, `SIGINT`, `SIGQUIT`, and
   `SIGTERM` before it changes the terminal. The call is `Signals::register` in
   `crates/thunderbox/src/stop.rs`. It runs after the check that the standard
   output is a terminal, and before `ratatui::try_init`. A flag is a variable
   that holds true or false. The handler only sets the flag of its signal.
2. The draw loop reads the flags once on each wake. It wakes at least ten times
   each second ([ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md)),
   so a signal stops the loop in 100 milliseconds or less. The loop then ends as
   the key `q` ends it. The function `run` calls `ratatui::restore`, the
   terminal drops, and the program leaves through the normal path. The bytes of
   the restore are the same as the bytes after the key `q`: the sequence that
   leaves the alternate screen, and then the sequence that shows the cursor.
3. **The second signal.** Each signal has its own flag. A second signal of the
   same kind, while that flag holds true, ends the process at once with the
   exit code of the signal. A program that hangs in its exit can therefore
   still stop. The rule uses `signal_hook::flag::register_conditional_shutdown`.
   The program registers that rule before the handler that sets the flag,
   because the first signal must not trigger it. The process leaves the terminal
   as it is in that case. A signal of another kind is the first signal of its own
   kind. The loop stops for it.
4. **The exit code.** The code is 128 plus the number of the signal: 129 for
   `SIGHUP`, 130 for `SIGINT`, 131 for `SIGQUIT`, and 143 for `SIGTERM`. A
   script can then tell a signal from the key `q`, which returns 0. The loop
   returns the code, and `main` calls `std::process::exit` with it after the
   async runtime drops. A wake in which a signal and the key `q` both come
   returns the code of the signal. The script that sent the signal must read
   that code.
5. **A system that is not Unix.** Unix is the family of systems that includes
   Linux and macOS. The crate `signal-hook` is a dependency of Unix only. On
   another system, `Signals::register` registers nothing, and the program
   behaves as it did before this record. The program on such a system stops
   with the key `q`, the key `Esc`, or the key `Ctrl+C`.
6. **The example `full_embed`.** The example holds a loop of the same shape, and
   it keeps the rule that it held before. The example teaches how a program
   uses the crate `thunderbox-dashboard`. A stop signal belongs to the process,
   and a program that embeds the crate decides what it does with a signal. A
   handler in the example would also add a dependency to the crate
   `thunderbox-dashboard`. The comment at the head of the example now says so.
7. Nothing on the screen changes. The record needs no new picture.

## Consequences

- The crate `thunderbox` takes a direct dependency on `signal-hook` 0.3, with no
  default feature. `Cargo.lock` already held that package through `crossterm`,
  so the lock file gains one line in the list of dependencies of `thunderbox`
  and no new package.
- The program holds no `unsafe` code for this decision. The crate `signal-hook`
  holds the `unsafe` code that a handler needs, and the flag module is safe to
  call.
- A handler sets a flag and does nothing else, because a handler can call only a
  few functions safely.
- The program ends in 100 milliseconds or less after a first signal when the
  loop runs. A loop that waits inside a write to the terminal reads no flag,
  and the second signal then ends the process.
- A later change that adds a way out of the loop must keep the call of
  `stop::end_of_wake` on each wake.
- The test `a_second_signal_of_the_same_kind_ends_a_process_that_never_reads_its_flags`
  includes `stop.rs` with the attribute `#[path]`, because the program is a
  binary and a test cannot import from it. The unit tests of `stop.rs` run
  again in that test binary. This costs eight repeated tests, and it is
  harmless.
- No test moves the registration to a place after `ratatui::try_init`. The
  window between the two calls is a few microseconds, and a pseudo-terminal
  test cannot hit it reliably. A reviewer must keep the order.

## Designs that the project rejected

- **A thread that waits for the signals and restores the terminal itself.** The
  signal thread and the draw loop would both write to the terminal, and the
  restore would race with a frame. The flag lets one thread own the terminal.
- **A guard that restores the terminal in a `Drop` implementation.** A signal
  ends the process with no drop, so the guard runs only for a panic or a
  normal end. Those paths already restore the terminal.
- **One shared flag for all four signals.** The exit code needs the number of
  the first signal. A shared flag would need a second variable for the number.
  One flag for each signal keeps the code short and makes the rule of the
  second signal clear.
