# Keep, move, or turn off the history

This guide controls the store file of the data source sysinfo. That data source
reads this machine, and it keeps a store of samples. The program saves the
store to a file each 60 seconds and when it stops. The next run reads the file,
so a chart still shows the samples from before a restart.

The store file is on by default. It needs no step from you. The program
`floc` shows this machine when you name no file, so the commands below run
floc. The program `thunderbox` reads the same options, the same variables,
and the same folder, for a dashboard file that declares the data source
sysinfo.
[The data source sysinfo](../reference/data-sources/sysinfo.md#store-file)
states each rule of the file.

## Keep a longer history

The store keeps each sample for the time that the option `history` states. The
default of the data source is 1 hour. The built-in dashboard of floc states 24 hours,
which is the longest history, so it needs no step from you. The store file
keeps the same time. Do the steps below for a dashboard file of your own.

1. Write a dashboard file that declares the data source with a longer
   `history`:

   ```toml
   title = "this machine, one day"

   [time]
   from = "now-24h"
   to = "now"

   [source.machine]
   kind = "sysinfo"
   history = "24h"

   [[panel]]
   title = "cpu"
   kind = "timeseries"
   grid = { x = 0, y = 0, w = 24, h = 8 }
   [[panel.target]]
   source = "machine"
   expr = "cpu"
   ```

2. Run the program with that file, for example `thunderbox day.toml`.
3. Stop the program with `q` and `y`.
4. Start the program again with the same file. The chart shows the samples of
   the first run. A gap stands for the time while the program did not run.

A file of 24 hours takes about 4 MiB to 6 MiB on a disk, and more for values
that change much from one sample to the next. A store of 24 hours takes about
1.3 MiB of memory for each series, and the built-in dashboard of floc on a machine of
10 cores keeps 59 series. The memory of the program therefore grows
over the first day. The sections
[Size of the store file](../reference/data-sources/sysinfo.md#size-of-the-store-file)
and [Memory of the store](../reference/data-sources/sysinfo.md#memory-of-the-store)
give the sizes.

## Keep a shorter history

A shorter history keeps less memory and a smaller file. The built-in dashboard of floc
always keeps 24 hours, so a shorter history needs a dashboard file of your own.

**A shorter history removes the older samples from the store file.** floc uses
the same file, so its charts lose those samples too. To keep them, give the new
dashboard a store file of its own, as the section [Move the file](#move-the-file)
shows.

1. Copy the built-in dashboard of floc, the file `crates/thunderbox/src/floc.toml`
   of the repository, to a file such as `hour.toml`.
2. Change the line `history = "24h"` under `[source.machine]` to
   `history = "1h"`.
3. Run the program with that file, for example `thunderbox hour.toml`.

The first start with the new file drops each saved sample that is older than
1 hour. The next write of the store file then holds 1 hour.

## Move the file

The default folder is `~/.local/state/thunderbox` on Linux, or
`$XDG_STATE_HOME/thunderbox` when that variable is set. On macOS, the default
folder is `~/Library/Application Support/thunderbox`.

Do one of these:

- Name another folder with the option `--state-dir`:

  ```
  floc --state-dir /var/tmp/thunderbox
  ```

- Name the whole path of the file with the option `--store-file`:

  ```
  floc --store-file /var/tmp/machine.bin.gz
  ```

- Set the variable `THUNDERBOX_STATE_DIR` or `THUNDERBOX_STORE_FILE`. The
  variable then acts for each run of that shell:

  ```
  export THUNDERBOX_STATE_DIR=/var/tmp/thunderbox
  ```

Use one of the two options at a time. The program makes each folder that does
not exist. An option of the command line wins over each variable.

## Turn off the file

Each of these keeps the samples in memory alone. A restart then empties the
store. Do one of these:

- Pass the option `--no-store` for one run:

  ```
  floc --no-store
  ```

- Set the variable `THUNDERBOX_NO_STORE` to `1` for each run of a shell:

  ```
  export THUNDERBOX_NO_STORE=1
  ```

- Add `store = false` to the declaration of the data source in a dashboard
  file:

  ```toml
  [source.machine]
  kind = "sysinfo"
  store = false
  ```

The option and the variable apply to every dashboard. The field applies to
one declaration.

## Remove the history

1. Stop each program that shows a dashboard of this machine.
2. Stop the logger, if you installed one, because a logger writes the file
   again. Run `floc --remove-logger`. Stop a logger of another tool, such as
   home-manager, with that tool.
3. Delete the file `sysinfo-HOST.bin.gz` in the folder of the store file. HOST
   is the host name of the machine. The section
   [Place of the store file](../reference/data-sources/sysinfo.md#place-of-the-store-file)
   states the folder.

The next run starts with an empty store. The program keeps the file
`sysinfo-HOST.bin.gz.lock`, which is empty. You can delete it too when no
program runs. To log this machine again, run `floc --install-logger`.

## Read the status row

A fault of the store file never stops the program. The status row then holds
a sentence. Two programs on one machine are the common case:

```
Another program writes the store file, so this program saves no samples.
```

The second program shows the samples of its own run. It saves none of them.
Stop the first program, or give the second program its own file with
`--state-dir`. A logger is not such a first program, because it gives the
store file to a dashboard.
[Log this machine while no dashboard runs](log-this-machine-while-no-dashboard-runs.md)
describes it. The section
[Faults of the store file](../reference/data-sources/sysinfo.md#faults-of-the-store-file)
lists each sentence.

After a fault, the program also writes one line when it stops. The line names
the path of the store file and the reason. Two programs on one machine give no
such line, because the first program saves the samples.
