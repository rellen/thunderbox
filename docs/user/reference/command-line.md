# The command line

This page lists the arguments and the options of the programs `thunderbox`
and `floc`. It also lists each key, and each text of the status row.

## Two programs

The package `thunderbox` holds two programs, and the same code runs both:

- `thunderbox` is the dashboard platform. With no file, it shows a dashboard
  over the data source `testdata`, which makes its own values. That dashboard
  shows each type of panel, and it reads no data of this machine.
- `floc` shows the state of this machine. With no file, it shows a dashboard
  that reads this machine through the data source `sysinfo`.

Each program reads the same arguments, options, keys, and variables. Each
program also shows each dashboard file. These texts name the program that
runs:

- the help text, and the line of `--version`;
- the errors of the command line;
- the label of the footprint;
- the question of the dialog that confirms the stop;
- the title of the dashboard inside the program.

The examples of this page show `thunderbox`, and floc writes `floc` in each
such place.

The command `thunderbox` with no file draws this dashboard. It holds a panel
of each type. Each panel title names the type of the panel and its query. The
row panel reads no query, so its title is the type alone:

![thunderbox with no file draws ten panels of nine types over the data source testdata. Each panel title names the type of the panel and its query. The key Tab moves the cyan border from panel to panel. The key Enter on the row panel hides the top panel and the grid panel, and the key Enter shows them again. The status row ends with the hints enter fold and z full screen. It adds the hint ,.i sort while the cyan border stands on the table panel or the top panel.](../../media/built_in.gif)

