# ADR 0219: A logger keeps the store file of sysinfo while no dashboard runs

| field | value |
|---|---|
| Status | Accepted. [ADR 0226](0226-the-option-install-logger-gives-the-logger-to-the-service-manager.md) replaces the rule that the program installs no service. [ADR 0232](0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md) replaces the rule for the interval of the writes of the logger. [ADR 0234](0234-a-logger-holds-only-the-samples-that-no-write-saved.md) replaces the rule that the logger holds 24 hours. [ADR 0244](0244-a-time-with-no-sample-gets-a-hole.md) replaces the consequence that a sleep of the machine gives no hole. |
| Recorded | 2026-12-26 |
| Source | A request of the owner of the project, on 2026-12-26. |
| Code | `crates/thunderbox-source-sysinfo/src/logger.rs`; the function `room_of` of `crates/thunderbox-source-sysinfo/src/file.rs`; the functions `take_for_dashboard`, `take_for_logger`, and `logger_holds`, and the types `Held` and `Request` of `crates/thunderbox-source-sysinfo/src/keeper.rs`; `crates/thunderbox/src/logger.rs`; the function `parse_arguments` and the constant `HELP` of `crates/thunderbox/src/lib.rs` |
| Tests | The tests of `logger.rs` and of `logger.rs`. The tests of `crates/thunderbox-source-sysinfo/src/keeper/tests/locks.rs`. The tests of `crates/thunderbox/tests/cli.rs` after the comment "The tests of the logger". The tests `the_buffer_of_the_bytes_inside_a_gzip_stream_does_not_grow` and `the_room_of_the_buffer_follows_the_count_of_the_stream_up_to_the_limit` of `file.rs`. The file `docs/contributor/mutants/0219-logger.toml` takes each rule out of the code. `scripts/mutate.py` caught 45 of its 47 mutants, and the file states the reason for each of the other two. |
| Related | [ADR 0151](0151-the-program-restores-the-terminal-when-a-signal-stops-it.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md), [ADR 0203](0203-the-program-floc-shows-this-machine-and-thunderbox-with-no-file-shows-test-data.md), [ADR 0214](0214-a-test-fails-when-code-of-the-project-acts-on-another-process.md), [ADR 0217](0217-tests-compare-the-help-text-with-the-keys-that-the-program-reads.md), [ADR 0220](0220-the-logger-holds-a-whole-store-and-writes-a-whole-file.md) |

## Context

The data source sysinfo keeps the samples of this machine in a store, and the
store file holds that store on a disk (ADR 0185). A dashboard fills the store
only while it runs. A person who starts floc one time each day therefore sees
charts that start empty. The owner asked for a background task that logs
each series of the store file while floc does not run, on Linux and on macOS.

These facts limit the design:

- One program writes the store file at a time. The writer holds an exclusive
  lock on the file `NAME.lock` for its whole run. A second program reads no
  file and writes none (ADR 0185).
- The code of the project sends no signal, and it starts no program (ADR
  0214). A dashboard program therefore cannot tell a logger to stop by a
  signal, and the program cannot run `launchctl` or `systemctl`.
- A dashboard fills the store through its queries. The first query of a
  signal starts the collector. A query of a temperature or of a network
  interface turns those series on. A logger has no query.
- An older release of floc must not damage the data of a new one. It moves a
  store file of another version to `NAME.bad` (ADR 0185).
- The logger runs for the whole day, so its cost counts for the whole day.

## Decision

1. **The option `--log` runs a logger.** Both programs take the option,
   because they share one parser (ADR 0203). A logger draws nothing, needs
   no terminal, and starts no async runtime. The type `Logger` of the data
   source holds the store, the collector, and the thread that writes the
   file. It holds no data source and no list of the processes.
2. **The logger fills each series of the store file.** It starts the
   collector, and it turns the temperatures and the network interfaces on. It
   takes one sample each second and keeps 24 hours, which are the values of
   the built-in dashboard of floc.
3. **The first sample waits.** The collector gets a first moment that lies 200
   ms after the start. Its first read of the machine then comes 250 ms or more
   after the read of the constructor. A share of the processor across less
   than 200 ms is 0.
4. **The logger writes the store file each 5 minutes**, at its stop, and at
   the request of a dashboard program. A dashboard writes each 60 seconds.
   Each write holds the whole store.
   - The read of the store file gives its buffer the whole room first. The
     function `room_of` of `file.rs` reads the count of the bytes from the
     end of the gzip stream. A logger reads the file again after each
     dashboard, and a buffer that grows cost 73 MiB more at each read.
