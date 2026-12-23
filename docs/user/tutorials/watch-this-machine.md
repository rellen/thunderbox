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

The first line of the screen is the title bar. It holds four values. These are
the title of the dashboard, the time range that the panels show, and the
refresh rate in milliseconds. The fourth value is the time now in Coordinated
Universal Time. The panels start in the second line.

The title bar of this dashboard shows `refresh 2000 ms`. The panels draw new
numbers each 2 seconds, and the time now changes each second. The data source
reads your machine each second, apart from the refresh, so each chart holds a
point for each second.

The built-in dashboard of floc draws a line through the title bar. A round corner stands
on each side of each value. The corners separate the values, as the corners
beside the title of a panel do. The picture shows this line.

This dashboard reads your machine. Its title bar therefore also shows the load
average of the machine. The last line of the screen is the status row. On a
wide terminal, the right end of that row shows the footprint of floc. The
footprint is the share of the processor and the memory that floc itself
takes. The text `floc footprint: cpu  17%  mem  32Mi` is an example. The
row needs 131 columns for the list of the keys, the hint `z full screen`, and
the footprint of that example. A terminal of 115 columns or more shows the
short form, which holds no label. The picture shows test data, so it holds none
of these three values.

The dashboard keeps 24 hours of samples of your machine, and it saves them to
a file each minute. The memory in the footprint therefore grows over the first
day, and a restart keeps the samples.
[The command line](../reference/command-line.md#footprint-of-the-program)
states the width of each form.

## Step 3: Read the top row

The top row holds two panels:

- The panel `cpu` draws the share of the processor that is in use, across every
  core. The chart shows the last 2 minutes. The program holds no value from
  before it started, so the line starts at the right edge and grows to the left.
  The chart colours each cell by its height. The axis runs from 0 to 100, and
  the chart divides its rows between five colours. The colours are magenta, blue,
  green, yellow, and red, from the bottom to the top. The rows do not always
  divide equally. The rows that remain then go to the hottest colours, so red
  can start below a share of 80 percent. A terminal of fewer than 31 rows gives the
  chart fewer than five rows. The chart then leaves out the colours of the low
  values. On a terminal of 24 rows it holds three rows, which are green, yellow,
  and red from the bottom to the top. The
  panel states `time_labels = "in the line"`. The labels of the axis of time
  therefore stand in the line of that axis, and the plot takes the row below
  the line.
- The panel `user+system` splits that share into two bands. The share of user
  code lies at the bottom, and the share of system code lies on top of it. The
  upper edge of the top band is the whole share. A program that you run adds to
  the user band. The work of the operating system on behalf of programs adds to
  the system band. The panel is too small for the box of a legend, so it writes
  its legend at the right end of its top border. On a terminal of 80 columns
  the legend reads `■s ■u`. The letter `s` is the shortest form of `system`,
  and the letter `u` is the shortest form of `user`. The legend names the top
  band first, and each mark has the colour of its band. A terminal of 110
  columns adds the newest share of each band, as `■s   5% ■u  12%`. Each share
  takes 4 cells, the width of `100%`, so the legend keeps its form when a share
  changes. A wider terminal shows longer forms of the names. Press `Tab` until
  the border of the panel `user+system` changes colour, and press `z`. The
  panel then fills the screen, and the legend shows the whole names and the
  newest share of each band: `■system   5% ■user  12%`. Press `Esc` to
  return. The panel shows
  `no data` until the second refresh, up to 2 seconds after the start, because
  the data source needs two samples to measure a share.

## Step 4: Read the middle row

The middle row holds two panels:

- The panel `memory` is a strip panel, which draws several charts inside one
  border. On a terminal of 110 by 32 cells it shows the charts `ram` and `swap`,
  and a note on its bottom border, such as `1 chart does not fit.`. The panel
  states `time_labels = "in the line"`, so the labels of the axis of time stand
  in the line of that axis, and the second chart fits. The chart `ram` stacks
  four bands. From the bottom they are the memory of programs (`apps`), the
  wired memory (`wired`), the compressed memory (`compressed`), and the cache
  (`cache`). The first three bands add up to the memory in use. The top of its
  axis is the total memory of the machine, so the empty space above the stack is
  the free memory. The header row of the chart lists the top band first. It
  writes the name and the newest value of each band when the row has room. On a
  terminal of 110 by 32 cells the panel is 53 cells wide, and the header shows
  the names alone: `ram ■cache ■compressed ■wired ■apps`. A narrower panel
  shows the title, the sum of the four bands, and the total memory of the
  machine. An example is `ram 9.4Gi of 16Gi`. Press `z` to read the newest
  value of each band.
- Press `Tab` until the border of the panel `memory` changes colour, and press
  `z`. The panel then fills the screen with each of its charts: `ram`, `swap`,
  and `pressure`. The chart `swap` shows the swap area in use under the swap
  total. The chart `pressure` shows the share of time in which a task waited
  for memory. A machine that is short of memory shows a pressure above 0. Press
  `Esc` to return. macOS gives no pressure, so that chart leaves the panel
  there. A machine with no swap area has no chart `swap`.
- The panel `network` draws a diverging chart, which holds a zero line in its
  middle. The chart above that line shows the bytes that the network
  interfaces received in each second. The chart below that line shows the
  bytes that they sent. Each side has a scale of its own. The panel states `axis = "inside"`, so
  it draws no label column and no line of the value axis. It writes the end of
  each side over the first row and over the last row of the plot. The panel
  also states `time_labels = "inside"`. The line of the time axis and its
  labels `-2m`, `-1m`, and `now` then stand on the zero line, inside the plot.
  They hide the data of that row. The panel states `max_percentile = 90`, so the
  end of each side follows the 90th percentile of the values of that side. The
  first end is 1.2 times that percentile, and a label such as `520Ki/s` states
  it. The end grows at once when the percentile passes it, and it shrinks only
  when the percentile falls below half of it. A spike above the end draws at the
  end, and the cell of its column at the end takes the colour white. Its top
  border ends with the legend `■in ■out`, which names the side above the zero
  line first. A border with room also shows the newest value of each side. The
  panel states `legend_decimals = 0`, so each value is a whole number of at
  most three digits, as `9Ki/s`. A border with less room shows a triangle in
  place of each name: `▼` for the download, which comes in, and `▲` for the
  upload, which goes out. On a terminal of 110 columns the border shows the
  names with the values.
- The panel `network` first shows the sum of every interface of the machine.
  That sum also counts the local traffic of the loopback interface, and the
  bytes of a tunnel two times. Press `Tab` until the cyan border reaches the
  panel `network`. Then press `Enter`. A menu lists `all` and each interface
  that has carried a byte. Press the down arrow to move to an interface. Then
  press `Enter`. The panel shows that interface alone, and its top border names
  it, as in `network · eth0`. Choose `all` in the menu to show the sum again.
  The guide
  [Show one network interface at a time](../how-to/show-one-network-interface-at-a-time.md)
  states each rule.

## Step 5: Read the list of the processes

The panel `processes` is the third row, and it holds the whole width of the
screen. It holds one row for each process of the machine. The process with the
largest share of the processor over its life comes first. A process that is
busy now moves up to the top. The panel shows `no data` for the first 2 to 4 seconds, until the
data source has taken its first list of the processes. Each share then shows 0
until the second list.

The panel `processes` holds seven columns:

| column | what it shows |
|---|---|
| `pid` | The number of the process. The panel writes every digit of it, at the right of the column. |
| `name` | The name of the program that the process runs. A panel gives this column three quarters of the free room. |
| `user` | The name of the user who owns the process. A panel gives this column one quarter of the free room, and it ends a name that does not fit with a full stop. A user that the machine does not name shows as a number. |
| `cpu` | The share of the processor that the process used since the list before. The data source takes a new list each 2 seconds, so the share covers 2 seconds. A value of 100 is one whole core. |
| `lazy` | The share of the processor over the life of the process: the CPU time over the age of the process. A value of 100 is one whole core. This column changes slowly. |
| `cputime` | The CPU time that the process used since it started, summed over all cores. The form is `H:MM:SS`, as in `0:03:07`. From 1000 hours the column shows the hours and the letter `h`, as in `1234h`. The column holds seconds, so a key of the sort puts the largest time first. |
| `MemB` | The memory that the process holds, in bytes. The panel writes the letter of the scale alone, as in `855Mi`. |

A line and the arrow `▼` beside the header `lazy` mark the column that gives the
order. The rows therefore stay in their places from one refresh to the next. A
process whose share in the column `cpu` is large moves up to the top, so the
busiest process now still stands at the top. The section
[Lift of the lazy order](../reference/panels/top.md#lift-of-the-lazy-order)
states the rule. The bottom border counts the rows below the view, for example
`74 rows are below.` Turn the wheel of the mouse over the panel to see them.
Press `Tab` until the cyan border reaches the panel. The
key `.` then puts the rows in order by the next column, and the key `,` by the
column before. The guide
[Sort the processes by memory](../how-to/sort-the-processes-by-memory.md)
states these keys.

## Step 6: Read the grid of the cores

The panel `core charts` is the fourth row. It stands under the other panels, and
it holds the whole width of the screen. It draws one cell for each core. Each cell holds five
parts, from the left to the right:

1. the name of the core, such as `P0`, `E1`, or `C2`;
2. a small chart of the load of the core, which is one row high;
3. the load, as a whole percent;
4. a small chart of the temperature of the core;
5. the temperature, as a whole number of degrees Celsius, such as `49°C`.

The letter of the name states the type of the core. `P` stands for a performance
core, which is fast. `E` stands for an efficiency core, which uses little power. `C`
stands for a core whose type the system does not give. The section
[The type of a core](../reference/data-sources/sysinfo.md#the-type-of-a-core)
names the systems that give the type.

The temperature appears at the second refresh. The data source reads the
sensors only after a panel asks for a temperature, and the first answer comes
before that read.

The chart of the load takes three quarters of the room of the two charts. The
chart of the temperature takes the other quarter, and it leaves the cell first
when the cell is narrow. Each chart shows the last 2 minutes across its width,
as the panel `cpu` does. The program holds no value from before it started, so
each chart starts at its right edge and grows to the left. Each character
of a chart takes a colour from a gradient, and so do the digits of each number. The unit of a number stays grey. The gradient holds the five
colours of the panel `cpu`, and each colour takes one fifth of the range:

| colour | load | temperature |
|---|---|---|
| magenta | less than 20 percent | less than 52 degrees |
| blue | 20 percent or more | 52 degrees or more |
| green | 40 percent or more | 64 degrees or more |
| yellow | 60 percent or more | 76 degrees or more |
| red | 80 percent or more | 88 degrees or more |

Each chart of this panel is one row high, and it can show every colour on a
terminal of any height. The panel `processes` colours the share of a process by two limits of its own,
so the same share can take another colour there.

The panel takes the fewest columns that show every core. It adds a column only
when the rows of the panel run out. A machine that has many cores can therefore
show more columns of cells.

A core that has no temperature sensor takes the average of the processor
sensors. A machine that reports no such sensor shows the symbol that stands for an absent
number in place of the temperature.
[Show one row of small charts for each core](../how-to/show-one-row-of-small-charts-for-each-core.md)
shows how to write such a panel.

## Step 7: Make one process busy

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

## Step 8: Stop the busy process

1. Press `Ctrl+C` in the second terminal.

After the next refresh, the row of `yes` is not in the list.

## Step 9: Select a panel

The panel that holds the selection has a cyan border. When the program starts,
the panel `cpu` holds the selection.

1. Press `Tab`. The cyan border moves to the next panel.
2. Press `Shift+Tab`. The cyan border moves to the panel before.
3. Press `z`. The selected panel fills the area of the panels. The status row
   starts with `esc back`.
4. Press `Esc`. Every panel returns, and the program does not stop.

## Step 10: Stop floc

1. Press `q`. A dialog in the middle of the panels asks
   `Do you want to quit floc?`
2. Press `y`.

The program stops, and the terminal shows the command line again. The key `n`
closes the dialog and keeps the program open. The key `Ctrl+C` stops the
program at once, with no dialog.

## What you did

- You built floc, and you ran it.
- You read each panel of the dashboard that the program holds.
- You found the busiest process of your machine.

## Next step

- Run `cargo run -p thunderbox` with no file. The program thunderbox shows each
  type of panel over the data source testdata.
- Follow [Write your first dashboard](write-your-first-dashboard.md) to make a
  dashboard of your own.
- Read [The command line](../reference/command-line.md) for every key.
- Read [How thunderbox works](../explanation/how-thunderbox-works.md) to learn
  how a panel gets its data.
