# Watch this machine

In this tutorial, you run floc on your own machine. floc is the program of
thunderbox that shows the state of this machine. You read each panel of the
dashboard that the program holds. Then you make one process busy, and you find
that process in the list of the processes.

## What you need

This tutorial needs these things:

- a machine that runs Linux or macOS;
- Git;
- Rust and Cargo, which rustup installs from <https://rustup.rs>;
- a terminal of 80 columns and 24 rows, or a larger terminal.

## Step 1: Get a copy of thunderbox

1. Open a terminal.
2. Run these two commands:

   ```
   git clone https://github.com/rellen/thunderbox
   cd thunderbox
   ```

The folder `thunderbox` now holds a copy of the code. The later tutorials use
this copy too.

## Step 2: Start the program

1. Run this command in the folder `thunderbox`:

   ```
   cargo run -p thunderbox --bin floc
   ```

Cargo builds the program first, and the first build takes a few minutes. The
program then fills the terminal with six panels.

The file `rust-toolchain.toml` of the copy names one release of Rust. The
command can report that your machine does not hold that release. When it does,
run `rustup toolchain install` in the same folder. Then run the command of this
step again.

![floc draws the panels of its built-in dashboard over the data source testdata, in place of the data of this machine.](../../media/demo.gif)

Compare the place of each panel in the picture with the place of the same panel
on your screen. The picture shows the test data of this project, so its numbers
are not the numbers of your machine.

The first line of the screen is the title bar. It shows the title of the
dashboard, the time range of the panels, the refresh rate, and the time now. It
also shows the load average of your machine when the line has room. The text
`refresh 2000 ms` states that the panels draw new numbers each 2 seconds.