No key, option, or variable of the programs sends a signal to another process,
ends it, or changes its priority. The options `--install-logger` and
`--remove-logger` ask the service manager of the system to stop or start the
logger of the program. The section [Install and remove](#install-and-remove)
states the rules.
[ADR 0214](../../contributor/adr/0214-a-test-fails-when-code-of-the-project-acts-on-another-process.md) records the rule.

Both programs use the same folder of the store file and the same variables.
[ADR 0203](../../contributor/adr/0203-the-program-floc-shows-this-machine-and-thunderbox-with-no-file-shows-test-data.md) records the decision.

The tutorial [Watch this machine](../tutorials/watch-this-machine.md) runs the
program for the first time. The guide
[Show an earlier window](../how-to/show-an-earlier-window.md) uses the keys of
the time range. The guide
[Show one panel on the whole screen](../how-to/show-one-panel-on-the-whole-screen.md)
uses the key `z`.

## Usage

```
thunderbox [OPTION] [FILE]
thunderbox [OPTION] -- FILE
thunderbox --help
thunderbox --version
floc [OPTION] [FILE]
floc [OPTION] -- FILE
floc --help
floc --version
```

| argument | what it is |
|---|---|
| `FILE` | The path of a dashboard file. [The dashboard file](dashboard-file.md) states its form. Each program shows its own dashboard when a person names no file. The dashboard of `thunderbox` shows each type of panel over the data source `testdata`. The dashboard of `floc` reads this machine through the data source `sysinfo`. |
| `--` | The argument that ends the options. Each argument after it is a file name. |

The program reads its arguments with these rules:

- The program reads the arguments from left to right. It stops at the first
  argument that decides the result, and it reads no later argument.
- The argument `-h` or `--help` gives the help text. The argument `-V` or
  `--version` gives the version.
- Any other argument that starts with a dash is an unknown option. The program
  returns an error that names the option.
- A second file name returns an error that names that file. The program shows
  one dashboard only.
- The first file name decides nothing. The command `thunderbox board.toml
  --help` therefore writes the help text.
- An unknown option before `--help` decides the result. The command
  `thunderbox --colour --help` therefore returns the error for `--colour`.
- The argument `--` ends the options. Each argument after it is a file name,
  even when it starts with a dash. The command `thunderbox -- -dash.toml`
  therefore names the file `-dash.toml`.
- A file name that starts with a dash needs `./` in front of it, or `--` before
  it.
- The program keeps each byte of a file name. A name that is not text reaches
  the file system unchanged.
- The options `--store-file` and `--state-dir` take a value. The value is the
  next argument, even when it starts with a dash, or the text after `=` in the
  same argument. `--state-dir /data` and `--state-dir=/data` are the same.
- A later option of the same name wins over an earlier one.
- The options of the store file and the option `--no-mouse` can stand before
  or after the file name, but not after `--`.

## Options

| option | what the program does |
|---|---|
| `-h`, `--help` | The program writes the help text to the standard output, and it stops. It opens no terminal screen. |
| `-V`, `--version` | The program writes its own name, `thunderbox` or `floc`, and its version to the standard output, and it stops. This workspace holds the version `0.0.0`. |
| `--no-store` | The data source sysinfo keeps the samples of this machine in memory alone. The program reads no store file and writes none. |
| `--store-file PATH` | The program keeps the samples of this machine in the file PATH. The program makes each folder of the path that does not exist. |
| `--state-dir DIR` | The program keeps the samples of this machine in a file in the folder DIR. The name of the file holds the host name of the machine. |
| `--no-mouse` | The program does not capture the mouse. The terminal then keeps the mouse, so a drag selects text as it does for any other program. The section [Mouse](#mouse) states the rules. |
| `--log` | The program runs a logger in place of a dashboard. A logger keeps the samples of this machine in the store file until a signal stops it. The section [Logger](#logger) states the rules. |
| `--service-file` | The program writes a file to the standard output, and it stops. The file tells launchd on macOS, or systemd on Linux, to run the logger. The section [Service file](#service-file) states the rules. |
| `--install-logger` | The program starts the logger now and at each login, and it stops. It writes the service file to its place, and it starts `launchctl` on macOS, or `systemctl` on Linux. The section [Install and remove](#install-and-remove) states the rules. |
| `--remove-logger` | The program stops that logger and deletes the service file, and it stops. It keeps the samples. |

The options `--store-file` and `--state-dir` together return an error. The
section [Store file](#store-file) states the default place and the variables.
Two of the options `--log`, `--service-file`, `--install-logger`, and
`--remove-logger` together return an error, and so does each of them with a file
`FILE`. Each of them reads the options of the store file.

The help text lists these parts:

- the name of the program, and the dashboard that it shows with no file;
- the usage and the argument `FILE`;
- the options;
- the store file, its default folder, and the variables of the environment;
- the logger, its install, and the service file;
- the keys, the keys of the dialog that confirms the stop, and the keys of the
  menu of the groups;
- the mouse, and the rules of the place of the rows of a table panel or a top
  panel.

The block `Usage:` also states that the argument `--` ends the options:

![The program writes its help text. The block Usage states that the argument -- ends the options.](../../media/help.gif)

## Exit code

| code | condition |
|---|---|
| `0` | A person stopped the program with a key. The keys `y`, `Enter`, and `q` of the dialog return this code, and so does the key `Ctrl+C`. The options `--help`, `--version`, `--service-file`, `--install-logger`, and `--remove-logger` also return this code when they work. They return it when the standard output is a closed pipe, as in `thunderbox --help \| head -1`. A logger returns this code after a stop signal. |
| `1` | The program stopped with an error. The program also returns 1 when its standard output is not a terminal. Each error of the command line returns 1 as well. The next two sections list the errors that a person meets most often. |
| `129` | The signal `SIGHUP` stopped the program. The terminal sends this signal when it closes. |
| `130` | The signal `SIGINT` stopped the program. The command `kill -INT` sends it. |
| `131` | The signal `SIGQUIT` stopped the program. The command `kill -QUIT` sends it. |
| `143` | The signal `SIGTERM` stopped the program. The command `kill` sends it, and so does a tool that restarts the program. |
| `101` | The program panicked. A panic is a fault that the program cannot report as an error, and the program stops at once. |

### Stop signals

A signal is a message that the system sends to a program. The program stops
for each of the signals `SIGHUP`, `SIGINT`, `SIGQUIT`, and `SIGTERM`. It
restores the terminal first, in the same way as after a key that stops the
program. The terminal then leaves raw mode and the alternate screen, and it
shows the cursor again. The program needs at most one tenth of a second to read
the signal. A signal asks nothing, also while the dialog that confirms the stop
shows.

The exit code of such a stop is 128 plus the number of the signal. A script can
therefore tell a signal from a stop by a key, which returns 0.

A second signal of the same kind ends the program at once, with the same code.
The program then leaves the terminal as it is. Use the second signal only when
the first signal did not stop the program.

A system that is not Unix has no such signals. The program there stops with a
key only.

A logger of the option `--log` has no key, so a stop signal is its
correct stop. It writes the store file, and it then returns 0 for each of the
four signals. A service manager therefore reads a correct stop, and it does
not start the logger again. A second signal of the same kind still ends the
logger at once, with the code 128 plus the number of the signal. ADR 0219
in `docs/contributor/adr` records the decision.

ADR 0151 in `docs/contributor/adr` records the decision.

## Errors of the command line

The program checks the command line first. A fault there stops the program
before it reads a file. The program writes the message to the standard error and
returns 1.

| the message | condition |
|---|---|
| `Error: The program does not know the option OPTION. Run thunderbox --help to read the list of the options.` | An argument that starts with a dash is not `-h`, `--help`, `-V`, or `--version`, and no `--` stands before it. |
| `Error: The command line names a second file, FILE. The program shows one dashboard only.` | The command line names two files or more. The message names the second file. |
| `Error: The option OPTION needs a value. Run thunderbox --help to read the list of the options.` | The option `--store-file` or `--state-dir` is the last argument, or its value after `=` is empty. |
| `Error: The command line holds both --store-file and --state-dir. The first option names the whole path of the store file, so the second option would do nothing.` | The command line holds both options. |
| `Error: The command line holds the option OPTION and the file FILE. That option shows no dashboard.` | The command line holds an option of the logger, such as `--log`, and it names a file. |
| `Error: The command line holds both --log and --service-file. Each of the two options states what the program does, so give one of them.` | The command line holds two options of the logger. The message names the first two. |
| `Error: The program cannot write the text to the standard output.` | The program could not write the help text, the version, or the service file, for example because the disk is full. A closed pipe is not such a fault, and it returns 0. |

The two messages that name `thunderbox --help` name `floc --help` when floc
runs.

The command `thunderbox --colour` writes one line, and it draws no dashboard:

![The terminal holds one line: `Error: The program does not know the option --colour. Run thunderbox --help to read the list of the options.`](../../media/unknown_option.gif)

## Store file

A dashboard that reads this machine saves the samples of the data source
sysinfo to a store file. The program writes the file each 60 seconds and when
it stops, and it reads the file at the start. A restart then keeps the samples.
The page of the data source
[sysinfo](data-sources/sysinfo.md#store-file) states the rules of the file.

The program reads these variables of the environment. The first three act as the
options do. The section [Mouse](#mouse) states the variable
`THUNDERBOX_NO_MOUSE`.

| variable | what the program does |
|---|---|
| `THUNDERBOX_NO_STORE` | The value `1`, `true`, `yes`, or `on`, in uppercase or lowercase letters, acts as `--no-store`. Each other value turns nothing off. |
| `THUNDERBOX_STORE_FILE` | The program keeps the samples in this file, as `--store-file` does. |
| `THUNDERBOX_STATE_DIR` | The program keeps the samples in a file in this folder, as `--state-dir` does. |
| `XDG_STATE_HOME` | On Linux, the default folder is `thunderbox` in this folder. The program ignores a relative path. XDG is the X Desktop Group, which wrote the rules of the folders of a user on Linux. |
| `HOME` | The default folder on Linux without `XDG_STATE_HOME`, and on macOS, starts in this folder. |
| `TZ` | The variable names the time zone of a dashboard that states `clock = "local"`. The guide [Show the local time](../how-to/show-the-local-time.md) states its values. |

The program takes the place in this order:

1. `--no-store` and `THUNDERBOX_NO_STORE` turn the file off. Each wins over
   every place.
2. An option of the command line wins over each variable.
3. `THUNDERBOX_STORE_FILE` wins over `THUNDERBOX_STATE_DIR`.
4. A variable wins over the default folder.

The default folder is `$XDG_STATE_HOME/thunderbox` or
`~/.local/state/thunderbox` on Linux, and
`~/Library/Application Support/thunderbox` on macOS. An empty variable counts
as a variable that is not set.

A fault of the store file never stops the program. The status row then holds
text 4 of the section [Status row](#status-row). The program also writes one line
to the standard error when it stops. The line names the path of the store file
and the reason of the fault. The section
[Faults of the store file](data-sources/sysinfo.md#faults-of-the-store-file)
states each line. A path that names another file, such as `board.toml`, is one
such fault. The program then leaves that file as it is.

## Logger

The option `--log` runs a logger in place of a dashboard. A logger
keeps the samples of this machine in the store file while no dashboard runs.
It draws nothing, it reads no dashboard file, and it needs no terminal. The
guide
[Log this machine while no dashboard runs](../how-to/log-this-machine-while-no-dashboard-runs.md)
gives the steps. The page of the data source
[sysinfo](data-sources/sysinfo.md#logger) states each rule of the logger.

The logger reads the options and the variables of the section
[Store file](#store-file). It runs until a stop signal comes, and the section
[Stop signals](#stop-signals) states its exit code.

The logger writes one line to the standard error for each change of its
state. Each line starts with the date and the time of UTC, in the form
`2026-12-26 03:12:45 UTC`.

| the line after the time | condition |
|---|---|
| `The logger keeps the samples of this machine in FILE. It read N samples from that file.` | The logger took the store file. It writes this line at its start, and each time after a dashboard program let the file go. |
| `The logger cannot read the old store file: FAULT It moved that file to FILE.bad.` | The store file holds a fault. The section [Faults of the store file](data-sources/sysinfo.md#faults-of-the-store-file) lists the faults. |
| `Another program writes the store file. The logger waits.` | A dashboard program or a second logger holds the store file. The logger takes the file after that program stops. |
| `A dashboard program asked for the store file. The logger wrote the file, and it waits.` | A dashboard program started. The logger takes the file again after that program stops. |
| `A dashboard program asked for the store file. The logger cannot write the file: CAUSE` | The same, and the write returned an error. The dashboard program then reads the file of the last write that worked. |
| `The logger cannot write the store file: CAUSE` | A write returned an error, for example because the disk is full. The logger tries again at the next write. |
| `The logger wrote the store file again.` | A write worked after a write that returned an error. |
| `The logger cannot take the store file FILE: CAUSE` | The logger cannot make the folder or a lock file, after a start that worked. It tries again four times each second, and it writes the line one time. |
| `The logger got the signal N, and it stops.` | A stop signal came, and the last write worked. |

Each of these faults stops the logger with the code 1:

| the message | condition |
|---|---|
| `Error: The logger needs the store file. Remove the option --no-store and the variable THUNDERBOX_NO_STORE.` | The option `--no-store` or the variable `THUNDERBOX_NO_STORE` turns the store file off. |
| `Error: The program finds no folder for the store file. Give the option --store-file or the option --state-dir.` | No option and no variable names a place, and the program finds no default folder. |
| `Error: The logger cannot take the store file FILE: CAUSE` | The logger cannot make the folder or a lock file at its start. |
| `Error: The logger cannot write the store file FILE: CAUSE` | The write at the stop returned an error. |
| `Error: The logger took no sample during 60 seconds of its work, so it stops. A service manager starts it again.` | The part of the logger that takes the samples stopped. The logger writes the store file before it returns. The file of the option `--service-file` tells the service manager to start the logger again after this code. |

### Service file

A service manager is the part of a system that starts a program at a login.
The option `--service-file` writes the file that tells a service manager to
run the logger. The program writes the file to the standard output. It makes
no file and no folder, and it starts no program. The option `--install-logger`
writes the same file to its place.

| system | the file | what the file states |
|---|---|---|
| macOS | A property list for launchd, with the label `io.github.rellen.thunderbox.logger`. | `RunAtLoad` starts the logger at each login. `KeepAlive` with `SuccessfulExit` set to false starts it again after a crash, and after an exit code other than 0. `StandardErrorPath` sends its lines to `~/Library/Logs/thunderbox-logger.log`. |
| Linux | A unit file for the user manager of systemd, for the name `thunderbox-logger.service`. | `Restart=on-failure` and `RestartSec=30` start the logger again 30 seconds after a crash, and after an exit code other than 0. `WantedBy=default.target` starts it at each login, after a person turns the unit on. The journal of systemd keeps its lines. |

The file names two absolute paths, because a service manager does not read
the variables or the folder of a shell:

- **The program.** The file names the path of the program that wrote it. Write
  the file again after you move the program.
- **The store file.** The file states the option `--state-dir` with the folder
  that the section [Store file](#store-file) gives. The name of the file in
  that folder then follows the host name. The file states `--store-file` only
  when the option `--store-file` or the variable `THUNDERBOX_STORE_FILE` named
  the whole path. The program makes a relative path absolute.

On macOS, the file states no `StandardErrorPath` when the variable `HOME` is
not set.

Each of these faults writes a message and returns 1. The two messages of the
store file in the table above also apply.

| the message | condition |
|---|---|
| `Error: The program writes a service file for macOS and for Linux only.` | The program runs on another system. |
| `Error: A service file cannot hold the path PATH, because the path is not text or it holds a control character.` | A path is not UTF-8 text, or it holds a character such as a new line. |

### Install and remove

The option `--install-logger` writes the service file to its place, and it
tells the service manager to start the logger. The logger then runs at once and
at each login. The option `--remove-logger` tells the service manager to stop
the logger, and it deletes the file. It keeps the store file and the lines of
the logger.

| system | the service file | the program that the option starts |
|---|---|---|
| macOS | `~/Library/LaunchAgents/io.github.rellen.thunderbox.logger.plist` | `/bin/launchctl` |
| Linux | `thunderbox-logger.service` in the folder `systemd/user` of `$XDG_CONFIG_HOME`, or of `~/.config` when that variable is not set | the `systemctl` that the variable `PATH` gives |

These rules hold:

- **Options.** The option `--install-logger` reads the options and the variables
  of the store file as `--service-file` does. The option `--remove-logger`
  accepts `--state-dir` and `--store-file`, and they change nothing. It returns
  an error for `--no-store`, and it does not read `THUNDERBOX_NO_STORE`.
- **A second install.** The old logger writes the store file and stops. The
  logger then starts with the new service file. Install again after you move
  the program or the store file.
- **A file of another writer.** Each service file of the program holds a comment
  that names thunderbox and floc. The program changes no symbolic link, and no
  file that does not hold the comment. The next install writes over an edit of a
  file that holds the comment.
- **A dashboard that runs.** The logger starts, and it waits for the store file.
  The install does not report a fault.
- **A remove with no logger.** The program says that no logger is installed, and
  it returns 0.

A fault writes a message and returns 1. The two messages of the store file and
the messages of the section [Service file](#service-file) also apply.

| the start of the message | condition |
|---|---|
| `Error: The user root runs the program, and the logger belongs to one account.` | The user `root` runs the program, for example with `sudo`. |
| `Error: The program finds no home folder` | The variable `HOME` holds no absolute path. |
| `Error: The program FILE is a package of Nix, and its path names one release.` | The program is in `/nix/store`. The guide [Log this machine while no dashboard runs](../how-to/log-this-machine-while-no-dashboard-runs.md#start-the-logger-with-home-manager-of-nix) gives another way. |
| `Error: The program did not write FILE, so it leaves that file as it is.` | A file of another writer or a symbolic link stands at the place. |
| `Error: The option --remove-logger never touches the store file` | The command line holds `--remove-logger` and `--no-store`. |
| `Error: launchd holds no graphic session of this account` | No person is logged in at the screen of the Mac with this account, for example in a session of SSH. |
| `Error: The program cannot reach the systemd of this account` | The system holds no `systemctl`, or no systemd runs for the account. |
| `Error: The program cannot write the service file FILE: CAUSE` | The system refused the write. The old file stays. |
| `Error: The command COMMAND returned the code N. TEXT` | A command of the service manager returned an error. The message then states whether the service file stays on the disk. |
| `Error: The logger did not stop in 30 seconds.` | launchd still holds the old logger. The service file stays on the disk. |

A program below a folder that holds the file `CACHEDIR.TAG` gives a warning, and
the install continues. The folder `target` of Cargo is such a folder. The command
`cargo clean` deletes the program there, and the logger then does not start.

[ADR 0226](../../contributor/adr/0226-the-option-install-logger-gives-the-logger-to-the-service-manager.md)
records the decision.

## Errors before the terminal opens

The program reads the dashboard and makes each data source before it takes the
terminal. It then checks that its standard output is a terminal. A fault in one
of these steps stops the program. The program writes the message of the fault
to the standard error. It writes nothing to the standard output, so it sends no
control sequence to another program. A control sequence is a text that moves
the cursor of a terminal or changes a colour.

| the first line of the message | condition |
|---|---|
| `Error: The program cannot read FILE.` | The program cannot open or read the file. |
| `Error: The dashboard in FILE is not correct.` | The file is not valid TOML, or the content holds a fault. [The dashboard file](dashboard-file.md#faults-that-the-program-rejects) lists each fault. |
| `Error: The program cannot make the data sources of the dashboard.` | A `[source.NAME]` table names a kind that this build does not hold. A table that holds an option which its data source rejects gives this error as well. |
| `Error: The program draws a dashboard only on a terminal. The standard output of the program is not a terminal.` | The standard output is a file or a pipe, for example after `thunderbox > out.txt`. The program returns 1 and writes nothing to the standard output. |
| `Error: The program cannot start the terminal.` | The program found a terminal, and the terminal refused the start. The program returns the terminal to its first state, and it then returns 1. |

The lines after the words `Caused by:` state the reason.

A person who sends the standard output to a file sees this message on the
terminal. The error output still reaches the terminal, and the program draws no
dashboard:

![The terminal holds one line: `Error: The program draws a dashboard only on a terminal. The standard output of the program is not a terminal.` The program draws no dashboard.](../../media/not_a_terminal.gif)

## The keys

The program reads a key when a person presses it. Two parts of the code bind the
keys. The program binds most keys itself. The crate `thunderbox-dashboard` binds
the keys of the second table, and it uses them inside the dashboard. It also
takes every key while the menu of the groups is open.

### The keys that the program binds

| key | what the key does |
|---|---|
| `q` | Show the dialog that asks whether to stop the program. The section [Dialog that confirms the stop](#dialog-that-confirms-the-stop) states its keys. |
| `Esc` | Show the dialog that asks whether to stop the program. On the full screen, show every panel again, and keep the program open. |
| `Ctrl+C` | Stop the program at once. No dialog opens. |
| `r` | Run the queries again. The key stops a set of queries that still runs, and it starts a new set at once. |
| `Left` | Move the time range back by half of its width. |
| `Right` | Move the time range forward by half of its width. |
| `-` | Make the time range wider, to the next step. The section [Rules of the keys of the time range](#rules-of-the-keys-of-the-time-range) states the steps. |
| `+`, `=` | Make the time range narrower, to the step before. Many keyboards send `=` for the key of `+` when you do not hold the shift key. |
| `0` | Return to the time range that the dashboard states. |
| `f` | Hold a time range that follows the clock behind the present moment. On a held time range, the key makes the time range follow the clock behind. On a live time range, the key does nothing. |
| `v` | Select the next variable of the dashboard. |
| `]` | Take the choice that follows, on the variable that you selected. |
| `[` | Take the choice before it, on the variable that you selected. |
| `Enter`, `Space` | Collapse or expand the row panel that you selected. On a time series panel that states `group_by`, the key `Enter` reaches the crate `thunderbox-dashboard`, and that crate opens the menu of the groups. |
| `z` | Show the selected panel alone, on the whole area of the panels. On the full screen, show every panel again. |
| `Tab`, `Shift+Tab` on the full screen | Show the next panel, or the panel before, on the whole area. |

The full screen is the state in which one panel fills the whole area of the
panels. The section [Rules of the keys of the full screen](#rules-of-the-keys-of-the-full-screen)
states its rules.

The crate `thunderbox-dashboard` holds the rule of each key of this table from
`Left` to `Shift+Tab`. It also holds the rule of `Esc` on the full screen. The
functions `full_screen_key`, `time_key`, `variable_key`, and `row_key` hold
those rules. The program reads `Ctrl+C` first. While the dialog shows, the
dialog takes each other key. The program then keeps `q` and `r`. It passes each
other key to `full_screen_key`. A key that this function does not take opens
the dialog when the key is `Esc`. The program passes each other key to
`time_key`, `variable_key`, and `row_key`, in that order. A key that no
function takes then reaches the type `DashboardView`. The menu of the groups
is the one exception. While it is open, the program passes each key to
`DashboardView` right after the dialog, and it acts on none of them. The page [The crates](crates.md) lists
these items.

### The keys that the crate thunderbox-dashboard binds

The type `DashboardView` of the crate `thunderbox-dashboard` uses these keys:

| key | what the key does |
|---|---|
| `Tab` | Select the next panel. The selection skips each panel that a collapsed row panel hides. |
| `Shift+Tab` | Select the panel before. This key also skips each hidden panel. |
| `m` | Change the marker of the dashboard, which is the glyph that a chart draws a point with. The key selects braille, octant, half block, block, line, and heavy line, in that order. Braille then follows heavy line. The program starts with the marker that the field `marker` of the dashboard file states, or with braille. A time series panel that states its own `marker` keeps it. A stacked chart draws with braille while the key selects line or heavy line. |
| `Enter` | Open the menu of the groups of the selected panel, when that panel states `group_by`. On the full screen, open the menu of the panel on the screen. The section [Menu of the groups](#menu-of-the-groups) states its keys. |
| `,`, `<` | Put the rows of the selected table panel or top panel in order by the sortable column at the left of the column that gives the order now. On the full screen, act on the panel on the screen. The section [Rules of the keys of the sort](#rules-of-the-keys-of-the-sort) states the rules. |
| `.`, `>` | Put the rows of the selected table panel or top panel in order by the sortable column at the right of the column that gives the order now. On the full screen, act on the panel on the screen. |
| `i`, `I` | Put the rows of the selected table panel or top panel in the reverse order of the column that gives the order. Press the key again for the order of the column. On the full screen, act on the panel on the screen. |
| `PgUp` | Move the rows of the selected table panel or top panel up by one page. On the full screen, act on the panel on the screen. The section [Rules of the keys of the page](#rules-of-the-keys-of-the-page) states the rules. |
| `PgDn` | Move the rows of the selected table panel or top panel down by one page. On the full screen, act on the panel on the screen. |
| `Home` | Show the first rows of the selected table panel or top panel. On the full screen, act on the panel on the screen. |
| `End` | Show the last rows of the selected table panel or top panel. On the full screen, act on the panel on the screen. |

The border of the selected panel is cyan. The guide
[Change the glyph of a chart](../how-to/change-the-glyph-of-a-chart.md)
describes each glyph.

On the full screen, the program passes `Tab` and `Shift+Tab` to
`full_screen_key` first, and that function takes them. The type
`DashboardView` therefore reads neither key on the full screen.

### Rules of the keys of the sort

- The keys act only on a table panel or a top panel. With any other panel
  selected, the keys do nothing.
- The keys `<` and `>` need the shift key on most keyboards. They do what the
  keys `,` and `.` do.
- A column of numbers puts its largest number first, and a time column puts
  its newest time first. A column of text puts its text in the order from A
  to Z.
- The key `i` reverses the order of the column that gives the order. A column
  of numbers then puts its smallest number first. A time column puts its
  oldest time first, and a column of text puts its text from Z to A. A row with no value still
  comes last. The arrow beside the header points the other way.
- A new column of the sort starts in its own direction again. On a table
  panel in the order of the data, the key `i` does nothing.
- A reversed order lifts no row of the lazy order.
  [Lift of the lazy order](panels/top.md#lift-of-the-lazy-order) states the
  lift.
- On a top panel, the key `.` on the last sortable column selects the first,
  and the key `,` on the first selects the last. A table panel also holds the
  order of the data. The key reaches that order after the last sortable column
  and before the first.
- The field `sortable` of a panel names the columns that the keys select. The
  field `sortable = []` turns the keys off for that panel.
- The program keeps the order of each panel in memory. The keys `0` and `r`
  keep it, and the program never writes it to the dashboard file.
- A key that selects the column `lazy` of the processes in a top panel also
  moves each busy process up to the top. The section
  [Lift of the lazy order](panels/top.md#lift-of-the-lazy-order) states the
  rule.
- The pages [Table panel](panels/table.md#keys-of-the-sort) and
  [Top panel](panels/top.md#keys-of-the-sort) state the order of each kind of
  column, and the arrow beside the header.

### Rules of the keys of the page

- The keys act only on a table panel or a top panel. With any other panel
  selected, the keys do nothing.
- One page is the number of rows that the panel shows. `PgDn` moves the view
  down by that number, and `PgUp` moves it up. The view stops at the first
  row and at the last row.
- `Home` shows the first rows, and `End` shows the last rows. A table panel in
  the order of the data shows its oldest rows first, so `End` shows its
  newest rows.
- The arrow keys still move the time range. They do not move the rows.
- The status row adds no hint for these keys. The help text names them.
- The page of the panel states the place of the view after each new answer:
  [Table panel](panels/table.md#rows-that-do-not-fit) and
  [Top panel](panels/top.md#rows-that-do-not-fit).

[ADR 0194](../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md) records the rules.

### Rules of the keys of the time range

- A time range has one of three modes. A live range ends at the present
  moment. A held range has a fixed moment at each end, so its window stands
  still. A following range follows the clock, and it ends before the present
  moment, so its window moves on with the clock.
- A move back from a live range holds the window. A move from a held range
  keeps it held. A move from a following range keeps that mode.
- A move forward that reaches the present moment returns a live range of the
  same width. That range follows the clock again.
- The key `f` makes a held range follow the clock behind. It holds a following
  range. It does nothing on a live range, because a live range already follows
  the clock.
- The keys `-` and `+` move the width along a list of steps. The default
  steps are 1m, 2m, 5m, 10m, 15m, 20m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d, 2d,
  3d, 5d, and 7d. The key `-` goes to the next wider step, and the key `+`
  goes to the next narrower step. The key `=` does what the key `+` does.
- A width between two steps goes to the next step in the direction of the key.
  From 3 minutes, the key `-` goes to 5 minutes, and the key `+` goes to 2
  minutes.
- At the widest step and after it, the key `-` doubles the width. At the
  narrowest step and before it, the key `+` halves the width. From 7 days, the
  key `-` goes to 14 days. From 14 days, the key `+` goes to 7 days, because
  7 days is a step.
- The field `range_steps` of the dashboard file chooses the steps. The page
  [The dashboard file](dashboard-file.md#field-range_steps) states its values,
  and the page [Time ranges](time-ranges.md#steps-of-the-width) states the
  steps of each value.
- The keys `-` and `+` keep the mode of the range.
- The keys `-` and `+` hold the later end of the time range still. They move
  the earlier end.
- The keys `-` and `+` keep the width between 1 second and 3650 days. The page
  [Time ranges](time-ranges.md#limits-of-the-width) states these limits.
- A key that asks for the time range that the dashboard already shows does
  nothing. The key `Right` on a live time range is an example.
- A key that would carry an end past the largest or the smallest count of
  milliseconds leaves the time range as it was. It does nothing, in the same
  way.
- A key that changes the time range returns every panel to `loading…`. It also
  starts a new set of queries.

### Rules of the keys of a variable

- The key `v` does nothing on a dashboard that declares one variable or no
  variable.
- The key `]` takes the first choice after the last choice. The key `[` takes
  the last choice before the first choice.
- A key that changes a value returns every panel to `loading…`. It also starts
  a new set of queries.
- The key `v` changes no value, so it asks a data source for nothing.

The page [Variables](variables.md) states the fields of a variable.

### Rules of the keys of a row panel

- The keys `Enter` and `Space` act only while the selected panel is a row
  panel.
- A key that makes a panel appear starts a new set of queries. A key that only
  hides panels starts no set of queries.

The page [The row panel](panels/row.md) states the rules of a row panel.

### Rules of the keys of the full screen

- The key `z` does nothing for a row panel, because a row panel shows no data.
  It also does nothing for a panel that a collapsed row panel hides.
- On the full screen, `Tab` and `Shift+Tab` skip each row panel and each
  hidden panel. The selection follows the panel on the screen. A dashboard
  that holds one panel that can fill the area keeps that panel.
- On the full screen, the program asks a data source about the panel on the
  screen alone. That panel asks for the points of the whole width.
- A key that shows a wider panel starts a new set of queries at once. The
  panel draws the answer that it holds until the new answer arrives. A key
  that shows a panel of the whole width of the grid starts no set of queries.
- Each other panel keeps its answer. The key `Esc` or `z` therefore shows every
  panel with its answer at once, and it starts a new set of queries.
- Each other key keeps its work on the full screen: the keys of the time range,
  `r`, `m`, and the keys of a variable. A new time range or a new value returns
  every panel to `loading…`, as in the dashboard.
- The title bar, the row of the variables, and the status row keep their rows.
  The panel takes exactly the lines and the columns that the panels of the
  dashboard take.
- The panel on the full screen writes each time of day on the clock of the
  dashboard. The title bar and the status row use the same clock.
- The key works on a terminal that is too small for the dashboard. Press `Tab`
  to select a panel that the terminal cannot hold, and then press `z`.

[ADR 0139](../../contributor/adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)
records the rules.

### Menu of the groups

A time series panel that states `group_by` draws one group of its series at a
time. The page [Time series panel](panels/timeseries.md#field-group_by) states
the field. Select such a panel with `Tab`. Then press `Enter`, and a menu of
the groups opens over the panel:

```
╭───────╮
│ all   │
│ eth0  │
│ tun0  │
│ wlan0 │
╰───────╯
```

| key | what the key does in the menu |
|---|---|
| up arrow | Move the cursor to the group above. The cursor stops at the first group. |
| down arrow | Move the cursor to the group below. The cursor stops at the last group. |
| `Enter` | Show the group under the cursor, and close the menu. |
| `Esc` | Close the menu. The panel keeps its group. |
| `Ctrl+C` | Stop the program. |
| each other key | The key does nothing. |

The menu follows these rules:

- The menu stands over the panel, one cell to the right of and one line below
  the top left corner of the panel. The title of the panel therefore stays in
  view. The menu moves left and up to stay inside the area of the panels.
- The border of the menu is cyan, as the border of the selected panel is. The
  line of the cursor is reversed.
- The cursor starts on the group that the panel shows. A list that is longer
  than the area shows the lines round the cursor.
- The queries still run while the menu is open, and the list follows each new
  answer.
- The status row lists the keys of the menu while the menu is open.
- The key `Space` does not open the menu.

[ADR 0169](../../contributor/adr/0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
records the rules.

### Dialog that confirms the stop

The key `q` opens a dialog in the middle of the area of the panels. In the
dashboard, the key `Esc` opens it as well. The dialog asks whether to stop the
program:

```
╭─────────────────────────────────╮
│ Do you want to quit thunderbox? │
│ Press y to quit, or n to stay.  │
╰─────────────────────────────────╯
```

![A terminal of 80 columns holds a dashboard of four panels, and the status row starts with `q/esc quit`. The key q opens the dialog in the middle of the panels, and the key n closes it. The key q then opens the dialog again, and the key y stops the program.](../../media/confirm_quit.gif)

In the picture, the charts behind the dialog still move, because the queries
still run. After the key `n`, the panel `load now` keeps the selection.

| key | what the key does in the dialog |
|---|---|
| `y`, `Enter`, `q` | Stop the program. The program returns the code 0. |
| `n`, `Esc` | Close the dialog. The dashboard stays as it was. |
| `Ctrl+C` | Stop the program. |
| each other key | The key does nothing. |

The dialog follows these rules:

- The dialog stands over the panels. Its border is cyan, as the border of the
  selected panel is. The title bar and the status row keep their rows.
- The queries still run while the dialog shows. Each panel behind the dialog
  draws each new answer.
- The keys `n` and `Esc` keep the selection, the full screen, the time range,
  the marker, and the value of each variable.
- The key `Ctrl+C` stops the program at once in every state, and it opens no
  dialog. A stop signal also asks nothing.
- The dialog takes 35 by 4 cells. An area of the panels that is narrower than
  35 cells or lower than 4 rows cannot hold it. The status row then shows the
  question in place of its other texts, as in
  `Do you want to quit thunderbox? Press y to quit, or n to stay.`
  floc asks `Do you want to quit floc?`, and its short form is
  `Quit floc? y quit  n stay`.
- The row writes the short form `Quit thunderbox? y quit  n stay` when the
  complete text does not fit. The keys stay the same. A terminal of less than 31
  columns cuts the end of the short form.
- A terminal of fewer than 4 lines holds no status row, because the panels take
  their 3 lines first. For a dashboard that declares a variable, the limit is 5
  lines. The question then takes the last line of the terminal, over the panels.

[ADR 0156](../../contributor/adr/0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md) records the rules.

## Mouse

The program captures the mouse while it shows a dashboard. The terminal then
sends each click, each drag, and each step of the wheel to the program:

| action | what the program does |
|---|---|
| A click with the left button on a panel | Select that panel, as `Tab` does. |
| A step of the wheel over a table panel or a top panel | Move the rows of that panel by 3 rows. The panel need not be the selected panel, and the step does not select it. |
| A click on the button `▲` or `▼` of a scroll bar | Select the panel, and move its rows by one row. |
| A click on the track of a scroll bar, above or below the thumb | Select the panel, and move its rows by one page. |
| A drag of the thumb of a scroll bar | Select the panel, and move its rows with the pointer. |

The program follows these rules:

- A step of the wheel over any other panel does nothing. A click outside every
  panel does nothing.
- A move of the pointer with no button down does nothing, and the program
  draws no new frame for it. The terminal sends no such move, because the
  program does not ask for it.
- On the full screen, the mouse acts on the panel on the screen.
- While the dialog that confirms the stop shows, the mouse does nothing.
- While the menu of the groups is open, the mouse does nothing.
- The pages [Table panel](panels/table.md#rows-that-do-not-fit) and
  [Top panel](panels/top.md#rows-that-do-not-fit) state the scroll bar and
  the counts of the rows above and below the view.

The capture takes the mouse from the terminal, so a drag no longer selects
text. Many terminals still select text while you hold a key, such as the
shift key. The manual of the terminal names that key. The
option `--no-mouse` turns the capture off, and so does this variable of the
environment:

| variable | what the program does |
|---|---|
| `THUNDERBOX_NO_MOUSE` | The value `1`, `true`, `yes`, or `on`, in uppercase or lowercase letters, acts as `--no-mouse`. Each other value turns nothing off. |

The program ends the capture before it stops. It also ends the capture after
a stop signal and after a panic, so the terminal gets the mouse again. A
panic is a fault of the program that stops it at once.

[ADR 0194](../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md) records the rules.

## Parts of the screen

The program divides the terminal into four parts, from the top to the bottom:

1. The title bar takes the first line. The program draws it for each
   dashboard, except on a short terminal. The section "Title bar" states when
   the bar leaves.
2. The row of the variables takes one line. The program draws this row only
   for a dashboard that declares a variable.
3. The panels take every other line. The program asks for 3 lines or more for
   this part. On the full screen, one panel takes this whole part.
4. The status row takes the last line. A terminal of fewer than 4 lines holds
   no status row, because the panels take their 3 lines first. For a
   dashboard that declares a variable, the limit is 5 lines.

## Title bar

The title bar holds up to five texts. Four texts stand at the left, in the order
of the table below. The time now stands at the right end of the row. A dashboard
that draws no line puts two spaces between two texts. The field
`title_bar_line` of the dashboard file selects a line that goes through the row.
[The dashboard file](dashboard-file.md#field-title_bar_line) states the forms.
Text 4 shows only for a dashboard that declares a data source of the kind
`sysinfo`.

| order | text | example |
|---|---|---|
| 1 | The `title` of the dashboard. The text is bold, as the title of a panel is. | `thunderbox` |
| 2 | The time range that the panels show. | `now-2m to now` |
| 3 | The refresh rate in milliseconds. A dashboard that states no `refresh` gets the text `no refresh`. | `refresh 1000 ms` |
| 4 | The load average of the machine for 1, 5, and 15 minutes, with two decimal places. | `load 1.52 1.34 1.20` |
| right end | The time now, on the clock of the dashboard. The default clock is Coordinated Universal Time (UTC). The text changes once each second. | `14:03:22 UTC` |

This row is an example at a width of 110 cells, for a dashboard that reads test
data alone:

```
thunderbox  now-2m to now  refresh 1000 ms                                                        14:03:22 UTC
```

This row is an example at a width of 100 cells, for a dashboard that declares a
data source of the kind `sysinfo`. The numbers are invented:

```
thunderbox  now-2m to now  refresh 1000 ms  load 1.52 1.34 1.20                         14:03:22 UTC
```

This row is an example at a width of 110 cells, for a dashboard that reads test
data alone and states `title_padding = "corners"`. The row takes the form
`"corners"`, because the dashboard states no field `title_bar_line`. The built-in
dashboard of thunderbox draws this form:

```
─╮thunderbox╭─╮now-2m to now╭─╮refresh 1000 ms╭────────────────────────────────────────────────╮14:03:22 UTC╭─
```

The load average describes the machine that the program runs on. A dashboard
that reads test data alone or Prometheus alone does not show it. The program
reads the numbers at most one time each second. A number that the machine does
not give shows the symbol `—`. A system that gives no load average shows the
symbol `—` for each of the three numbers. A system that the crate `sysinfo`
does not support is such a system. The program reads no list of the processes
of the machine for these numbers. The data source `sysinfo` also keeps the
three numbers as the series `load.1m`, `load.5m`, and `load.15m`. The guide
[Chart the load average of this machine](../how-to/chart-the-load-average-of-this-machine.md)
draws them. [ADR 0122](../../contributor/adr/0122-the-title-bar-shows-the-load-average-and-the-usage-of-the-program-for-a-dashboard-that-reads-this-machine.md)
records the rule.

The title bar does not show the share of the processor or the memory of the
program. The status row shows the two, and the section
[Footprint of the program](#footprint-of-the-program) states the rule.

The field `clock` of the dashboard file selects the clock of the title bar.
[The dashboard file](dashboard-file.md#field-clock) states the two values. A
dashboard that states `clock = "local"` shows the local time of the machine.
The text of the time now then ends with the offset from UTC at this moment. The
text `01:03:22 +11:00` is an example. This row is an example at a width of 110
cells, for such a dashboard:

```
thunderbox  now-2m to now  refresh 1000 ms                                                     01:03:22 +11:00
```

The text of the time range follows the mode of the range:

- A live range writes the two ends as a dashboard file writes them. The earlier
  end comes first. The text `now-2m to now` is an example.
- A range that follows the clock behind writes each end in the unit of its
  width. The unit is the largest of `d`, `h`, `m`, and `s` in which the width
  is a whole count of 2 or more. A width that has no such unit takes `s`. A
  window of 4 minutes writes `now-6m to now-2m`, and a window of 90 seconds
  writes `now-360s to now-270s`. A count that ends in one half rounds to the
  even count. The text does not change while the range stands. [ADR 0147](../../contributor/adr/0147-the-range-of-a-window-that-follows-the-clock-behind-reads-in-the-unit-of-its-width.md)
  records the rule.
- A held range writes the two moments on the clock, and it ends with the
  letters `UTC`. The text `14:00:00 to 14:02:00 UTC` is an example. A window of
  one day or more writes each moment as `MM-DD HH:MM`.
- A range with one fixed end and one live end writes the fixed end on the clock,
  with the letters `UTC`. It writes the live end as a dashboard file writes it.
  The text `14:00:00 UTC to now` is an example.
- A dashboard that states `clock = "local"` writes each such moment in local
  time, and it writes the offset from UTC in place of the letters `UTC`. The
  texts `01:00:00 to 01:02:00 +11:00` and `01:00:00 +11:00 to now` are
  examples.
- The offset belongs to each moment. A held range can start before a change of
  the offset and end after it. Each moment then writes its own offset, as in
  `02:30:00 +11:00 to 02:30:00 +10:00`.

Each key that moves or scales the range changes this text at once.
[Time ranges](time-ranges.md) states the modes.

### Rules of the width of the title bar

- The texts leave while the row is wider than the terminal. The load average
  leaves first. The title leaves second. The refresh rate leaves third. The time
  range leaves fourth.
- A row that draws a line needs more cells than a row that draws none. A text
  therefore leaves at a larger width. The order of the texts stays the same.
- The program measures the width in cells. A title of wide characters takes two
  cells for each character.
- The time now leaves last. The row is empty on a terminal that is less than
  12 cells wide. A terminal that is too narrow for the time now with its line
  shows the time now with no line.
- The time now of a dashboard that states `clock = "local"` holds 15 cells,
  which is 3 cells more. Each other text of such a row therefore leaves at a
  width that is 3 cells larger. The row is empty on a terminal that is less
  than 15 cells wide.
- The program never cuts a text in the middle.

### Rules of the height of the title bar

- The title bar has the lowest rank of the rows. It takes the first line only
  when the terminal is tall enough. The terminal needs one line for the bar,
  one line for each other row, and 3 lines for the panels.
- The bar also leaves when its line would make the renderer drop a panel that
  it draws without the bar. The panels then keep that line.
- A terminal that is too small for the bar therefore draws the screen that the
  program drew before the bar existed.

[ADR 0119](../../contributor/adr/0119-the-program-draws-a-title-bar-in-the-first-row.md)
records the decision.

## Row of the variables

The row writes the label of each variable, and then the value that the variable
holds. It puts two spaces between two variables. It puts the selected variable
between two square brackets. A variable that holds no value shows `no choice`.

The label is the `label` field of the variable. A variable that states no label
shows its name.

The row then adds four spaces and the key hint `v next variable  [] value`. It
adds the hint only while the whole row fits the width of the terminal. This
example shows two variables and the hint:

```
[job: web]  region: eu    v next variable  [] value
```

## Status row

The status row writes one text for each fact, in the order of the table below.
It puts four spaces between two texts. The list of the keys comes last of these
texts. For a dashboard that reads this machine, the footprint of the program
stands at the right end of the row. The section
[Footprint of the program](#footprint-of-the-program) states the rule.

| order | text | condition |
|---|---|---|
| 1 | `1 panel holds an error.` or `N panels hold an error.` | One panel or more holds an error. |
| 2 | `The terminal is too small for 1 panel.` or `The terminal is too small for N panels.` | The renderer drops one panel or more. The count holds no panel that a collapsed row panel hides. On the full screen, the count holds the panel of the full screen alone. The row then writes the first text only when the area of the panels is too small for that panel. |
| 3 | `The variable "NAME" has no choice.` and the reason | The data source of a variable did not return the choices. The row names the first such variable. |
| 4 | `Another program writes the store file, so this program saves no samples.`, `The program cannot write the store file, so it saves no samples.`, `The program finds no folder for the store file, so it saves no samples.`, `The store path does not name a store file, so the program saves no samples.`, `The program cannot read the store file, so it saves no samples.`, `The program cannot move the old store file, so it saves no samples.`, `The program cannot read the old store file, so it starts with no saved samples.`, or `The last write of the store file returned an error.` The row writes a short form, such as `No samples saved: file in use.`, when the sentence does not fit. | The dashboard reads this machine, and the store file of the data source sysinfo holds a fault. The section [Faults of the store file](data-sources/sysinfo.md#faults-of-the-store-file) states each condition and each short form. |
| 5 | `The dashboard waits for an answer.` | A set of queries has waited for 1 second or more. |
| 6 | `The panels hold START to END UTC. Press f to follow the clock behind, or 0 to return.` or `The panels show WIDTH that ended DISTANCE ago. Press f to hold, or 0 to return.` | The window ends before the present moment. A held range gets the first text, and a following range gets the second text. The text `The panels hold 14:00:00 to 14:02:00 UTC. Press f to follow the clock behind, or 0 to return.` is an example of the first, and `The panels show 5 minutes that ended 1 hour ago. Press f to hold, or 0 to return.` is an example of the second. The row writes the short form `Held 14:00:00 to 14:02:00. f follows, 0 returns.` of the first text, and the short form `f holds, 0 returns.` of the last sentence of the second text, when the complete text does not fit. A dashboard that states `clock = "local"` writes the first text in local time, with the offset from UTC in place of the letters `UTC`. The section [Held window on a local clock](#held-window-on-a-local-clock) states both forms. |
| 7 | `The numbers are N seconds old.` | The answers on the screen come from a set of queries that started 5 seconds ago or more. |
| 8 | `q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range`, `esc back  q quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range`, or `arrows move  enter choose  esc close` | The row always writes a list of the keys. The full screen gets the second list, and the dashboard gets the first. While the menu of the groups is open, the row gets the third list. |

The renderer is the part of thunderbox that draws the panels. It drops a panel
that is under 3 cells wide or under 3 cells high. It also drops a row panel that
takes no line. This documentation calls each such panel a panel that the
renderer drops. Text 2 counts it.

Text 6 holds two forms, and the row writes one of them. A time range that holds
a fixed moment at each end is a held range. The row writes START and END as
times of day. It writes each as `MM-DD HH:MM` when the window is one day wide or
wider. The sentence of a held range stays the same on each refresh.

The form of a following range writes each length of time in one unit. The unit
is seconds, minutes, hours, or days. The row selects the unit from the length,
and it rounds the count to a whole number.

While the dialog that confirms the stop shows, the row keeps these texts. On a
terminal that is too small for the dialog, the row shows the question of the
dialog in place of every text. The section
[Dialog that confirms the stop](#dialog-that-confirms-the-stop) states the
rule.

### Rules of the width of the status row

- The row drops the last text while the row is wider than the terminal. It
  never drops the first text.
- The list of the keys holds 79 characters, so it fits a terminal of 80
  columns.
- The sentence of a window in the past names the keys `f` and `0` already. The
  row therefore keeps no list of the keys beside that sentence when the row is
  too narrow for both.
- The row draws the short form of a held sentence, `Held 14:00:00 to 14:02:00.
  f follows, 0 returns.`, only when the complete sentence does not fit. It
  adds no hint after the short form.
- The row draws the short hint `f holds, 0 returns.` of a following sentence
  only when the complete sentence does not fit.
- For a dashboard that holds a row panel, the row adds the hint `enter fold`
  after the list of the keys. Two spaces stand before the hint.
- The row adds the hint `enter fold` only while the row ends with the list of
  the keys. The longer row must also fit. The list and the hint need 91
  columns.
- The row adds the hint `enter group` while the selected panel states
  `group_by`. The hint follows the list of the keys, and the hint
  `enter fold` when that hint shows. Two spaces stand before the hint. The longer row must
  also fit. The list and the hint need 92 columns. The list and the hints
  `enter fold` and `enter group` need 104 columns.
- The row adds the hint `z full screen` after the list of the keys, and after
  the hints `enter fold`, `enter group`, and `,.i sort` when they show. Two spaces stand
  before the hint. The longer row must also fit. The list and the hint need 94
  columns. The list and the hints `enter fold` and `z full screen` need 106
  columns. With the hint `enter group` as well, they need 119 columns.
- The row adds the hint `,.i sort` while the selected panel is a table panel or
  a top panel that takes the keys of the sort. The hint follows the list of
  the keys, and the hint `enter fold` when that hint shows. Two spaces stand
  before the hint. The longer row must also fit. The list and the hint need 89
  columns. The list and the hints `enter fold` and `,.i sort` need 101
  columns. The list and the hints `,.i sort` and `z full screen` need 104
  columns, and with the hint `enter fold` as well, they need 116 columns. A
  panel that states `group_by` is a time series panel, so the hints
  `enter group` and `,.i sort` never show together.
- The hints `enter fold`, `enter group`, and `z full screen` are each longer
  than the hint before it. A row that is too narrow for one of them is
  therefore too narrow for each later one. The hint `,.i sort` is shorter than
  the hint `enter fold`. A row of 89 or 90 columns can therefore show
  `,.i sort` without `enter fold`.
- On the full screen, the row adds neither `enter fold` nor `z full screen`.
  The list of the keys starts with `esc back`, and it holds 85 characters. A
  terminal of 80 columns therefore cuts the end of that list when the list is
  the only text of the row. Beside a sentence, the list gives way as a whole,
  as the list of the dashboard does. A panel on the full screen that states
  `group_by` adds the hint `enter group` after that list. The two need 98
  columns. A table panel or a top panel on the full screen adds the hint
  `,.i sort` after that list, and the two need 95 columns.
- While the menu of the groups is open, the row adds no hint.
- The row adds no hint for the keys `PgUp`, `PgDn`, `Home`, and `End`, and
  no hint for the mouse. The help text names them. A hint such as
  `pgup pgdn rows` and the list of the keys need 95 columns together, and a
  terminal of 80 columns does not hold them.

### Held window on a local clock

A dashboard that states `clock = "local"` writes text 6 of a held range in the
local time of the machine. The offset from UTC stands in place of the letters
`UTC`:

```
The panels hold 01:00:00 to 01:02:00 +11:00. Press f to follow the clock behind, or 0 to return.
```

- The short form of a local clock also holds the offset, as in
  `Held 01:00:00 to 01:02:00 +11:00. f follows, 0 returns.` The short form of
  UTC names no clock. Each form therefore shows a reader which clock it
  holds.
- The complete sentence of a local clock holds 96 characters, and the short
  form holds 55 characters. Each one is wider than the form of UTC, which holds
  93 characters and 48 characters.
- The rules of the width stay the same. The row draws the short form only when
  the complete sentence does not fit. It drops the short form when that form
  does not fit beside an earlier text.
- A held range can start before a change of the offset and end after it. Each
  moment then writes its own offset, as in
  `Held 02:30:00 +11:00 to 02:30:00 +10:00. f follows, 0 returns.`
- The sentence of a following range holds no time of day, so it is the same on
  each clock.
- The hints of the keys and the footprint follow the rules of this page on a
  local clock too. Beside the complete local sentence, the whole footprint
  needs 139 columns, and the short form of the footprint needs 117 columns.
  On the full screen, the complete local sentence and the list of the keys
  need 185 columns.

### Footprint of the program

The footprint of the program is the share of the processor and the memory that
the program itself takes. The status row shows the footprint at its right end,
for a dashboard that declares a data source of the kind `sysinfo`. This row is
an example at a width of 140 cells. The numbers are invented:

```
q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range  z full screen     thunderbox footprint: cpu  17%  mem  32Mi
```

This row is the same example at a width of 115 cells. The row holds the short
form, because the whole footprint does not fit:

```
q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range  z full screen  cpu  17%  mem  32Mi
```

This row is the same example on the full screen, at a width of 140 cells:

```
esc back  q quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range              thunderbox footprint: cpu  17%  mem  32Mi
```

The footprint holds three parts, in the order of this table:

| order | part | example |
|---|---|---|
| 1 | The label. It names the program that runs, and it does not name the title of the dashboard. floc writes `floc footprint:`. | `thunderbox footprint:` |
| 2 | The share of the processor that the program itself uses, as a whole number of at most three digits. A value of 100 is one whole core, so the value can pass 100. The value takes 4 cells, with spaces at its left. | `cpu  17%` |
| 3 | The memory that the program itself holds, in bytes on the IEC scale in the short form, as a whole number of at most three digits. The value takes 5 cells, with spaces at its left. | `mem  32Mi` |

The memory includes the store of samples of the data source sysinfo. The
built-in dashboard of floc keeps 24 hours of samples, so the memory grows over the
first day after a start with no store file. A full day of 59 series takes
about 78 MiB of store. A start with a store file of a full day fills the store
at once.
[The data source sysinfo](data-sources/sysinfo.md#memory-of-the-store) states
the sizes. The value `mem  32Mi` of the example is the memory of a short run.
One machine of 10 cores showed `mem  90Mi` and more after a start with a store
file of a full day.

The footprint follows these rules:

- One space stands after the label, and two spaces stand between the two
  values.
- Each value is a whole number of at most three digits, as the rule
  `legend_decimals = 0` writes a legend value. A share above 999 percent shows
  as `999%`, and a share below one half of one percent shows as `0%`. A memory
  that rounds to 1000 takes the next letter, so `999.6Mi` shows as `1Gi`.
- Each value keeps its cells at each refresh. The share takes 4 cells, and the
  memory takes 5 cells. The text `cpu   0%  mem 321Mi` is an example. The
  footprint therefore never moves, and the text at its left never moves. A
  value that stays alone keeps its cells, and the symbol `—` takes them too.
- The footprint ends at the last cell of the row. Two spaces or more stand
  between the texts of the status row and the footprint.
- The texts of the status row take their room first. The row writes them in the
  form that it writes with no footprint, for the same width.
- The row shows the footprint only when it holds those texts, two spaces, and
  the whole footprint.
- The row never cuts the footprint. It shows one of three results, and it
  tries them in this order:
  1. The whole footprint, when the row holds the other texts, two spaces, and
     the whole footprint.
  2. The short form, when the row holds the other texts, two spaces, and the
     short form. The short form is the footprint with no label.
  3. No footprint, when the row holds neither form.
- The short form of the example is `cpu  17%  mem  32Mi`. It takes 19 columns.
  It ends at the last cell of the row, and it takes the style of the row.
- The footprint of the example takes 41 columns. The hints of the keys take
  their room before the footprint. The list of the keys, the hint
  `z full screen`, and the short form need 115 columns. With the whole
  footprint, they need 137 columns. With the hint `enter fold` as well, they
  need 127 columns and 149 columns. On the full screen, they need 106 columns
  and 128 columns.
- The footprint of floc takes 35 columns, because its label is 6 cells
  shorter. Each width of the whole footprint above is then 6 columns smaller.
  The short form is the same for both programs.
- The program measures the width in cells. A wide character takes two cells.
- A dashboard that reads test data alone or Prometheus alone shows no
  footprint. The status row of such a dashboard is the row with no footprint,
  cell for cell.
- The program reads the numbers at most one time each second. A number that
  the machine does not give shows the symbol `—`.
- The footprint takes the style of the status row.
- The status row stays on a short terminal, so the footprint also stays when
  the title bar leaves.

[ADR 0127](../../contributor/adr/0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md)
records the rule. [ADR 0133](../../contributor/adr/0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md)
records the short form. [ADR 0139](../../contributor/adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)
records the hint `z full screen` and the list of the full screen.
[ADR 0156](../../contributor/adr/0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md) records the hint `q/esc quit` and the widths of this section.

## Pages that give the reason

- [Panels that the terminal cannot hold](../explanation/panels-that-the-terminal-cannot-hold.md)
  explains the panel that the renderer drops.
- [The time range and the window](../explanation/the-time-range-and-the-window.md)
  explains the text that names a window.
- [Architecture decision record 0035](../../contributor/adr/0035-the-program-binds-each-key-of-the-time-range.md)
  states why the program binds each key of the time range.
- [Architecture decision record 0043](../../contributor/adr/0043-the-program-binds-each-key-of-a-variable.md)
  states why the program binds each key of a variable.
- [Architecture decision record 0054](../../contributor/adr/0054-the-program-binds-enter-and-space.md)
  states why the program binds `Enter` and `Space`.
- [Architecture decision record 0139](../../contributor/adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)
  states why the program binds `z` and `Esc` for the full screen.
- [Architecture decision record 0156](../../contributor/adr/0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md)
  states why the program asks the person to confirm before it stops.
- [Architecture decision record 0169](../../contributor/adr/0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
  states why the key `Enter` opens a menu of the groups of a chart.
- [Architecture decision record 0194](../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md)
  states why the program captures the mouse. It also states how the keys of
  the page and the wheel move the rows of a table panel or a top panel.
