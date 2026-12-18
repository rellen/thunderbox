# ADR 0197: On macOS the process list reads the kernel with its own code

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18. The owner chose "Own reader only": no patch for the crate `sysinfo`, and no pull request on another repository. |
| Code | `crates/thunderbox-source-sysinfo/src/macos_procs.rs`, `crates/thunderbox-source-sysinfo/src/process_table.rs`, `Reader` and `ProcessSampler` in `crates/thunderbox-source-sysinfo/src/process.rs`, `Own` in `crates/thunderbox-source-sysinfo/src/usage.rs`, the comment of `#![deny(clippy::undocumented_unsafe_blocks)]` in `crates/thunderbox-source-sysinfo/src/lib.rs`, and `LockFile` in `crates/thunderbox-source-sysinfo/src/keeper.rs` |
| Tests | Each test of `crates/thunderbox-source-sysinfo/src/process_table.rs` and of `crates/thunderbox-source-sysinfo/src/macos_procs.rs`; `on_macos_each_process_shows_the_number_of_its_user` and each other test of `crates/thunderbox-source-sysinfo/src/process.rs`; `on_macos_the_share_of_a_read_agrees_with_the_cpu_time_of_the_crate_sysinfo` in `crates/thunderbox-source-sysinfo/src/usage.rs`; `the_drop_of_the_lock_file_lets_the_lock_go_while_a_copy_of_it_is_open` in `crates/thunderbox-source-sysinfo/src/keeper.rs`; the 28 mutants of `docs/contributor/mutants/0197-the-reader-of-the-processes-of-macos.toml` |
| Related | [ADR 0048](0048-the-process-list-reads-the-machine-through-its-own-system.md), [ADR 0120](0120-the-process-list-shows-the-user-of-each-process.md), [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md), [ADR 0193](0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md) |

## Context

The tool of [ADR 0193](0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md)
recorded the built-in dashboard on macOS. The type `ProcessSampler` and the
calls of the crate `sysinfo` held about half of the processor time of the
program. Most of that time was in the system calls `__sysctl` and
`__proc_info`. On Linux the same list held a few percent.

The cause is in the crate `sysinfo` 0.38.4, in the file
`src/unix/apple/macos/process.rs`. The function `update_process` makes these
calls for each process at each refresh, whatever the kind of the refresh asks:

1. `proc_pidinfo` with `PROC_PIDTBSDINFO`, to compare the moment of the start;
2. two calls `sysctl` with `KERN_PROCARGS2`, the size and then the arguments
   and the environment. Before the second call the crate reserves a buffer of
   the size of the area of the arguments;
3. `proc_pidinfo` with `PROC_PIDTHREADINFO`;
4. `proc_pidinfo` with `PROC_PIDTASKINFO`, for the CPU time and the memory.

The function `get_cwd_root` makes no call for the kind of refresh of the
process list. For a process of another user, the first call fails. The crate
then calls `proc_pidpath` at each refresh, and the other calls fail. Each
refresh also calls `proc_listallpids` three times: two times for the count, and
one time for the list.

One call `proc_pidinfo` with `PROC_PIDTASKINFO` gives the three numbers that
the list needs: `pti_total_user`, `pti_total_system`, and
`pti_resident_size`. The two times count Mach ticks, and not nanoseconds. A
Mach tick is the unit of the processor time of the kernel of macOS. The
function `mach_timebase_info` gives the ratio to nanoseconds, and on Apple
Silicon that ratio is not 1.

One call `sysctl` with `KERN_PROC_ALL` gives an entry for every process. The
entry holds these values:

- the number of the process;
- the number of its real user and of its effective user;
- the moment of its start;
- the state of the process;
- the short name of the kernel.

The short name holds at most 16 bytes. The call answers for the processes of
every user. `proc_pidinfo` answers for nearly no process of another user when
the program runs with no root rights.

The crate `libc` 0.2.189 declares the calls and the constants, but it declares
no structure `kinfo_proc` for macOS.

## Decision

The project makes these rules:

1. On macOS the type `ProcessSampler` reads the processes through
   `ProcessTable` of the module `process_table` and the calls of the module
   `macos_procs`. Every other system keeps the crate `sysinfo`, as before. The
   compiler makes the choice with `#[cfg(target_os = "macos")]`. No option and
   no test at run time selects the reader.
2. Each sample makes one call `sysctl` with `KERN_PROC_ALL` for the list. It then
   makes one call `proc_pidinfo` with `PROC_PIDTASKINFO` for each process.
3. The table turns the Mach ticks into nanoseconds with the ratio of
   `mach_timebase_info`. The product uses 128 bits. The column `cputime` takes
   the sum of the user time and the system time.
4. The share of the processor is the processor time between two samples,
   divided by the time between the same two samples. A clock that does not go
   back measures that time. A value of 100 is one whole core, as before. The
   function `share` holds the rule, and it reads no machine.
