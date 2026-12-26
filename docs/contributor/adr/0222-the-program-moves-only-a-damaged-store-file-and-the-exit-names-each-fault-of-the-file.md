# ADR 0222: The program moves only a damaged store file, and the exit names each fault of the file

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-26 |
| Source | A request of the owner of the project, on 2026-12-26. |
| Code | `starts_as_store` in `crates/thunderbox-source-sysinfo/src/file.rs`; `StoreFileState`, `open`, `read`, `move_aside`, `run`, and `BAD` in `crates/thunderbox-source-sysinfo/src/keeper.rs`; `Note`, `note_of`, `line_of`, and `Files` in `crates/thunderbox/src/store_file.rs`; `run` and `status_text_of` in `crates/thunderbox/src/lib.rs` |
| Tests | The tests of the modules `keeper` and `store_file`; `the_status_row_writes_the_short_form_of_the_store_file_beside_another_sentence` in `crates/thunderbox/src/lib.rs`; `a_file_that_is_no_store_file_stays_and_the_exit_names_its_path`, `a_last_write_that_fails_writes_its_path_and_its_reason_at_the_exit`, and `a_second_program_on_one_store_file_says_so_in_the_status_row` in `crates/thunderbox/tests/cli.rs`. The file `docs/contributor/mutants/0222-store-faults.toml` takes each rule out of the code. |
| Related | [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md), [ADR 0151](0151-the-program-restores-the-terminal-when-a-signal-stops-it.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md) |

This record replaces two rules of
[ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md):
the rule for a file that the program cannot read, and the rule that the status
row alone reports a fault. Each other rule of ADR 0185 holds.

## Context

ADR 0185 moved each file that the program could not read to `NAME.bad`, over an
older `.bad` file. The program then wrote a new store file at the path. The
reason was the damaged store file: its bytes must stay, and a later run must
save samples again. The rule also met three other cases:

- A person can name a wrong path. The command `floc --store-file board.toml`
  moved the file `board.toml` of the person, and it wrote a store in its place.
- The system can return an error for one read of a good store file, for example
  on a network disk. The program moved the good file away.
- A second fault replaced the `.bad` file of the first fault. The older bytes
  were lost. A move that failed left the file in its place, and the next write
  replaced it.

The status row was the only report. It named no path and no reason. A terminal
of 80 columns drew no sentence about the store file beside another sentence. The
exit wrote nothing, also when the last write returned an error. A panic ended
the thread that writes the file, and nothing reported it.

## Decision

### The file at the path

The program decides by the content of the path. The place of the path, such as
an option or the default folder, changes nothing.

| what the path names | what the program does |
|---|---|
| nothing | It starts with no saved samples, and it writes the file. |
| an empty file | The same. The file holds no byte that a write could destroy. |
| a store file that the program can use | It reads the samples. |
| a store file with a cut stream or a wrong field, of another version, or with the key of another machine | It moves the file to a free `.bad` name, and it writes a new file. |
| another file, a folder, a pipe, or a device | It changes nothing at the path, and it saves no samples in this run. |
| a path whose read gives an error of the system | The same. The file can be a good store file. |

A store file is a gzip stream whose content starts with the magic number
`TBXSTORE`. The function `starts_as_store` reads the start of the file alone. A
damaged stream can end before the eighth byte of its content. It counts as a
store file when the bytes before that point agree with the magic number.

The free names are `NAME.bad`, `NAME.bad.2`, `NAME.bad.3`, `NAME.bad.4`, and
`NAME.bad.5`, in this order. The program never writes over one of them. When
each name holds a file, or when the move returns an error, the store file stays
in its place. The program then saves no samples in this run.

### The report

The status row keeps its complete sentences. Each sentence takes a short form,
which the row draws only when the sentence does not fit. This is the rule of the
section `The rule for a short label inside a panel` of `CLAUDE.md`.

After the restore of the terminal and the last write, the program writes one
line to the standard error for each of these facts:

- The run saved no samples because of a fault.
- The program moved the old store file. The line names both paths.
- The last write returned an error.

Each line names the reason. It also names the path, when the run has one. The
exit code stays the same. An error of the terminal that stops the program before
the draw loop writes no such line.

The program writes no line for a run that turns the file off. It writes no line
when another program holds the lock either. That program saves the samples of
the same machine, so no sample is lost. The status row still states the lock.

### A panic of the thread

A panic of a write counts as a write that returned an error. The thread lives
on, and the next write tries again.

## Consequences

- No wrong path changes a file of a person. The program still makes the empty
  file `NAME.lock` beside the path, because it takes the lock before it reads.
- A file that is no store file stops the save in each run. A person must move
  that file or name another path.
- Five `.bad` files of a full day take about 30 MiB. A person deletes them.
- Two machines that share one path move the file of each other at each start,
  and after five moves neither saves samples. Each machine needs its own path.
- A damaged gzip file of another program can count as a store file, when its
  stream ends before the eighth byte of its content. The program then moves the
  file, and the exit names the new path.
- A script that reads the standard error can meet a new line. The exit code does
  not change.

## Designs that the project rejected

- **A move of each file that starts with the two bytes of gzip.** Many archives
  start with these bytes, such as `backup.tar.gz`. The program would move them.
- **A file of another version or of another machine that stays in its place.**
  The program would then save nothing after a change of the host name until a
  person acts. The move keeps each byte, and the exit names the new path.
- **A `.bad` name with no limit.** A path that gives a damaged file at each start
  would fill the disk.
- **The path in the status row.** A usual path is longer than the room that the
  sentence leaves on 80 columns. The line of the exit has no such limit.
- **An error before the first frame.** ADR 0185 states that a fault of the store
  file never stops the program. That rule holds.
