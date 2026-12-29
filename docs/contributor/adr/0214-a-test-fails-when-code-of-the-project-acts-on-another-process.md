# ADR 0214: A test fails when code of the project acts on another process

| field | value |
|---|---|
| Status | Accepted. [ADR 0226](0226-the-option-install-logger-gives-the-logger-to-the-service-manager.md) replaces the rule for the programs that the code can start. |
| Recorded | 2026-12-24 |
| Source | A request of the owner of the project, on 2026-12-23. |
| Code | `crates/xtask/src/processes.rs`, and the attribute `forbid(unsafe_code)` in ten crate roots, which the constant `ROOTS` of that file lists |
| Tests | `no_code_of_the_repository_acts_on_another_process` and each other test of `crates/xtask/src/processes.rs`; the 56 mutants of `docs/contributor/mutants/0214-no-act-on-a-process.toml` |
| Related | [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [ADR 0151](0151-the-program-restores-the-terminal-when-a-signal-stops-it.md), [ADR 0175](0175-a-test-fails-when-a-file-of-the-repository-holds-a-line-of-a-conflict-marker.md), [ADR 0197](0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md) |

## Context

floc lists the processes of a machine, and it reads keys and the mouse. A
person can run it as the user `root`. A fault in such a program can end a
process that the person needs.

The code never did so, but no text stated the rule and no check held it. The
ability is one call away, and it needs no `unsafe` code. The type `Process` of
the crate `sysinfo` holds the safe methods `kill`, `kill_with`,
`kill_and_wait`, and `kill_with_and_wait`. The crate `rustix` holds the safe
functions `kill_process` and `setpriority_process`.

A probe added a call of `sysinfo::Process::kill` and a start of the program
`true`. The section "Measurements" states that no check reported either one.

## Decision

1. No code of a library, of thunderbox, or of floc sends a signal to another
   process, ends it, or changes its priority.
2. The code that a person installs starts no program, except `id` in the
   function `lookup_user`. ADR 0135 records that start.
3. A test of the crate `xtask` holds both rules. It reads the text of each file
   that ends in `.rs` of each crate, with the build scripts and the examples. It
   therefore reads the code of macOS on Linux, and it reads a new file with no
   change to a list. The failure names the file, the line, and the rule.
4. The test splits each file into tokens, and it reads no comment and no string
   as code. A comment can name the command `kill`, and the test can hold each
   forbidden name in a string. The test therefore also reads its own file.
5. The test reads no item below the exact attribute `#[cfg(test)]`, and no
   directory `tests` or `benches` of a crate. A test can start a program and end
   it. A file that `#[cfg(test)] mod name;` names is not such an item, so the
   test reads that file.
6. The rule about a start does not cover the crate `xtask`. That crate starts
   `cargo` and `mdbook`, and no person installs it. The rule about a signal
   covers it.
7. The test reports each of these:
   - a word that holds `kill`, a word that starts with `setpriority`, and each
     name of the constant `ACTS`, such as `sigqueue`, `pidfd_send_signal`,
     `ptrace`, and `TerminateProcess`;
   - each path to `std::process` or `tokio::process` that does not name an item
     of the constant `HARMLESS`, such as `exit` or `id`. A glob, another name
     with `as`, and `CommandExt` are such paths;
   - each path `Command::new`;
   - each name of the constant `STARTS`, such as `fork`, `execv`, and
     `posix_spawn`;
   - the functions `system` and `clone` of the crate `libc` or of an `extern`
     block;
   - each way to hide a name: a glob of `libc`, another name for `std` or
     `libc`, the attribute `link_name`, `dlsym`, `syscall`, `asm!`, `include!`,
     and an attribute `path` that leaves the directory.
8. The test reports a file that it must read and does not find. It reports a
   crate outside the directory `crates`, and a permission that no code uses. It
   returns an error for a symbolic link and for a text that it cannot follow.
9. Eight crate roots hold `#![forbid(unsafe_code)]`. The crates
   `thunderbox-source` and `thunderbox-source-testdata` hold `unsafe` code in
   their tests alone. Their roots hold
   `#![cfg_attr(not(test), forbid(unsafe_code))]`. The root of the data source
   sysinfo holds neither, because that crate calls the kernel of macOS. The test
   reports a root that loses its line, and a new root with no line.

The stop of the program does not change. ADR 0151 states it.

## Consequences

- Another start of a program needs a change to the constants of the test. A
  reviewer then sees it. Section 4.5 of `CLAUDE.md` gives the steps.
- A word of the project that holds `kill` gives a report, also when it acts on
  nothing. Only a word that holds `skill` passes. Choose another word.
- A type with the name `Command` cannot have a function `new` in the code of a
  person who installs the program. The enum `Command` of the program has none.
- The build of the package runs the test, because the test reads only
  `Cargo.toml` and `crates`.
- An example and an integration test are crate roots too. No rule asks them for
  the attribute.

The test reads names, and it does not prove what the program does. It cannot
find these acts:

- an act inside a dependency, behind a function whose name does not say so;
- a name that a macro joins from parts;
- a text that acts: a write to a file such as `cgroup.kill` or `oom_score_adj`,
  or a message to another program that then ends a process;
- a function of the system that no list of the test names;
- a target whose `Cargo.toml` names a file below `tests` or outside the crate;
- the code of `prototypes`, which is not a part of the workspace.

A reviewer still reads each change for these.

## Measurements

The measurements ran on macOS arm64 with release 1.100.0, at commit `151f6b4`
of `main` and with the change of this record.

The probe made two changes. A public function of the data source sysinfo called
`sysinfo::Process::kill`, and no code called that function. The function
`apply_key` started the program `true` for the key `K`. No program of that build
ran. For each check that runs the program, a function that no code calls held
the start in place of the key.

| moment | result of the probe |
|---|---|
| before this record | Thirteen of the fourteen checks of section 4 of `CLAUDE.md` passed. `cargo nextest run --workspace` wrote `3937 tests run: 3937 passed, 1 skipped`. The last check, `cargo deny`, could not fetch its database. It reads `Cargo.lock` alone, and the probe did not change that file. |
| after this record | `no_code_of_the_repository_acts_on_another_process` failed, and it named both lines. |

The failure held these two lines:

```
crates/thunderbox-source-sysinfo/src/lib.rs:294: The code names `kill`. No code sends a signal to another process, ends it, or changes its priority.
crates/thunderbox/src/lib.rs:2584: The code names `std::process::Command::new`. The code starts no program, except `id` in the function `lookup_user`.
```

The command `cargo nextest list --workspace` wrote 3937 lines before this record
and 3958 lines with it. The file of mutants gave the result caught for each of
its 56 mutants. These six put an act into the code:

- a call of `kill` of the crate `sysinfo`;
- a call of `kill_process` of the crate `rustix`;
- a call of `kill` of the crate `libc` in a file that only macOS compiles;
- a start of a program in `apply_key`;
- a second start of a program in the file of `lookup_user`;
- a start of another program in `lookup_user`.

The command of the file builds the crate `xtask` alone. No command compiled or
ran such a mutant.

The first run of the file found one rule that no test held: the report of a path
that holds `process` and `CommandExt`. A text of the test
`each_way_to_start_a_program_gives_a_report` now holds that rule.

## Designs that the project rejected

- **The list `disallowed-methods` of clippy.** Clippy finds the real function
  behind each name, but it reads only the code that the system compiles. A run
  on Linux does not read the three files of macOS. An `#[allow]` hides a report,
  and the tests and `xtask` would each need one. Code that gives a
  function another name must first write its real name, and the test finds that
  line.
- **A search for plain words.** The words of the rule stand in two comments of
  `stop.rs`. A search for `process::{` finds a module of the data source.
- **`#![forbid(unsafe_code)]` alone.** The safe functions of `sysinfo` and
  `rustix` need no `unsafe` code.
- **A crate that parses Rust, such as `syn`.** The test needs only words and
  paths. A new crate brings its own updates and advisories.
- **A list of the permitted functions of `libc`.** Each new call of the kernel
  would need a change to the list, also a call that only reads.