5. **The format of the store file does not change.** Its version stays 1.
6. **A dashboard program takes the store file from a logger.** Three lock
   files beside the store file hold the rule. Each lock is a lock of `flock`,
   which the system lets go when the process ends.

   | file | question that the lock answers | who holds it |
   |---|---|---|
   | `NAME.lock` | Which program writes the store file? | The writer, with an exclusive lock, as before. |
   | `NAME.logger` | Does the writer give the file to a dashboard program? | A logger, with an exclusive lock. It takes this lock before `NAME.lock`, and it lets this lock go after `NAME.lock`. |
   | `NAME.request` | Does a dashboard program ask for the file? | A dashboard program, with a shared lock, while it waits for `NAME.lock`. |

7. **The steps of a dashboard program.** It tries `NAME.lock`. A free lock
   needs no other file. For a taken lock, it takes the shared lock on
   `NAME.request`. It then repeats these steps each 20 ms:
   1. It reads whether a logger holds `NAME.logger`.
   2. It tries `NAME.lock`, and it keeps a lock that it takes.
   3. It stops with no file when step 1 found no logger while its request
      stands. The writer is then a dashboard program.
   4. It stops with no file after 5 seconds.
8. **The steps of a logger.** Four times each second, it reads the stop
   signals, and it tries an exclusive lock on `NAME.request`. A failure is a
   request. The logger then stops the collector, writes the file, and lets
   `NAME.lock` and then `NAME.logger` go. It drops its store, and it waits.
   While it waits, it tries the three steps of a take four times each second:
   `NAME.logger`, then the read of the request, then `NAME.lock`. A step
   that fails lets each lock go.
9. **A stop signal ends a logger with the code 0**, after a last write that
   worked. A dashboard returns 128 plus the number of the signal (ADR 0151). A
   second signal of the same kind still ends the process at once.
10. **The option `--service-file` writes the file for a service manager** to
    the standard output: a property list for launchd on macOS, and a unit
    file for systemd on Linux. The file names the program and the place of
    the store file as absolute paths. The program installs nothing and starts
    nothing. A person saves the file and runs one command of the system.
11. **The logger writes one line for each change of its state** to the
    standard error, with the date and the time of UTC.
12. **A logger that gets no new sample stops with the code 1.** The
    logger reads the moment of the newest sample four times each second.
    After 240 reads in a row with no new sample, which is 60 seconds, it
    writes the store file and returns an error. A service manager then starts
    it again. No person looks at a logger, so a collector that stopped
    would otherwise log nothing for days with no sign. The count is a
    count of reads, and not a time, so a sleep of the machine adds nothing to
    it.
13. **No logger runs until a person asks.** The default build, the package
    of Nix, and each program with no option `--log` start no logger.

### Why each rule of the locks stands

- **A free lock needs no other file.** A person with no logger gets the
  folder of ADR 0185, with no new file.
- **The logger takes `NAME.logger` first.** A second logger stops at
  that lock. It never touches `NAME.request`, so the first logger reads no
  false request.
- **The logger lets `NAME.lock` go first.** A dashboard program that finds
  `NAME.lock` taken by a logger therefore always finds `NAME.logger`
  taken too, and it waits.
- **A dashboard program reads `NAME.logger` before it tries `NAME.lock`,
  and it stops only while its request stands.** A logger takes no lock
  while a request stands. No logger can therefore take `NAME.lock` between
  the two steps. A dashboard program that could not take its request waits
  for the whole limit.
- **A lock, and not a file, is the request.** A file stays after `SIGKILL`,
  and the logger would then wait for a program that does not run.
- **A test of a lock holds the lock for a moment.** A second program that
  tries the same lock in that moment gets a wrong answer. Each wrong answer
  of these steps falls on a side that tries again 20 ms or 250 ms later.

### The values of the service files

| key | value | reason |
|---|---|---|
| launchd `RunAtLoad` | true | The logger starts at each login. |
| launchd `KeepAlive` | `SuccessfulExit` is false | launchd starts the logger again after a crash and after an exit code other than 0. A stop signal gives 0, so a person can stop it. |
| launchd `StandardErrorPath` | `~/Library/Logs/thunderbox-logger.log`, as an absolute path | launchd keeps no output of a program by itself. |
| systemd `Restart` | `on-failure` | The same rule as `KeepAlive`. |
| systemd `RestartSec` | 30 | A fault that stays, such as a folder that the logger cannot write, gives two starts each minute. |
| systemd `WantedBy` | `default.target` | The logger starts with the manager of the user. |
| the option of the store file | `--state-dir` with the folder, or `--store-file` when the person named a file | A service manager does not hold the variables of a shell. The name of the file in a folder follows the host name at each start, as it does for a dashboard. |