5. The table finds the name of a process one time, in this order:
   - the last part of the path that the process gave to `exec`, from
     `KERN_PROCARGS2`. The crate `sysinfo` gave this name;
   - the last part of the path of the file of the program, from
     `proc_pidpath`. The crate gave this name for a process of another user;
   - the short name of the kernel.
6. The table keeps the name. It finds the name again when the moment of the
   start or the short name of the kernel changes. A new moment of the start is
   a new process with an old number, and its first sample gives a share of 0.
7. A zombie is a process that ended and that waits for its parent. The table
   gives it no row. The crate `sysinfo` gave it none either.
8. A process whose numbers the kernel refuses holds 0 in the columns `cpu`,
   `cputime`, and `MemB`. The crate `sysinfo` gave the same values.
9. The column `user` takes the effective user of each process, on each system.
   The effective user decides the rights of the process. A program with the
   bit `setuid`, such as `sudo` or `login`, runs with the user of its file. Its
   real user is the user who started it. The programs `btop` and `bottom` show
   the effective user, so the column shows the same user as those programs.
   - On macOS the reader takes the field `kp_eproc.e_ucred.cr_uid` of the
     list. That field holds the effective user, and `btop` reads it too.
   - On every other system the reader takes `effective_user_id()` of the crate
     `sysinfo`. Before this record it took `user_id()`, which gives the real
     user. `bottom` takes `effective_user_id()` too.

   The list gives the user of each process, also of a process of another user.
   On macOS this rule therefore replaces rule 5 of
   [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md).
   The type `UserNames` then names the number, as before. The owner of the
   project confirmed that the column shows the user of each process, also
   `root` and each other user.
10. A process that used no processor time since the sample before shows a
    share of 0. The crate `sysinfo` 0.38.4 kept the share of the sample before in
    that case, because its function `compute_cpu_usage` writes the share only
    when the time grew.
11. On macOS the type `UsageReader` reads the program itself with one call
    `proc_pidinfo` with `PROC_PIDTASKINFO`. It computes the share with the same
    function `share`. The crate `sysinfo` still gives the load average.
12. The module `macos_procs` holds `unsafe` code. The rules of
    [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md)
    apply to it:
    - each `unsafe` block holds one call, and a `// SAFETY:` comment before it
      states why the call is sound;
    - the lint `clippy::undocumented_unsafe_blocks` stops a block with no
      comment;
    - no type of `libc` leaves the module. The module returns plain values, and
      the module `process_table` holds every rule;
    - the module compiles on macOS alone.

    The modules `macos_vm` and `macos_procs` are now the only modules of the
    product code that hold `unsafe` code.
13. The module `macos_procs` declares the structure `kinfo_proc` itself, field
    by field, from `<sys/sysctl.h>` and `<sys/proc.h>` of the SDK of macOS.
    Checks at compile time hold the size of 648 bytes, and the place of each
    field that the code reads. The program `cc` printed those numbers with
    `sizeof` and `offsetof`.
14. The table holds the moment of the start of each process. A later column
    can take it with no new call.

## Consequences

- A sample of the process list on macOS makes one call for the list and one
  call for each process. A new process takes two or three more calls. The
  crate `sysinfo` made five calls for each process at each sample.
- The column `user` shows the name of the user of a process of another user,
  such as `root`. That cell was empty before.
- On each system, a process of a program with the bit `setuid` shows its
  effective user, often `root`. It showed the user who started it before. On
  Linux this is the only change of a row. A process of every other program has
  the same real user and effective user, so its cell stays as it was.
- The list holds the process `kernel_task`, which has the number 0. The crate
  `sysinfo` gave no row for it.
- A process that stops its work shows a share of 0 at the next sample. It
  kept its old share before.
- Each other value of each row stays as it was: the number, the name, the
  CPU time, and the memory. The columns, their order, their widths, and the
  order of the rows stay as they were.
- No scene of `scripts/record-demo.py` reads the data source `sysinfo`, so no
  picture changes.
