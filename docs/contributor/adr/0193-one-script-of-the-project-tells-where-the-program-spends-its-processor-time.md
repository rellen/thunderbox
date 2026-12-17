# ADR 0193: One script of the project tells where the program spends its processor time

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18. The owner asked for a tool in the repository with a record of its own, for the back-end perf in a Linux virtual machine, and for the back-end xctrace on macOS. |
| Code | `scripts/profile.py`, the step `Confirm that each check of the profile tool works` of `.github/workflows/checks.yml` |
| Tests | `python3 scripts/profile.py --selftest`, and the 45 mutants of `docs/contributor/mutants/0193-the-script.toml` |
| Related | [ADR 0183](0183-one-script-of-the-project-measures-the-frames-and-the-processor-time-of-the-program.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md), [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md) |

## Context

The processor time of a program is the sum of its user time and its system
time. `scripts/measure.py` of ADR 0183 measures the processor time of a whole
run. It does not tell which function of the program uses that time. A person
who wants to make the program cheaper needs that answer first.

A profiler is a program that stops another program many times each second and
records the stack of each thread. One such record is a sample. A stack is the
list of the functions that run at that moment. It starts with the first
function of the thread and ends with the function at the top. The self time of a function is the time of
the samples with that function at the top. The total time also holds the time
of each function that it calls.

These facts shape the design:

- thunderbox draws only on a terminal. A profiler that starts the program must
  give it a terminal, or the program stops with an error.
- The main loop of the program wakes at least 10 times each second, and it
  waits for most of each second. Section 5.1 of
  `docs/contributor/architecture.md` states the loop. A profiler can count the
  samples of each thread and ignore the processor time. It then finds a wait
  call at the top of nearly each sample. `kevent` on macOS and
  `epoll_wait` on Linux are such wait calls.
- macOS and Linux hold different profilers. The program runs on both, and the
  crate `sysinfo` holds a separate implementation for each system.
- `dtrace` on macOS needs the user root, and the protection of the system of
  macOS limits it further.
- An agent reads text. A table in Markdown is easy to read, to compare, and to
  paste into a pull request.

## Decision

The script `scripts/profile.py` records the program with a stated back-end, and
it writes Markdown tables to the standard output. A back-end is the profiler
that the script runs. The script is Python with the standard library alone, as
`scripts/measure.py` and `scripts/mutate.py` are.

### The run

1. The script imports the runner of `scripts/measure.py`. The runner starts a
   program in a pseudo-terminal of a stated size, reads its output, and reads
   its exit code. One runner for both scripts keeps one place for each fix.
2. The script sends no key for a stated time. The default is 60 seconds.
3. The script reads the processor time and the count of context switches of
   the program at the end of the stated time. A context switch is one stop of
   a thread. On macOS the script calls `proc_pidinfo` with `PROC_PIDTASKINFO`.
   On Linux it reads `/proc/PID/stat` and the file `status` of each thread.
4. The script sends the keys that stop the program. The default is `q` and
   then `y`, as ADR 0183 states.
5. A program that stops before the end of the stated time, or that returns an
   exit code that is not 0, gives an error. The error holds the last lines of
   the terminal.

Each argument after `--` goes to the program.

### The three back-ends

| back-end | systems | who starts the program | the file that the script reads | how the script drops the samples of a thread that waits |
|---|---|---|---|---|
| samply | macOS and Linux | samply, in the pseudo-terminal | the JSON of the Firefox Profiler, and the file of the names that `--unstable-presymbolicate` writes | The weight of each sample is its field `threadCPUDelta`, which is the processor time of the thread since the sample before. A sample with no processor time gets no weight. |
| xctrace | macOS | the script | the table `time-profile` that `xctrace export` writes as XML | The template Time Profiler records a thread that runs alone, because its option `recordWaitingThreads` is off. The script also drops each row whose state is not `Running`. The weight of each row is 1 millisecond. |
| perf | Linux | the script | the text of `perf script` | The event `cpu-clock` counts only a thread that runs. The weight of each sample is its period. |

The script runs samply with
`samply record --save-only --unstable-presymbolicate -r RATE -o FILE -- PROGRAM`.
samply starts the program as its child, and the program inherits the terminal.
samply returns the exit code of the program.

