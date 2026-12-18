# ADR 0135: The process list asks the operating system for the name of a system user

| field | value |
|---|---|
| Status | Accepted. On macOS, [ADR 0197](0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md) replaces rule 5: the list of the kernel gives the number of the user of each process. |
| Recorded | 2026-12-03 |
| Source | The owner of the project answered "Name the system users" on 2026-12-03. |
| Code | `lookup_user`, `read_users`, and `UserNames` in `crates/thunderbox-source-sysinfo/src/process.rs` |
| Tests | `the_list_of_the_users_is_read_one_time_for_many_samples`, `an_identifier_of_the_first_list_does_not_reach_the_lookup`, `an_identifier_that_the_lookup_names_gives_the_name`, `an_identifier_that_the_lookup_does_not_name_gives_the_number`, `one_call_gives_the_name_the_number_and_the_empty_text_for_the_three_cases`, `the_lookup_runs_one_time_for_an_identifier_across_many_samples`, `a_new_identifier_does_not_read_the_list_again`, `the_machine_names_the_identifier_0_root`, and `a_sampler_reads_the_list_of_the_users_one_time_for_many_samples` in `crates/thunderbox-source-sysinfo/src/process.rs` |
| Related | [ADR 0120](0120-the-process-list-shows-the-user-of-each-process.md) |

## Context

[ADR 0120](0120-the-process-list-shows-the-user-of-each-process.md) gave the
process list a column `user`. The crate `sysinfo` lists the users of the
machine, and it leaves out an account whose shell ends with `/false` or
`/uucico`. A system user of macOS has the shell `/usr/bin/false`. The list
therefore holds no name for such a user.

The crate `sysinfo` in version 0.38.4 holds no function that looks one number
up. `Users::get_user_by_id` searches the same filtered list.

The measurement of this record found a second cause. On macOS, the call
`proc_pidinfo` with `PROC_PIDTBSDINFO` fails for a process of another user,
when the program runs with no root rights. The crate `sysinfo` then gives no
user number for that process. On one machine, 190 of 892 rows held an empty
cell, and no row held a number. A lookup by number cannot name those rows,
because the row has no number.

The owner of the project answered "Name the system users" on 2026-12-03. After
the measurement, the owner answered "Leave the cells empty".

## Decision

The project makes these rules:

1. The type `UserNames` reads the list of the users one time, at the first
   sample. For a number that the list does not hold, it asks the function
   `lookup_user` for the name.
2. The function `lookup_user` starts the program `id` with the options `-un`
   and the number. The program is part of macOS and of every Linux system that
   the project supports. The function returns no name when the system has no
   such program, when the program returns an error, or when it writes no text.
3. The type asks one time for each number, and it keeps the answer. The answer
   "no name" is also an answer. A process list refreshes each second, and no
   refresh starts a program for a number that an earlier refresh asked for.
4. A user with no name shows its number, as before.
5. A process for which the crate gives no user number keeps an empty cell, as
   before. The project does not look for that number by another way.
6. The type never reads the list again. The lookup names a user that a process
   adds while the program runs, so rule 3 of ADR 0120 has no work left.
   [ADR 0120](0120-the-process-list-shows-the-user-of-each-process.md) keeps
   every other rule.
7. The type takes the reader of the list and the lookup as two functions. A unit
   test gives it made-up values. One test calls `lookup_user` with the number 0
   and expects `root`, which the user database names on macOS and on Linux.
8. A system with no numbers for its users, as Windows, has no number to ask for.
   The function `lookup_user` there returns no name.

No scene reads the machine, so no picture changes. The scene `app` reads the
data source testdata, and its names are a fixed list.

## Consequences

- On macOS, when the program runs with no root rights, the processes of other
  users show no user. Their cells stay empty.
- The lookup helps where a process has a number and the first list holds no
  name for it. A user of a directory service on Linux is an example.
- The first sample starts one `id` program for each number that the list leaves
  out. One start took about 7 ms. A machine with 37 users, all of them unlisted,
  would cost about 0.3 seconds one time. No later sample starts a program for
  these numbers.
- The program `id` must be on the path of the program. A machine that has no
  such program shows the number, as before.
- The code of the project holds no `unsafe` block, and the project has no new
  crate.
- A user named with digits only, as `501`, can confuse `id`, because the
  program reads its argument as a name first. No such account is known.

## Measurements

The machine ran macOS with about 900 processes. The test was a temporary test
that the commit does not hold. The counts are the rows of the process list, the
rows whose `user` is empty, and the rows whose `user` is a number:

| build | rows | empty | number |
|---|---|---|---|
| before this record | 892 | 190 | 0 |
| after this record | 907 | 189 | 0 |

The row counts differ because the machine ran other work. The check outside the
program agrees: `proc_pidinfo` failed for 189 processes of other users, and
for 3 processes of the current user, out of 922 processes.

The program `id` named all 37 numbers that `ps` listed. One start took about 7
ms.

The design (a) below needs one run of `ps`. These measurements show its cost:

| measurement | result |
|---|---|
| one run of `/bin/ps -A -o pid=,uid=` | 24.3 ms of processor time, 25.5 ms wall |
| runs in 60 samples, one sample each second | 60 of 60 |
| new processes of other users in 60 seconds | 78 |
| the cost of 60 runs in 60 seconds | 2.4 percent of one processor |
| the whole program `thunderbox` with the built-in dashboard, over 60 seconds | 1.72 percent of one processor |

The run count comes from a model of the rule in Python. The model keeps the
number of each process that has one. It drops the entry when the process
leaves. It runs `ps` when a process of another user appears that no entry
holds. The share of the program comes from a release build in a terminal of
110 by 32 cells. The system reports the processor time of the program.

## Designs that the project rejected

The owner of the project chose the empty cell over each of these designs on
2026-12-03.

- **(a) One run of `ps` for each sample that holds a process with no number.**
  The program `ps` lists the number of every process. System helper processes
  start about one each second, so the run happens at each sample. The cost is
  2.4 percent of one processor, which is more than the whole program uses
  (1.72 percent).
- **(b) One run of `ps` each 10 seconds.** The cost is about 0.24 percent of
  one processor. A new process of another user shows an empty cell for up to 10
  seconds, and a short process never shows a name.
- **(c) A call of `proc_pidinfo` or of `sysctl` with `KERN_PROC` through the
  crate `libc`.** No program starts, but the call needs `unsafe` code, and the
  project holds none. The call `proc_pidinfo` is the call that fails for a
  process of another user, so only `sysctl` can give the number.
- **(d) A crate with a safe API for that call.** The project did not examine
  such a crate. It would add a crate and its dependencies to `Cargo.lock`.
- **A function of the crate `sysinfo`.** The crate has no function that looks
  one number up. `Users::get_user_by_id` searches the list that leaves out the
  system users, so it returns no name for them.
- **The C function `getpwuid_r` through a crate.** A call of the function needs
  `unsafe` code. A crate such as `uzers` or `nix` gives a safe interface. It is
  a new crate for one call of one function, and `Cargo.lock` and the flake then
  change. The program `id` answers the same question with no new crate.
- **A program of the system for each row at each sample.** This design starts
  about 900 programs each second. The type keeps each answer, so it starts one
  program for each number.
- **A read of the whole list again for a new number.** This is rule 3 of
  ADR 0120. It reads the whole user database for a number that the list leaves
  out, and it names no system user.