## Consequences

- A person turns the logger on with two commands, and off with one. The
  page `docs/user/how-to/log-this-machine-while-no-dashboard-runs.md`
  gives them.
- The start of a dashboard waits for the logger: up to 0.25 seconds, and
  the time of one write of the store file. With a full day, the first frame
  came 0.7 to 1.0 seconds later than with no logger.
- Each change between the two programs loses 0 to 2 samples. The read of the
  file adds a hole there (ADR 0185), so a chart draws a gap of 1 to 3
  seconds.
- A logger with a full day holds 206 MiB to 238 MiB of memory, and it
  writes 1.2 GiB to the disk each day. ADR 0220 holds the question of that
  cost.
- While a dashboard runs, the logger holds no store and takes no sample.
- The folder of a person who runs a logger holds two more empty files.
- An older release of floc does not ask for the file. While a logger runs,
  it finds the lock. It shows the samples of its own run, and it saves none
  of them, as ADR 0185 states for a second program. It damages nothing. With
  no logger, it reads the file of a new release, because the version is the
  same.
- A second logger of one account waits, and it holds no store. It logs
  after the first one stops.
- The logger takes no sample while the machine sleeps, and the store gets
  no hole for that time. A dashboard that runs across a sleep does the same.
- A dashboard file that states a shorter `history` writes a store file of
  that history. The logger then starts again from it.
- A program from a package of Nix has a path that changes with each release.
  The file of `--service-file` names the path of one release. The how-to page
  gives a declaration for home-manager in its place.
- The test of ADR 0217 holds the two new options in `HELP`.
- No test starts launchd or systemd. A person checked the property list with
  `plutil -lint`. Nobody ran the unit file on a Linux system.
- A later change must keep these rules:
  - The logger writes the store file before it lets `NAME.lock` go.
  - A program that writes the store file takes `NAME.lock`, also a new kind
    of program.
  - A new field of the store file needs a new version, and an older release
    then moves the file to `NAME.bad`. A logger of the new release and a
    dashboard of the old release would then each destroy the file of the
    other. Such a change must first decide that case.

## Measurements

The machine was a Mac with 10 cores, on 2026-12-26. The program was the
release build. Other work gave the machine a load average of 1 to 10. Each
logger was a child process of a script, with the store file in a temporary
folder. A probe wrote a store file of a made-up full day: 59 series of 86,380
samples each, which is 5.1 million samples.

| measurement | result |
|---|---|
| the store file of the full day | 4.3 MiB to 4.4 MiB |
| the processor time of a logger with an empty store, in 663 seconds | 1.34 seconds, which is 0.20 % of one core |
| the processor time of a logger with the full day, in 663 seconds, with two writes | 2.77 seconds, which is 0.42 % of one core |
| the processor time of one write of the full day | 0.7 seconds |
| the writes of the logger in 663 seconds | 2, at 302 seconds and at 603 seconds, of 4.3 MiB each |
| the bytes of the writes for each day, at one write each 5 minutes | 288 writes, 1.2 GiB |
| the bytes of the writes for each day, at one write each 60 seconds | 1,440 writes, 6.1 GiB |
| the memory of a logger with a store of 11 minutes | 11 MiB |
| the memory of a logger after the read of the full day | 206 MiB to 238 MiB |
| the first frame of floc with the full day and no logger, 3 runs | 0.37 to 0.40 seconds |
| the first frame of floc with the full day and a logger, 9 runs | 1.10 to 1.39 seconds |
| the first frame of floc with a store of 12 minutes and a logger, 4 runs | 0.13 to 0.18 seconds |
| the time until the logger held the file again after the stop of floc, full day, 3 runs | 0.40 to 0.65 seconds |
| the same time with a store of 12 minutes, 4 runs | 0.02 to 0.10 seconds |
| the samples of the logger in 11 minutes with no dashboard | Each second holds one sample on the grid. No sample is late. |
| the gap in the samples at one change between the two programs, 12 changes | 1.0 to 3.0 seconds, which is a loss of 0 to 2 samples |
| the stop of a logger with the full day after `SIGTERM` | 1.0 seconds, and the exit code 0 |