The script starts the program itself for xctrace and for perf. It then runs
`xctrace record --template "Time Profiler" --attach PID` or
`perf record -e cpu-clock -F RATE --call-graph dwarf -p PID`. The back-end
records for the stated time, and it then stops by itself. The script never
attaches a back-end to a process that it did not start.

The script finds each back-end in the folders of `PATH`. It runs xctrace
through `xcrun`, so the variable `DEVELOPER_DIR` selects the Xcode of xctrace.
A back-end that the script does not find returns the code 3. A back-end on a
system that does not have it also returns the code 3.

### The output

The script writes these Markdown sections:

1. The platform. This section names the operating system and the count of
   processors. It gives the load average at the start and at the end, and the
   program and its arguments. It names the back-end and its release, the rate
   of the samples, and the stated time.
2. The processor time: the processor share of the program, which is its
   processor time over the time of the wall clock, and the count of the
   context switches. The section also gives the processor time in the
   samples, and the share of that time with a wait call at the top.
3. The threads, with the processor time of each name.
4. The top functions of the whole program by self time and by total time.
5. The same two tables for each name of a thread.

Each share is a share of the processor time in the samples of the program. A
note follows the second section when more than 10 percent of that time has a
wait call at the top of the stack. The note names the back-ends that sample
only a thread that runs.

The script writes a short name of each function. It removes each list of
generic arguments, such as `<T>`, and the hash of each crate. The option
`--full-names` keeps the lists. The script turns a mangled name of Rust into a
readable name with `c++filt` when the system holds that program.

The option `--folded FILE` writes the folded stacks. A folded stack is one line
that holds the name of the thread, the names of a stack, and its processor time
in microseconds. `inferno-flamegraph` turns such a file into a picture for a
person. The option `--keep DIR` keeps the files of the back-end. With no
`--keep`, the script removes each file that it made.

### The checks

`python3 scripts/profile.py --selftest` needs no build and no profiler. It
holds a small profile of each back-end, in the form that each back-end writes.
It runs two small scripts of the shell `/bin/sh` in place of samply and perf.
It checks each reader, the weight by processor time, the tables, the folded
stacks, the files that the script removes, and each exit code. Its output
takes the form of libtest, so `scripts/mutate.py` reads it.

The self test is the fifth command of section 4 of `CLAUDE.md`, so the checks
are twelve. The workflow runs it before it compiles anything.

### The shell of the flake

The shell of `flake.nix` holds no samply and no inferno. A person who wants
them runs `nix shell --inputs-from . nixpkgs#samply nixpkgs#inferno`. That
command takes each tool from the nixpkgs that `flake.lock` pins, so the release
stays the same for each person. No check of section 4 needs either tool, and
each `nix develop` of each contributor would otherwise download them.

## Consequences

- A profile now takes one command, and its result is a table that a person
  pastes into a pull request.
- The script reads three formats that other projects own. A new release of
  samply, of Xcode, or of perf can change a format. The script then returns an
  error or gives a wrong table. The self test holds the form of
  each format on 2026-12-18. Update both together.
- The script imports `scripts/measure.py`. A change to the runner there changes
  both scripts. Run both self tests after such a change.
- samply on macOS samples a thread that sleeps too. It can give the processor
  time of a short wake to the next sample, which waits again. The tables of
  samply on macOS can therefore put a large share on a wait call. The note of
  the report states it. Use xctrace on macOS for a program that wakes often
  for a short time.
- xctrace and perf attach after the start of the program. Their tables do not
  hold the start of the program, and the program runs a few seconds longer
  than the stated time.
- samply on Linux needs the value 1 or lower in the file
  `/proc/sys/kernel/perf_event_paranoid`. perf in a container needs the option
  `--privileged` of docker. `docs/contributor/processor-time.md` gives the
  commands.
- The tables are as good as the names in the build. Profile a release build
  with the tables of the source lines. A build with no such tables names no
  inlined function.
- The script reads the processor time of a process in a different way on
  macOS and on Linux. The self test reads it on the system that runs the
  test, so one run checks one of the two ways.

## Measurements

The measurements of 2026-12-18 used two platforms:

