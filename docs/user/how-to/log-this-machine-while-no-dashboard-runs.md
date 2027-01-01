# Log this machine while no dashboard runs

A dashboard that reads this machine keeps its samples only while it runs. The
program `floc` is such a dashboard. After a day with no floc, its charts
therefore start empty.

A logger fills that time. A logger is the program floc with the option
`--log`. It draws nothing, and it needs no terminal. It keeps the samples of
this machine in the store file, which floc reads at its start. After a day with
a logger and no floc, floc shows the whole day.

Run one command to start a logger now and at each login:

```
floc --install-logger
```

No logger runs in the background until you run that command. The program
`thunderbox` takes the same options, and it logs the same store file.

A program from Nix needs another way. Read the section
[Start the logger with home-manager of Nix](#start-the-logger-with-home-manager-of-nix).

## Install the logger

1. Put floc at a place where it stays. A program in the folder `target` of Cargo
   leaves with `cargo clean`.
   [Install thunderbox](install-thunderbox.md) gives the ways.
2. Run the command as your own user, with no `sudo`:

   ```
   floc --install-logger
   ```

On a Mac, the program writes these lines:

```
The logger started, and it starts again at each login. It waits while a dashboard runs.
Service file:        /Users/alex/Library/LaunchAgents/io.github.rellen.thunderbox.logger.plist
Read the state:      launchctl print gui/501/io.github.rellen.thunderbox.logger
Read its lines:      cat ~/Library/Logs/thunderbox-logger.log
Remove the logger:   floc --remove-logger
```

The program writes a service file, and it gives that file to the service
manager. A service manager is the part of a system that starts a program at each
login. It is launchd on macOS, and systemd on most Linux systems.

Run the command again after you update floc, move floc, or move the store file.
The old logger then stops, and the new one starts.

On Linux, systemd stops each program of an account after the last logout of that
account. This command keeps the programs of your account after a logout, and
it starts them when the machine starts:

```
loginctl enable-linger
```

## Remove the logger

Run this command:

```
floc --remove-logger
```

The logger writes the store file, and it stops. The program then deletes the
service file. The samples stay, and floc still shows them.

## Correct a fault of the install

The program writes the reason of each fault, and it returns 1.
[The command line](../reference/command-line.md#install-and-remove) lists the
messages. These faults are the common ones:

- **The program did not write the file.** Another tool, such as home-manager,
  owns the service file. Remove the logger with that tool.
- **launchd holds no graphic session.** Log in at the screen of the Mac. A
  session of SSH alone is not enough.
- **The program cannot reach the systemd of the account.** Your system holds no
  systemd, or your session has no systemd of its own. Run `floc --log` with
  another service manager.
- **A command returned an error.** The message holds the text of the command.
  Correct the cause, and run `floc --install-logger` again.

## Try the logger in a terminal

Follow these steps before you install the logger, or after you run
`floc --remove-logger`. While another logger runs, the logger of step 1 waits.
It then writes the line `Another program writes the store file. The logger waits.`

1. Run the logger:

   ```
   floc --log
   ```

   The logger writes one line, and it then waits:

   ```
   2026-12-26 03:12:45 UTC The logger keeps the samples of this machine in /home/alex/.local/state/thunderbox/sysinfo-host-a.bin.gz. It read 0 samples from that file.
   ```

2. Wait for one minute or more.
3. Run `floc` in a second terminal. Each chart shows the samples of the
   logger. The logger writes a second line:

   ```
   2026-12-26 03:14:02 UTC A dashboard program asked for the store file. The logger wrote the file, and it waits.
   ```

4. Stop floc with `q` and `y`. The logger takes the store file again, and it
   writes the first line one more time.
5. Stop the logger with `Ctrl+C`.

## Install the logger by hand on macOS

The option `--install-logger` does the steps of this section. Do them by hand
when you want to read or change the service file first. The option
`--service-file` writes that file to the standard output, and it starts nothing.

launchd reads one file for each program,
and the name of that file ends in `.plist`.

1. Write the file:

   ```
   mkdir -p ~/Library/LaunchAgents
   floc --service-file > ~/Library/LaunchAgents/io.github.rellen.thunderbox.logger.plist
   ```

2. Give the file to launchd. The logger starts at once:

   ```
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.github.rellen.thunderbox.logger.plist
   ```

launchd reads each file of that folder at each login. The logger therefore
starts again after a login and after a restart of the machine.

Do one of these to control the logger:

- **Read the state.** This command writes the state, and the line `state =
  running` shows a logger that runs:

  ```
  launchctl print gui/$(id -u)/io.github.rellen.thunderbox.logger
  ```

- **Read the lines of the logger.** The file
  `~/Library/Logs/thunderbox-logger.log` holds them.
- **Stop the logger until the next login.** The logger writes the store
  file, and it then stops:

  ```
  launchctl bootout gui/$(id -u)/io.github.rellen.thunderbox.logger
  ```

- **Start it again.** Run the command of step 2 again.
- **Remove the logger.** Run `floc --remove-logger`. You can also stop the
  logger with the command above, and then delete the file of step 1.

## Install the logger by hand on Linux

The option `--install-logger` does the steps of this section too. systemd reads
one unit file for each program. The steps below install the logger for your account, and
they need no rights of an administrator.

1. Write the unit file:

   ```
   mkdir -p ~/.config/systemd/user
   floc --service-file > ~/.config/systemd/user/thunderbox-logger.service
   ```

2. Tell systemd to read the file:

   ```
   systemctl --user daemon-reload
   ```

3. Start the logger now, and at each login:

   ```
   systemctl --user enable --now thunderbox-logger.service
   ```

Do one of these to control the logger:

- **Read the state.** Run `systemctl --user status thunderbox-logger.service`.
- **Read the lines of the logger.** Run
  `journalctl --user -u thunderbox-logger.service`.
- **Stop the logger until the next login.** Run
  `systemctl --user stop thunderbox-logger.service`. The logger writes the
  store file, and it then stops.
- **Start it again.** Run `systemctl --user start thunderbox-logger.service`.
- **Turn the logger off.** Run
  `systemctl --user disable --now thunderbox-logger.service`.
- **Remove the logger.** Run `floc --remove-logger`. You can also turn the
  logger off, delete the file of step 1, and run the command of step 2 again.

## Start the logger with home-manager of Nix

home-manager is a tool that builds the configuration of an account from Nix
files. A package of Nix changes its path with each new release, and a service
file would name the path of one release. The option `--install-logger` therefore
returns an error for a program from Nix. Do not use the option `--service-file`
for such a program either. Declare the service in the configuration, and Nix
then writes the path.

In each block, `thunderbox` is the package of the flake, for example
`inputs.thunderbox.packages.${pkgs.system}.default`.

On macOS:

```nix
launchd.agents.thunderbox-logger = {
  enable = true;
  config = {
    ProgramArguments = [ "${thunderbox}/bin/floc" "--log" ];
    RunAtLoad = true;
    KeepAlive = { SuccessfulExit = false; };
    StandardErrorPath = "${config.home.homeDirectory}/Library/Logs/thunderbox-logger.log";
  };
};
```

On Linux:

```nix
systemd.user.services.thunderbox-logger = {
  Unit.Description = "Logger of thunderbox and floc";
  Service = {
    ExecStart = "${thunderbox}/bin/floc --log";
    Restart = "on-failure";
    RestartSec = 30;
  };
  Install.WantedBy = [ "default.target" ];
};
```

The two blocks state the same keys as the file that `--service-file` writes.
The project ran neither block with home-manager.

Use one way for each account. The options `--install-logger` and
`--remove-logger` do not change a service of home-manager.

## Keep the logger and floc on one store file

The logger and floc must name the same store file. The service file therefore
states the folder of the store file as an
absolute path. A service manager does not read the variables of your shell.

- The options `--install-logger` and `--service-file` read the options
  `--state-dir` and `--store-file`, and the variables `THUNDERBOX_STATE_DIR`,
  `THUNDERBOX_STORE_FILE`, and `XDG_STATE_HOME`. Run them in the shell where you
  run floc, and with the same options.
- Run `floc --install-logger` again after you move the store file or the program.
- The option `--no-store` and the variable `THUNDERBOX_NO_STORE` return an
  error with `--log`, `--service-file`, and `--install-logger`. A logger with no store
  file logs nothing.

[Keep, move, or turn off the history](keep-move-or-turn-off-the-history.md)
gives the options and the variables of the store file.

## What a logger keeps

- The logger takes one sample each second, and it keeps 24 hours. It keeps
  each series of the store: the processor, each core, the load average, the
  memory, the swap, the temperature of each core, and each network interface.
  It keeps no list of the processes, because the store file holds none.
- The logger writes the store file each 5 minutes and at its stop. A stop
  of the power therefore loses 5 minutes of samples at most.
- One program writes the store file at a time. floc takes the file from the
  logger at its start, and the logger takes it again after floc stops.
  Each change loses 2 samples at most. A chart draws a gap of 1 to 3 seconds
  there. A chart whose columns of dots are wider than that time shows no gap.
- The logger takes no sample while the machine sleeps.
- A logger that gets no new sample for 60 seconds stops with the exit code
  1. The service manager then starts it again.
- A dashboard file of your own that states a shorter `history` drops the
  older samples when it writes the store file. The logger then starts again
  from that shorter history.
- Each account of a machine has its own store file, so each account needs its
  own logger.

On a Mac with 10 cores, a logger with a full day of samples took 0.4 % of
one core and 206 MiB to 238 MiB of memory. It wrote 1.2 GiB to the disk each
day, because each write holds the whole store file. With that logger, floc
drew its first frame 0.7 to 1.0 seconds later.
[The data source sysinfo](../reference/data-sources/sysinfo.md#logger)
states each rule and each measurement.