The last line of the screen is the status row, which lists the main keys. On a
wide terminal, its right end shows the footprint of floc. The footprint is the
share of the processor and the memory that floc itself takes. An example is
`floc footprint: cpu  17%  mem  32Mi`. The dashboard keeps 24 hours of samples
of your machine, so that memory grows over the first day. It also saves the
samples to a file, so a restart keeps them.
[The command line](../reference/command-line.md#footprint-of-the-program)
states the rules of the footprint.

Some panels show `no data` in the first seconds. They wait for the first samples
of your machine.

## Step 3: Select a panel

The panel that holds the selection has a cyan border. When the program starts,
the panel `cpu` holds the selection.

1. Press `Tab`. The cyan border moves to the panel `user+system`.
2. Press `Shift+Tab`. The cyan border returns to the panel `cpu`.
3. Press `z`. The panel `cpu` fills the area of the panels. The status row
   starts with `esc back`.
4. Press `Esc`. Every panel returns, and the program does not stop.

## Step 4: Read the top row

The panel `cpu` draws the share of the processor that is in use, across every
core, for the last 2 minutes. The program holds no value from before it started,
so the line starts at the right edge and grows to the left. The colour of a row
of the chart states its height, and red is the highest.
[Gradient](../reference/panels/timeseries.md#gradient) states the rules of the
colours.

The panel `user+system` splits that share into two bands. The share of user
code, which is the work of your programs, lies at the bottom. The share of
system code, which is the work of the operating system, lies on top of it.
[Stacked chart](../reference/panels/timeseries.md#stacked-chart) states how to
read the bands.

1. Press `Tab`. The cyan border moves to the panel `user+system`. A narrow panel
   shortens the names in its top border, for example to `s` and `u`.
2. Press `z`. The panel fills the area of the panels, and its top border shows
   the whole names with the newest shares, as `■system   5% ■user  12%`.
3. Press `Esc`. Every panel returns.

## Step 5: Read the middle row

The panel `memory` holds up to three charts inside one border. They are `ram`,
`swap`, and `pressure`. The top of the axis of `ram` is the total memory of your
machine, so the empty space above its bands is the free memory.
[The layers of the memory](../reference/data-sources/sysinfo.md#the-layers-of-the-memory)
explains the bands. A small panel leaves out the last charts, and a note on its
bottom border counts them.

1. Press `Tab`. The cyan border moves to the panel `memory`.
2. Press `z`. The panel fills the area of the panels, and it has room for each of
   its charts. macOS gives no pressure, so the panel shows no chart `pressure` on
   macOS. A machine with no swap area has no chart `swap`.
3. Press `Esc`. Every panel returns.

The panel `network` draws the bytes that your machine received in each second
above a zero line. It draws the bytes that your machine sent below that line, and
the labels of the time stand on the line. On a terminal of 80 columns or more,
its top border shows the names `in` and `out` with their newest values.
[Diverging chart](../reference/panels/timeseries.md#diverging-chart) states how
to read the two sides.

The panel first shows the sum of every network interface of the machine. Follow
these steps to show one interface alone:

1. Press `Tab`. The cyan border moves to the panel `network`.
2. Press `Enter`. A menu lists `all` and each interface that has carried a byte.
3. Press the down arrow. The cursor of the menu moves to the first interface.
4. Press `Enter`. The menu closes, and the panel shows that interface alone. Its
   top border names the interface, as in `network · eth0`.
5. Press `Enter` again. The menu opens, and the cursor stands on your interface.
6. Press the up arrow until the cursor stands on `all`.
7. Press `Enter`. The panel shows the sum again.

The guide
[Show one network interface at a time](../how-to/show-one-network-interface-at-a-time.md)
states what the sum counts.

## Step 6: Read the list of the processes

The panel `processes` holds one row for each process of your machine. The column
`cpu` shows the share of the processor that a process uses now, and a value of
100 is one whole core. The column `lazy` shows the share over the whole life of
the process. The column `cpu` shows 0 until the data source has taken its second
list of the processes.
[List of the processes](../reference/data-sources/sysinfo.md#list-of-the-processes)
describes each column.

The arrow `▼` beside the header `lazy` marks the column that gives the order.
A busy process moves up to the top in that order, as the section
[Lift of the lazy order](../reference/panels/top.md#lift-of-the-lazy-order)
states.

1. Press `Tab`. The cyan border moves to the panel `processes`.
2. Press `.`. The arrow moves to the header `cputime`, and the process that used
   the most CPU time since its start comes first.
3. Press `,`. The arrow returns to the header `lazy`.
4. Turn the wheel of the mouse down over the panel. The rows move, and the
   bottom border counts the rows below the view, as in `74 rows are below.`
5. Turn the wheel up until the first row shows again.

## Step 7: Read the grid of the cores

The panel `core charts` draws one cell for each core. A cell starts with the name
of the core, a small chart of its load, and its load in percent. A small chart of
the temperature and the temperature in degrees Celsius follow. The colours run
from magenta for a low value to red for a high value. Red stands for a load of
80 percent or more, and for a temperature of 88 degrees or more.
[Grid panel](../reference/panels/grid.md) states the rules of the panel.

The letter of the name states the type of the core. `P` stands for a performance
core, which is fast. `E` stands for an efficiency core, which uses little power.
`C` stands for a core whose type the system does not give.

The temperature appears at the second refresh. A machine that reports no
temperature shows the symbol `—` in its place.

## Step 8: Make one process busy

1. Open a second terminal.
2. Run this command in the second terminal:

   ```
   yes > /dev/null
   ```

3. Return to the terminal of floc.

The program `yes` writes the letter `y` until you stop it, and `/dev/null`
discards each letter. The process therefore keeps one core busy.

After a few seconds, the row of `yes` stands at the top of the panel
`processes`. Its share is near `100%`, which is one whole core. The panel draws
that share in red, because the share is 85 or more. In the panel `core charts`, the
load of one core also rises.

## Step 9: Stop the busy process

1. Press `Ctrl+C` in the second terminal.

After the next refresh, the row of `yes` is not in the list.

## Step 10: Stop floc

1. Press `q`. A dialog in the middle of the panels asks
   `Do you want to quit floc?`
2. Press `y`.

The program stops, and the terminal shows the command line again. The key `n`
closes the dialog and keeps the program open. The key `Ctrl+C` stops the
program at once, with no dialog.

## What you did

- You built floc, and you ran it.
- You selected a panel, and you showed it on the whole screen.
- You read each panel of the dashboard that the program holds.
- You found the busiest process of your machine.

## Next step

- Follow [Install thunderbox](../how-to/install-thunderbox.md) to run `floc` and
  `thunderbox` from any folder.
- Run `cargo run -p thunderbox` with no file. The program thunderbox shows each
  type of panel over the data source testdata.
- Follow [Write your first dashboard](write-your-first-dashboard.md) to make a
  dashboard of your own.
- Read [The command line](../reference/command-line.md) for every key.
- Read [How thunderbox works](../explanation/how-thunderbox-works.md) to learn
  how a panel gets its data.