| platform | operating system | processors | back-ends |
|---|---|---|---|
| macOS | macOS 26, Darwin 25.6.0, arm64 | 10 | samply 0.13.1, xctrace 27.3 |
| Linux | Linux 6.8.0, aarch64, Debian 13 in a container of the image `rust:1.100.1` | 6 | perf 6.12, samply 0.13.1 |

The Linux machine is a virtual machine of Colima on the same Mac. Other builds
loaded the Mac during the runs.

**The terminal of xctrace.** `xctrace record --launch -- PROGRAM` gave the
program no terminal on its standard output. thunderbox stopped with the error
"The program draws a dashboard only on a terminal". The options
`--target-stdin` and `--target-stdout` with `-`, with `/dev/tty`, and with the
name of the pseudo-terminal gave the same error. The option `--attach` on a
program that the script started in a pseudo-terminal worked.

**The wait calls.** Each back-end recorded a release build with the tables of
the source lines for 60 seconds. Each run used the file
`dashboards/variables.toml`, and then the built-in dashboard with
`--no-store`. This table gives the share of the processor time in the samples
with a wait call at the top:

| back-end | system | `dashboards/variables.toml` | the built-in dashboard |
|---|---|---|---|
| samply at 1000 samples each second | macOS | 57 percent | 29 percent |
| xctrace | macOS | 3 percent | 2 percent |
| perf at 1000 samples each second | Linux | 0 percent | 0.2 percent |
| samply at 1000 samples each second | Linux | 1.5 percent | 2.7 percent |

A run of samply on macOS at 10000 samples each second put 28 percent on a wait
call. The processor time in the samples was 72 to 101 percent of the processor
time that the script read from the system. samply gave 94 to 101 percent.
xctrace gave 83 to 88 percent, and perf gave 72 percent. perf and xctrace attach
after the start of the program, so their samples do not hold the start. The
cause of the rest of the difference is not known.

**The template CPU Profiler.** xctrace 27.3 also holds the template CPU
Profiler. It takes a sample each 1,000,000 processor cycles of a thread, and
the weight of each sample is a count of cycles. A copy of the script read its
table `cpu-profile` for 60 seconds with each dashboard. The trace states
`callstack="user"` for that table. The samples held no time of a system call:

| template | dashboard | processor time in the samples over the processor time of the system | share of the stacks with the size of the terminal | share of the stacks with the list of the processes |
|---|---|---|---|---|
| Time Profiler | `dashboards/variables.toml` | 88 percent | 42 percent | 0 percent |
| CPU Profiler | `dashboards/variables.toml` | 52 percent | 0 percent | 0 percent |
| Time Profiler | the built-in dashboard | 83 percent | 9 percent | 51 percent |
| CPU Profiler | the built-in dashboard | 29 percent | 0 percent | 4 percent |

The function `__open` held 36 percent of the samples of Time Profiler with
`dashboards/variables.toml`, and no sample of CPU Profiler. For CPU Profiler,
the copy counted 1000 cycles as 1 microsecond. The rate of the cycles changes
from one kind of core to the other, so the third column of CPU Profiler is not
exact.

**The self test.** `python3 scripts/profile.py --selftest` ran 50 checks, and
each check passed. It took 4.8 seconds on macOS, and 3.3 seconds on Linux in
a container of the image `rust:1.100.1` with Python 3.13.5.

**The mutants.** `python3 scripts/mutate.py docs/contributor/mutants/0193-the-script.toml`
caught each of the 45 mutants. It took 3 minutes and 38 seconds on macOS. The
load average of one minute was 4.7 at the start and 3.7 at the end.

