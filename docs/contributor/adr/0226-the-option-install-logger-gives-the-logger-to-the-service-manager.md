# ADR 0226: The option --install-logger gives the logger to the service manager

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-29 |
| Source | A request of the owner of the project, on 2026-12-29. The owner also gave the decision that section 4.5 of `CLAUDE.md` asks for. |
| Code | `crates/thunderbox/src/service.rs`; the constants `LAUNCHD_MARK` and `SYSTEMD_MARK` of `crates/thunderbox/src/logger.rs`; the function `parse_arguments` and the constant `HELP` of `crates/thunderbox/src/lib.rs`; the constant `PERMISSIONS` of `crates/xtask/src/processes.rs` |
| Tests | The tests of `service.rs`. The cases of the two options in the test of `parse_arguments` of `lib.rs`. The tests of `processes.rs` that name `start_manager`. The file `docs/contributor/mutants/0226-install-logger.toml` takes each rule out of the code. `scripts/mutate.py` caught each of its 45 mutants. |
| Related | [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [ADR 0214](0214-a-test-fails-when-code-of-the-project-acts-on-another-process.md), [ADR 0217](0217-tests-compare-the-help-text-with-the-keys-that-the-program-reads.md), [ADR 0219](0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md) |

This record replaces rule 2 of ADR 0214, which let the code start the program
`id` alone. It also replaces the rule of ADR 0219 that the program installs no
service. Each other rule of the two records holds.

## Context

A service manager is the part of a system that starts a program at a login. It
is launchd on macOS and systemd on most Linux systems. ADR 0219 gave a person
the option `--service-file`, which writes the file that a service manager needs.
The person then made a folder, saved the file, and ran one command of macOS or
two commands of Linux. The owner of the project found these steps too
complicated, and asked for one command.

The program must start another program for this, because launchd and systemd
offer no other simple way. ADR 0214 forbids such a start without a decision of
the owner.

## Decision

1. **Two options.** `--install-logger` writes the service file to its place, and
   it tells the service manager to start the logger. `--remove-logger` tells the
   service manager to stop the logger, and it deletes that file. Both programs
   take the options.
2. **The exception to ADR 0214.** The function `start_manager` of
   `crates/thunderbox/src/service.rs` can start `/bin/launchctl` and
   `systemctl`. No other function of the program can start a program. Only the
   two options reach the function, and no key, variable, or dashboard file
   does. The test of ADR 0214 permits each of the two starts one time, in that
   function alone. The permission for `id` stays as it was.
3. **The service manager stops the logger.** The code still sends no signal. The
   commands `bootout`, `restart`, and `stop` make launchd or systemd send
   `SIGTERM` to a process. That process is the logger, which the commands name by
   its label or its unit. It happens only when a person gives one of the two
   options. This is the one case where the code asks another program to end a
   process.
4. **The commands.** The program passes fixed arguments, and it starts no shell.

   | step | macOS | Linux |
   |---|---|---|
   | the check before the first change | `launchctl print gui/UID` | `systemctl --user show --property=Version` |
   | the install, after the write of the file | `print` of the service, `bootout` when launchd holds it, and `bootstrap gui/UID FILE` | `daemon-reload`, `enable`, and `restart` |
   | the remove, before the delete of the file | `print` of the service, and `bootout` when launchd holds it | `show` of the unit, `stop` when it runs, and `disable` |
   | the remove, after the delete of the file | none | `daemon-reload` |

5. **A second install starts the new file.** On macOS, `bootout` can return
   before the logger stopped, and it can then return an error. The program
   therefore asks launchd each 100 ms whether it still holds the logger, for 30
   seconds at most. `bootstrap` can return an error for a moment after that, so
   the program tries it 10 times in 5 seconds. On Linux, `restart` waits for the
   stop, and it also starts a logger that does not run.
6. **The program reads the exit code of `launchctl print`, and not its text.**
   The manual states that the text is no interface. The program reads the
   text of `systemctl show`, because its manual offers that text to programs.
7. **A failure.** The program checks everything that it can check before the
   first change. The error then says that the program changed nothing. A
   command that fails after the write leaves the new file on the disk. The
   error holds the command, its exit code, and its text. It names the file, and
   it names the two commands that a person can run next. The program writes no
   text of a success, and it returns 1. A logger that does not stop keeps its
   file.
8. **A remove with no logger is no fault.** The program says that no logger is
   installed, and it returns 0. It deletes a file whose logger does not run, and
   it stops a logger that runs with no file.
9. **The program knows its own file by a comment.** Each file of
   `--service-file` holds the sentence of `LAUNCHD_MARK` or `SYSTEMD_MARK`. A
   file with no such sentence belongs to another writer, and so does each
   symbolic link. The program then changes nothing and returns an error.
   home-manager writes such links. On Linux, the remove also returns an error
   for a unit that runs from the file of another writer.
10. **A path that does not last.** The install returns an error for a program
    in `/nix/store`, because that path names one release. It gives a warning
    for a program below a folder that holds the file `CACHEDIR.TAG`. Cargo
    writes that file into its folder `target`. Such a logger works until a
    person deletes the folder.
11. **The user `root` gets an error.** With `sudo`, the program would install
    the logger for the wrong account.
12. **The number of the user** comes from the function `geteuid` of the crate
    `rustix`. The function needs no `unsafe` code. The data source sysinfo
    already uses the crate, so `Cargo.lock` stays as it was.
13. **The path of each program.** macOS keeps `launchctl` at `/bin/launchctl`,
    so the code names that path. Linux has no one place for `systemctl`, and
    NixOS keeps it outside `/usr/bin`. The code therefore takes the program
    that `PATH` gives. A person who types `systemctl` gets the same program.
14. **The store options.** The install reads them as `--service-file` does, and
    it returns an error for `--no-store` and for `THUNDERBOX_NO_STORE`. The
    remove touches no store file. It accepts `--state-dir` and `--store-file`,
    and they change nothing. It returns an error for `--no-store`, and it does
    not read the variable. Two options of the logger together return an error,
    and so does each one with a dashboard file.
15. **The install does not ask whether the logger logs.** A logger waits while a
    dashboard holds the store file, also a dashboard of an older release. That
    state is no fault.

## Consequences

- One command installs the logger, and one command removes it.
- The program can now change what a session of a person starts. Only the two
  options do so.
- No test starts `launchctl` or `systemctl`. These rules hold that:
  - Each test gives `install` and `remove` a value of the trait `Manager`,
    which records the commands. It also gives a home folder in the temporary
    folder of the system.
  - In a unit test, `start_manager` returns an error before it starts
    anything. A change that breaks another rule therefore reaches no service.
  - No file of the directory `tests` can name one of the two options, because
    those tests run the real program. A test reads the files for this.
- No mutant can make another option do the work of `--install-logger`. A test of
  the real program that gives the other option would then change the machine.
- The two sentences of rule 9 are now a format. A change of a sentence must keep
  the old one as a second mark.
- A person who edits the service file loses the edit at the next install. A
  person who removes the comment keeps the file.
- On macOS, home-manager gives its service another label. The program does not
  find that service. A second logger then waits, as ADR 0219 states.
- A program that `PATH` names as `systemctl` runs with the rights of the person.
  The same is true for the shell of that person.
- The program does not see a logger that stops with an error after its start.
  The text of the install names the command that reads the state.

## Measurements

On macOS 26, `launchctl print` returned the code 113 for a service that does not
exist, and the code 112 for a graphic session that does not exist. It returned 0
for the session of the account. These commands only read.

No person ran the two options against launchd or systemd before this record. The
rules for `bootout`, `bootstrap`, and `systemctl` come from the manual pages.

## Designs that the project rejected

**The program writes the file, and the person starts the service.** The person
still needs a second command, and the request was one command.

**The sequence `enable --now` on Linux.** It does not start a service again that runs
already, so a second install would leave the old program in work.

**A `sleep` between `bootout` and `bootstrap`.** The logger writes a whole store
file at its stop, and no fixed time is right for each machine.

**A record of the installed file beside the store file.** The two files can
disagree. The comment moves with the service file, and it also marks a file that
a person saved by hand.

**A warning for a program of Nix.** Nix can delete the old release, and the
logger then stops with no sign. home-manager gives such a person a better way.

**An error for a program in the folder `target`.** A person who builds the
program from its source would then have no way to use the option.

**The owner of the home folder as the user.** `sudo` can keep the variable
`HOME`, so the owner of that folder can differ from the user of the process.