The memory is the physical footprint that `top` and `vmmap` report. The
store of the full day takes 78 MiB of it. The read of the file takes the rest
for a short time, and the allocator of macOS then keeps that memory for the
process. ADR 0187 measured the same cost for the start of a dashboard.
[ADR 0220](0220-the-logger-holds-a-whole-store-and-writes-a-whole-file.md)
holds the question of this cost.

**The buffer of the read.** Before the function `room_of`, the buffer of the
bytes inside the gzip stream grew by doubles to 128 MiB for 69 MiB. The
footprint of one process that read the full day six times was 238 MiB, 313
MiB, 385 MiB, 457 MiB, 529 MiB, and 601 MiB. A logger reads the file again
after each dashboard, and its footprint was 678 MiB after six dashboards.
With the room taken first, the six reads gave 235 MiB to 252 MiB, and the
logger held 206 MiB to 238 MiB after six dashboards.

**The background policy of macOS.** One more logger ran below the command
`taskpolicy -b`, which gives a process the policy of the value `Background`
of the key `ProcessType`. In the same 11 minutes, 27 of its 797 samples were
late by 1 ms to 59 ms, and none was lost. It took 1.47 seconds of processor
time, against 1.34 seconds. The first frame of floc came after 0.39 to 0.56
seconds, against 0.13 to 0.18 seconds. The logger held the file again after
0.32 to 0.44 seconds, against 0.02 to 0.10 seconds.

**The service files.** `plutil -lint` accepted two property lists that the
program wrote. One held a path with the characters `&`, `<`, and `>`, and
`plutil -p` gave that path again. Nobody ran `systemd-analyze verify`, because
the machine has no systemd. Nobody gave a file to launchd or to systemd.

**The tests.** Each new test of a process or of a clock passed 20 times in a
row with no second try.

## Designs that the project rejected

**The logger is the one writer, and a dashboard reads its file.** The
logger never lets the lock go. A dashboard reads the file with no lock, and
it writes none. The file is up to one write interval old at that read, so each
start of a dashboard shows a hole of up to 5 minutes. A request for a write
removes the hole, and that request is the lock of this record. Two programs
then take a sample each second, and each holds a whole store. A dashboard with
no logger must still write the file, so the dashboard holds both ways.

**Each program writes a file of its own, and a dashboard joins the two.** The
file of the logger is as old as in the design above. The join needs a rule
for two files that cover the same time. The disk holds two times the bytes. An
older release reads its own file alone, and it shows nothing that the logger
recorded.

**The logger adds each sample to a log beside the store file.** ADR 0220
holds this design, with its cost and its worth.

**A subcommand `floc log`.** The first plain argument of the command line
is the dashboard file (ADR 0072). The program would then read a file with the
name `log` as a command.

**The name recorder and the option `--record`.** The documents and the script
of the pictures already use the word recorder for the program that makes a
picture. One word then had two meanings.

**A third program `floc-logger`.** It links the same library, so it saves
little. The package, the flake, and each service file would hold one more
path.

**The program writes the file into the folder of the service manager, or runs
`launchctl` or `systemctl`.** The first changes what the session of a person
starts, with no step of that person at the system. The second starts a
program, which ADR 0214 forbids without a decision of the owner.

**A file, a socket, or a signal as the request.** A file stays after
`SIGKILL`. A socket is a second protocol, with its own faults. ADR 0214
forbids a signal.

**Two lock files in place of three.** With `NAME.lock` and `NAME.request`
alone, a dashboard program cannot tell a logger from a second dashboard
program. It would then wait 5 seconds for a lock that never comes, at each
start beside another dashboard.

**A low priority in the service file.** The first design gave the property
list the key `ProcessType` with the value `Background`, and the unit file the
line `Nice=10`. The section "Measurements" holds a run with the background
policy of macOS. That policy saved no processor time, because the logger
takes 0.2 % of one core. It made 27 of 797 samples late, and it added 0.3
seconds to the start of a dashboard. The logger must take its samples on the
grid (ADR 0171), and a dashboard must start as before. Nobody measured
`Nice=10` on Linux, so the unit file states no priority either.

**The exit code 143 after `SIGTERM`.** systemd reads 143 as a fault, and
launchd with `SuccessfulExit` set to false starts such a job again. A person
could then not stop the logger with the command of the service manager
alone.

**A write each 60 seconds, as a dashboard does.** The section "Measurements"
gives 6.1 GiB of writes each day for that interval, and 1.2 GiB for a write
each 5 minutes. The cost of the longer interval is the loss after a stop of
the power: 5 minutes in place of 1 minute.