- The list names more users, so the type `UserNames` starts the program `id`
  more often. A child process gets a copy of each descriptor of the program
  while the system starts it. A copy of the lock file of the store file then
  kept the lock after a close. Under `cargo test`, which runs the tests of a
  crate in one process, a test of the store file then found its own file
  locked. The type `LockFile` of `keeper.rs` therefore lets the lock go with
  `flock` before it closes the file. That call frees the lock for each copy.
  [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
  holds the rules of the lock, and they stay as they were.
- The kernel can change the structure `kinfo_proc` in a later release of
  macOS. The checks at compile time hold only the Rust side. The test
  `the_list_holds_this_process_with_its_user_and_its_parent` compares the
  fields with the values of the program itself.
- The module compiles on macOS alone, so the Linux job of the workflow cannot
  check it. The macOS jobs of the matrix check it. The rules of the module
  `process_table` compile on every system, and their tests run on every system.
- Nobody ran the reader on a Mac with an Intel processor. There the ratio of
  the timebase is 1 to 1, and the test of the share of `UsageReader` cannot
  find a fault of the ratio.
- The crate `sysinfo` still reads the list of the users, the load average, and
  every signal of the store.

## Measurements

These measurements give relative values alone. The report of the work holds
the values of the machine.

- The method of the profile: a release build with the tables of the source
  lines, and `python3 scripts/profile.py --backend xctrace` on the built-in
  dashboard with `--no-store`. Each run took 60 seconds. Two runs came before
  the change, and two runs came after it. The share of the process list is the share of the
  processor time in the samples whose stack holds `ProcessSampler`. The
  machine ran builds of other work at the same time, so the load average was
  high in each run.
- Before the change, the process list held about 60 percent of the processor
  time in the samples. After the change, it held about 26 percent. The
  processor time of the process list fell to about a quarter. The processor
  share of the whole program fell by about 45 percent.
- After the change, the calls `proc_pidinfo` held about half of the time of the
  process list. The call for the list held about a fifth, and the names of the
  new processes held about a fifth. The machine started many short processes
  for its builds at that time.
- The test `a_read_of_the_table_takes_less_time_than_a_refresh_of_the_crate_sysinfo`
  takes the median of 21 reads of the list. One read of the table took about
  a tenth of the time of one refresh of the crate `sysinfo`, in three runs. One
  read of the program itself took less than a fiftieth of the time of the crate.
- The test `the_table_gives_the_rows_that_the_crate_sysinfo_gives` read the
  list of the table and of the crate at nearly the same moment. Each process
  that both lists held had the same name. The crate gave no user and no memory
  for about a quarter of the rows. The new list gave the user of each row.
- The short name of the kernel was the name of the crate for about two thirds
  of the processes. Each other short name was cut at 16 bytes, or it named the
  file of a program that the process started through a link. An example is
  `coreutils` for the program `head`.
- The name from `proc_pidpath` was the name of the crate for nearly every
  process. It differed for a program that the process started through a link,
  as `clang-21` for `clang`.
- `proc_pidpath` for every process took ten times or more the time of the call
  for the whole list. The table therefore calls it for a new process alone.
- A call `sysctl` with `KERN_PROCARGS2` and a buffer of 4096 bytes gave a wrong
  name for about a quarter of the processes. The kernel copies the end of the
  area of the arguments when the buffer is too small. The table therefore asks
  for the size first, as the crate `sysinfo` does.

## Designs that the project rejected

- **A patch for the crate `sysinfo`.** The owner chose the own reader. A patch
  would wait for a release of the crate, and that release asks for a newer
  release of Rust than the workspace takes.
- **A longer interval for the process list.** The cost of each sample stays
  the same, and the column `cpu` then covers a longer time. The owner chose 2
  seconds in [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md).
- **`proc_pidinfo` with `PROC_PIDTHREADINFO` for each thread.** The kernel
  gives a share for each thread that it decays over about half a second. The
  list then needs one call for each thread, and the calls for all threads took
  4.81 ms on 2026-12-09. The kernel also refuses it for a process of another
  user.
- **`proc_listallpids` and `proc_pidinfo` with `PROC_PIDT_SHORTBSDINFO` for each
  process.** The call answers for a process of another user, and it gives the
  number of the user and the short name. It gives no moment of the start, and
  it needs one call for each process. The processes of other users are about a
  quarter of the list. The calls for them alone took more time than the one
  call `sysctl` with `KERN_PROC_ALL` for the whole list.
- **The short name of the kernel alone.** It cuts a third of the names at 16
  bytes, and it changes the name of a program that started through a link.
- **`proc_pidpath` alone for the name.** It changes the name of a program that
  started through a link, as `coreutils` for `head`.
- **`proc_name`.** It reads the name of `PROC_PIDTBSDINFO`, which holds 32 bytes
  at most. The kernel refuses it for a process of another user.
- **`getrusage` with `RUSAGE_SELF` for `UsageReader`.** It gives the CPU time of
  the program. Its field `ru_maxrss` is the largest resident memory since the
  start, and not the memory now. The footprint shows the memory now.
- **The crate `sysinfo` for `UsageReader`.** It works, and it costs little. A
  read of the program itself still listed every number of a process of the
  machine, and it made five calls for the program. The new reader makes one
  call, and it uses the rules of the process list.
- **The real user of each process.** The field `kp_eproc.e_pcred.p_ruid` of the
  list gives it, and `user_id()` of the crate `sysinfo` gives it. A process of
  `sudo` then shows the person who started it, and not the user whose rights
  it holds. `btop` and `bottom` show the effective user, and the owner chose
  the same user.
- **A choice at run time between the two readers.** No person needs the old
  reader on macOS, and both readers give the same rows. A choice at run time
  would keep two readers in each build of macOS.
- **A crate with a safe interface for these calls.** The project did not
  examine one. It would add a crate to `Cargo.lock`, and ADR 0148 states the
  same reason for its module.