| mutant | rule | result |
|---|---|---|
| 1 | a short name removes the `::` before a list of generic arguments | caught |
| 2 | a list of generic arguments can follow the name of a closure | caught |
| 3 | a short name keeps a `<` at the start of a name, which starts `<Type as Trait>` | caught |
| 4 | the arrow `->` inside a list of generic arguments ends no list | caught |
| 5 | the script removes the hash of a crate from a name | caught |
| 6 | the script removes the hash at the end of a name of the older form | caught |
| 7 | the reader of samply reads the threads of the program alone | caught |
| 8 | the reader of samply ignores the suffix of the id of a process on Linux | caught |
| 9 | a sample with no processor time gets no weight | caught |
| 10 | the weight of a sample of samply is its processor time, and not its count | caught |
| 11 | a profile of samply with no processor time returns an error | caught |
| 12 | the reader of samply puts each inlined function above its symbol | caught |
| 13 | a frame with no name keeps its address and its library | caught |
| 14 | the reader of xctrace follows each reference | caught |
| 15 | the reader of xctrace drops a row of a thread that does not run | caught |
| 16 | the reader of xctrace reads the threads of the program alone | caught |
| 17 | the reader of xctrace puts the first function of the thread first | caught |
| 18 | the weight of xctrace holds nanoseconds | caught |
| 19 | the period of perf holds nanoseconds | caught |
| 20 | the reader of perf keeps the name of the symbol and drops the last inlined function | caught |
| 21 | the name of a thread of perf can hold a space | caught |
| 22 | a frame of perf with no name keeps its address and its file | caught |
| 23 | a line of perf script that the reader cannot read returns an error | caught |
| 24 | the total time of a function counts each sample one time | caught |
| 25 | the share of the wait calls holds the samples with a wait call at the top | caught |
| 26 | a folded stack holds no `;` inside a name | caught |
| 27 | a folded stack starts with the name of the thread | caught |
| 28 | the processor share divides the processor time by the time of the wall clock | caught |
| 29 | the report adds the note only for a large share of the wait calls | caught |
| 30 | a table ranks the functions by their time | caught |
| 31 | the table of the threads counts the ids of each name | caught |
| 32 | xctrace takes no `--rate` | caught |
| 33 | the stated time must be more than 0 | caught |
| 34 | the script takes the path of exactly one program | caught |
| 35 | a back-end that does not exist returns the code 3 | caught |
| 36 | a back-end on an operating system that does not have it returns an error | caught |
| 37 | the program is the child process of samply | caught |
| 38 | the script removes each file that it made | caught |
| 39 | the option `--keep` keeps the files of the back-end in its folder | caught |
| 40 | the option `--folded` writes the folded stacks | caught |
| 41 | a back-end that returns an error gives an error | caught |
| 42 | an exit code of samply that is not 0 gives an error | caught |
| 43 | an exit code of the program under xctrace or perf that is not 0 gives an error | caught |
| 44 | an error of a program that stops early holds the last text of the terminal | caught |
| 45 | an error of a back-end holds the last lines of its log | caught |

The file holds no mutant of the two ways to read the processor time of a
process. One mutant would give a different result on each system. The self
test reads the processor time of a child process of the shell, and it compares
the value with the value of `wait4`.

## Designs that the project rejected

- **dtrace.** It needs the user root on macOS, and the protection of the
  system limits it further. The project runs no command as root on the machine
  of a contributor.
- **cargo flamegraph.** It builds the program itself, and it runs dtrace on
  macOS and perf on Linux. It therefore needs root on macOS. Its output is a
  picture, and an agent cannot read a picture well. It also weighs each sample
  by its count.
- **A picture in place of a table.** A picture of a flame graph does not fit a
  pull request as text, and two pictures are hard to compare. The option
  `--folded` writes the input of such a picture, so a person can still make
  one.
- **A profile of a debug build.** A debug build inlines no function, and it
  adds checks that a release build does not hold. Its hot functions are
  therefore not the hot functions of a release build. The tool profiles any
  build that a person gives it, and
  `docs/contributor/processor-time.md` names the release build with line
  tables.
- **xctrace with `--launch`.** xctrace gave the program no terminal, as the
  section "Measurements" states.
- **samply with `--pid` on macOS.** The help of samply 0.13.1 names that
  option for Linux alone. On macOS, the command `samply setup` must first sign
  samply before it attaches to a process. The script starts the program
  through samply, which needs no such step.
- **The template CPU Profiler of xctrace.** Its samples hold only the code of
  the user, and not the time of each system call. The section
  "Measurements" shows that this time is a large part of the processor time
  of this program. Its weight is also a count of cycles and not a time. The
  script therefore uses Time Profiler. A person can still open CPU Profiler in
  Instruments to compare two functions of the program alone.
- **A weight of one for each sample.** The program waits for most of each
  second, so a wait call would top each table. The section "Context" states
  this fault.
- **A runner of its own.** A second runner would copy the runner of
  `scripts/measure.py`, and a fix of one runner would then miss the other.
