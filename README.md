# thunderbox

A dashboard platform for the terminal. It has the shape of Grafana. A person
writes a dashboard as a document, and the dashboard reads its data from data
sources that a person can add.

thunderbox stores a dashboard. The system that thunderbox queries keeps the
measurements. The data source sysinfo is the one exception: it keeps the
samples of this machine, and it saves them to a file so that a restart keeps
them.

The repository holds two programs, and the same code runs both. `thunderbox`
is the dashboard platform. `floc` shows the state of this machine, as a
monitor of the system does.

![floc draws the panels of its built-in dashboard over the data source testdata, in place of the data of this machine.](docs/media/demo.gif)

## Run it

Each `cargo` command of this section runs in a copy of this repository. Run these
two commands to get a copy:

```
git clone https://github.com/rellen/thunderbox
cd thunderbox
```

This command shows your machine:

```
cargo run -p thunderbox --bin floc
```

The program floc reads this machine. It draws the processor, each core, the
memory, the network, and the processes. A grid shows the load and the
temperature of each core. The picture above draws the same panels over the data
source testdata. No picture of this project shows data of the machine that
records it.

The code of floc sends no signal to another process, it does not end one, and it
does not change its priority. It starts the program `id`, which gives the name of
a user. The options `--install-logger` and `--remove-logger` start `launchctl` or
`systemctl`, which starts or stops the logger of floc. floc starts no other
program.

floc keeps the samples of this machine in a store file, with one file for each day,
and it reads them at its start. The option `--log` runs floc as a logger. A logger draws
nothing, and it keeps those samples while no dashboard runs. No logger runs
in the background until a person turns it on with the command
`floc --install-logger`.
[Log this machine while no dashboard runs](docs/user/how-to/log-this-machine-while-no-dashboard-runs.md)
gives the steps.

```
cargo run -p thunderbox
```

The program thunderbox with no file shows each type of panel over the data
source testdata. It reads no data of this machine.

The program draws only on a terminal. It returns 1 when its output is not a
terminal.

Name a file to show your own dashboard. Each program shows each dashboard
file. This command shows a dashboard of the repository, which reads the test
data:

```
cargo run -p thunderbox -- dashboards/rows.toml
```

A command line that the program cannot read stops it. The message names the
option or the file. A file name that starts with a dash needs `./` in front of
it, or `--` before it.

Nix runs each program with no copy of this repository. The first command
starts thunderbox, and the second command starts floc:

```
nix run github:rellen/thunderbox
nix run github:rellen/thunderbox#floc
```

[Install thunderbox](docs/user/how-to/install-thunderbox.md) gives the steps to
install both programs with Cargo or with Nix.

Press `Tab` to select the next panel. Press `q` and then `y` to stop the
program. The key `q` opens a dialog that asks you to confirm. Press `z` to show
the selected panel on the whole screen, and press `Esc` to show every panel
again.
[The command line](docs/user/reference/command-line.md) lists every key.

## Put thunderbox inside your program

A program that draws on the terminal can hold a thunderbox panel or a whole
dashboard.
[Two ways into another program](docs/user/explanation/two-ways-into-another-program.md)
helps you to choose. These pages show how to do it:

- [Put a panel inside your program](docs/user/tutorials/put-a-panel-inside-your-program.md)
  draws the data of your program in one panel.
- [Put a dashboard inside your program](docs/user/tutorials/put-a-dashboard-inside-your-program.md)
  runs a whole dashboard, which reads its data sources.
- [Crates](docs/user/reference/crates.md) lists the types and the rules of each
  way.

## The documentation

The site [rellen.github.io/thunderbox](https://rellen.github.io/thunderbox/)
holds the user documentation, the contributor documentation, and the API
documentation of each crate.

The documentation for a person who uses thunderbox sits in
[docs/user](docs/user/README.md), and it has four kinds:

| kind | start here |
|---|---|
| tutorials | [Watch this machine](docs/user/tutorials/watch-this-machine.md), then [Write your first dashboard](docs/user/tutorials/write-your-first-dashboard.md) |
| how-to guides | [The list of tasks](docs/user/README.md#how-to-guides) |
| reference | [The dashboard file](docs/user/reference/dashboard-file.md), [Panels](docs/user/reference/panels/README.md), [Data sources](docs/user/reference/data-sources/README.md) |
| explanations | [How thunderbox works](docs/user/explanation/how-thunderbox-works.md) |

The documentation for a person who changes thunderbox sits in
[docs/contributor](docs/contributor/README.md). It holds the architecture, one
record for each decision, and the rules of each change.

## Licence

thunderbox is free software. You can use it under the MIT License, or under the
Apache License, version 2.0. Select the licence that suits you. `LICENSE-MIT`
and `LICENSE-APACHE` hold the two texts. [The contributor
guide](docs/contributor/guide.md#the-licence-of-a-contribution) states the
terms of a contribution.
