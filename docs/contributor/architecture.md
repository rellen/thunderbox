# The architecture of thunderbox

**What thunderbox is:** a dashboard platform for the terminal. It has the shape
of Grafana. A person writes a dashboard as a document. The dashboard then reads
its data from data sources that a person can add.

**What thunderbox is not:** a place to store data. thunderbox stores a
dashboard. The system that thunderbox queries keeps the measurements, and that
system decides how long to keep them. The data source sysinfo is the one
exception. It keeps its samples in memory for the time that its option
`history` states. It also saves them to one file for each machine, so a
restart of the program keeps them. Section 9 states the rules.

This document describes the parts of the program and how they fit together. It
states no decision of its own. Each decision has a record in [the folder of the
records](adr/README.md), and this document links to it.

## 1. The ways to run thunderbox

thunderbox runs in four ways. They are four places for one program, and not
four products.

| way to run | number of processes | where the program draws | who owns the terminal | state |
|---|---|---|---|---|
| alone | one | in the same process | thunderbox | built |
| inside another program | one | in the same process | the other program | built |
| through SSH | two | in the server | thunderbox | [ADR 0013](adr/0013-one-connection-carries-both-ways-over-ssh.md) |
| client and server | two | in the client | thunderbox | [ADR 0059](adr/0059-version-1-may-need-no-server.md) |

The place of the data is not a question of this table. A Prometheus data source
reads another machine, and the data source `sysinfo` reads this machine. Neither
choice changes the shape of thunderbox.

The way inside another program is the hardest one, so the design meets it first.
[ADR 0004](adr/0004-design-for-the-way-inside-another-program-first.md) states
that rule, and [ADR 0015](adr/0015-both-ways-into-another-program-are-in-scope.md)
states the two layers that serve it.

## 2. The main idea: one form of answer

Each data source keeps its own query language. Every data source returns the
same form of answer, which is a list of frames. A frame holds columns, and each
column holds a name, labels, a configuration, and values. A panel reads frames,
and it never names a data source.

[ADR 0003](adr/0003-agree-on-the-answer-and-not-on-the-question.md) records this
decision. `crates/thunderbox-core/src/frame.rs` holds the types `Frame`,
`Field`, `FieldConfig`, and `Values`. `crates/thunderbox-core/src/query.rs`
holds `Query`, which is a name of a data source and a text, and
`QueryRequest`, which adds the window and the point limit.

A target of a panel can state a name. The runtime of `thunderbox-dashboard`
writes that name on each frame of the answer of the target, in the field
`Frame::target`. The function `run_panel` does this work in the place where it
applies the legend pattern and the input unit. A data source never sets the
field. [ADR 0105](adr/0105-a-target-can-state-a-name-and-the-runtime-writes-it-on-each-frame.md)
records the decision.

`crates/thunderbox-core/src/timegrid.rs` holds `TimeGrid`, a grid of time that
does not move with a window. Step `k` covers the time from `k * step` to
`(k + 1) * step`, counted from the Unix epoch. The type finds the step of a
moment with whole numbers, and it reduces points to the largest sample of each
step. The data sources `sysinfo` and `testdata` use the type to reduce their
points. The time series panel uses it to put each point on a column of its
plot. The charts of a strip panel share one rule for the move of that grid:
when one chart moves by whole cells, every chart does
([ADR 0170](adr/0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md)).
[ADR 0113](adr/0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md)
records the decision.

## 3. The crates

| crate | what it holds | what it depends on |
|---|---|---|
| `thunderbox-core` | the frame, the query, the time range, the dashboard document, the marker, the legend pattern, the variables | `serde`, `toml`, `thiserror`, `unicode-width`. No `ratatui`, no `tokio`. |
| `thunderbox-widgets` | one renderer for each kind of panel | `thunderbox-core`, `ratatui-core`, `ratatui-widgets` alone |
| `thunderbox-source` | the trait `DataSource`, and the registry of data sources | `thunderbox-core`, `async-trait` |
| `thunderbox-source-testdata` | a data source that makes test data | `thunderbox-source` |
| `thunderbox-source-sysinfo` | a data source that reads this machine, and the store file that keeps its samples | `thunderbox-source`, `sysinfo`, `rustix`, `flate2`, and `libc` on macOS |
| `thunderbox-source-prometheus` | a data source that reads a Prometheus server | `thunderbox-source`, `prometheus-http-query`, `reqwest` |
| `thunderbox-dashboard` | the runtime that runs the queries, the snapshot, the layout of the grid, the view that draws a whole dashboard, and the reader of the time zone of this machine | `thunderbox-widgets`, `thunderbox-source`, `ratatui-core`, `ratatui-widgets`, `tokio`, `tz-rs` |
| `thunderbox` | the two programs `thunderbox` and `floc`. A library, `src/lib.rs`, owns the terminal and the event loop, and it binds the keys. Each program, `src/main.rs` and `src/bin/floc.rs`, calls its function `main`. | every crate above, `ratatui`, `crossterm`, `tokio` |

The feature `prometheus` of the program adds the Prometheus data source, and it
is on by default.

Two crates do not exist yet. `thunderbox-transform` will hold a pipeline from
frame to frame, with steps such as reduce, filter, rename, join, and group.
`thunderbox_core::Reduce` holds the one step that a panel cannot do without. A
crate for the SSH way will follow [ADR 0013](adr/0013-one-connection-carries-both-ways-over-ssh.md).

## 4. The seam of every data source

One trait covers every data source, and every way to run thunderbox:

```rust
#[async_trait]
pub trait DataSource: Send + Sync {
    fn descriptor(&self) -> SourceDescriptor;
    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>>;
    async fn label_values(&self, query: &str) -> Result<Vec<String>>;
}
```

`thunderbox-dashboard` never knows which implementation it holds. Each data
source reads its own options from the table `[source.NAME]` of a dashboard.

These records govern a data source:

- [ADR 0005](adr/0005-one-trait-is-the-seam-of-every-data-source.md): the trait is the one seam;
- [ADR 0011](adr/0011-add-a-data-source-as-code-behind-a-feature.md): a data source is code behind a feature;
- [ADR 0012](adr/0012-the-five-duties-of-a-data-source.md): the five duties of a data source;
- [ADR 0033](adr/0033-no-text-writes-the-password-of-an-address.md): no text writes the password of an address;
- [ADR 0081](adr/0081-the-runtime-returns-an-error-for-a-frame-of-two-lengths.md): the runtime returns an error for a frame of two lengths.

## 5. The way of one refresh

The program drives the runtime. The runtime owns no timer and no event loop.
The loop of the program waits at most 100 milliseconds for an event, so it
wakes at least ten times each second. It waits for a shorter time when a
refresh is due sooner. A wake is one pass of that loop. These steps run on each
wake:

1. The program takes the size of the terminal that it knows, and it reads the
   newest snapshot from the receiver of `DashboardRuntime::subscribe`. The snapshot
   holds the state of each panel, the window, the values of the variables, and
   the collapsed row panels.
2. The program compares the facts of the wake with the facts of the last frame.
   Section 5.1 lists them. The program draws a frame only when a fact differs.
   A frame gives the snapshot to `DashboardView::render`, which draws each
   panel with a renderer of `thunderbox-widgets`.
3. The program reports the area of the panels with
   `DashboardRuntime::set_panel_area`, and the marker of the dashboard with
   `DashboardRuntime::set_marker`. It reports the area of the last frame, also
   on a wake that drew no frame. A panel that states its own marker keeps it,
   and the runtime reads that field itself.
4. The program calls `DashboardRuntime::tick`. That method starts a set of
   queries in three conditions. A refresh is due, an area waited long enough,
   or the choices of a variable arrived. Section 5.2 states when a refresh is
   due.
5. The program waits for an event, and then it applies each event that waits.
   The wait is the smaller of 100 milliseconds and the value of
   `DashboardRuntime::time_until_refresh`. It is never less than 1 millisecond.
   A burst of keys therefore costs one frame. A key that stops the program
   stops it at once.
6. A set of queries runs on the async runtime of the program. `run_all` in
   `crates/thunderbox-dashboard/src/query.rs` runs one task for each panel,
   and it publishes one whole snapshot into a `watch` channel.

A set of queries is the whole group of queries that one refresh sends. These
records govern that way:

| subject | records |
|---|---|
| the rules of a library, and of the program that holds it | [0015](adr/0015-both-ways-into-another-program-are-in-scope.md), [0016](adr/0016-a-program-that-holds-a-dashboard-holds-four-rules.md) |
| the answers that a refresh keeps | [0018](adr/0018-a-refresh-keeps-the-answer-of-each-panel.md), [0027](adr/0027-a-dropped-panel-keeps-its-answer.md) |
| the limit of a query, and a task that ends with no answer | [0019](adr/0019-the-runtime-holds-one-query-to-a-limit.md), [0020](adr/0020-a-task-that-ends-with-no-answer-gives-an-error.md) |
| the area of the panels | [0021](adr/0021-a-new-area-waits.md), [0022](adr/0022-an-area-that-changes-no-point-limit-starts-no-set.md), [0028](adr/0028-the-caller-reports-one-area-as-a-size.md), [0029](adr/0029-the-runtime-asks-about-every-panel-until-an-area-arrives.md) |
| the jobs of one set | [0030](adr/0030-a-set-of-queries-holds-one-job-for-each-panel.md), [0045](adr/0045-the-panels-of-one-set-of-queries-run-at-the-same-time.md) |
| the tests of that way | [0032](adr/0032-each-rule-of-the-path-of-an-area-holds-a-test.md) |
| the input unit of a target | [0098](adr/0098-a-target-can-state-an-input-unit.md), [0099](adr/0099-a-target-can-state-an-input-unit-of-bits.md) |
| the decision to draw a frame | [0094](adr/0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [0101](adr/0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md), [0119](adr/0119-the-program-draws-a-title-bar-in-the-first-row.md), [0136](adr/0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md), [0176](adr/0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [0194](adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md), [0196](adr/0196-the-loop-reads-the-size-of-the-terminal-one-time-and-takes-each-later-size-from-a-resize-event.md) |
| the clock of the refreshes | [0114](adr/0114-a-refresh-follows-a-fixed-clock.md), [0136](adr/0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md) |

### 5.1 Facts of a frame

#### Rules of a frame

A frame is one complete draw of the cells of the screen. The program once drew
a frame on each wake, and nine frames of ten repeated the frame before them.
ratatui wrote no cell for such a frame, but each one still drew the whole
dashboard into a buffer. The program now draws a frame only when one of these
facts differs from the frame before it:

- The snapshot. The loop keeps one receiver of `DashboardRuntime::subscribe`
  and asks it `has_changed` on each wake. A comparison of the `Arc` by address
  is not safe. `DashboardRuntime::toggle_row` edits the snapshot in place while
  no other owner holds the `Arc`, and the address then stays the same.
- The size of the terminal. The loop reads the size one time, before the
  first wake, and it takes each later size from a resize event. crossterm
  gives a resize event when the signal `SIGWINCH` arrives. The loop first
  calls `event::poll` with a wait of zero, which starts the reader of
  crossterm, and it reads the size after that call. A resize between the start
  of the program and that read therefore still gives an event. Each read of
  the size opens the file `/dev/tty`. The read on each wake held 42 percent of
  the processor time of the program in the profile of ADR 0193. The draw of
  ratatui still reads the size for each frame, so each frame takes the true
  size. A terminal that sends no signal therefore shows the new size with the
  frame of the next second. `first_size` and `size_after` in
  `crates/thunderbox/src/lib.rs` hold the rule, and
  [ADR 0196](adr/0196-the-loop-reads-the-size-of-the-terminal-one-time-and-takes-each-later-size-from-a-resize-event.md) states the decision.
- An event that the loop applied, such as a key.
- The facts of the two rows of the program: the variables, the error of a
  variable, the fact that a set of queries waits, and the age of the numbers.
  The age takes the form that the status row shows, which is whole seconds
  after the numbers reach the age of 5 seconds. A raw duration differs on each
  wake, and the loop would then draw on each wake. The footprint of the
  program is a fact of the two rows as well. It is the text of the share of
  the processor and of the memory that the program takes. The status row shows
  it at its right end.
- The facts of the title bar: the text of the time range, the text of the time
  now, and the text of the load average. `OwnUsage` reads the load average and
  the two numbers of the footprint at most one time each second. It reads
  through `UsageReader` of the crate `thunderbox-source-sysinfo`, and only for
  a dashboard with a data source of the kind `sysinfo`. `UsageReader` and the
  sampler of the store both call `machine_load` in
  `crates/thunderbox-source-sysinfo/src/usage.rs`, so one rule decides which
  system has a load average (ADR 0198). The time now changes
  once each second, so the program draws at
  least one frame each second, also for a dashboard that never refreshes. The
  title and the refresh rate come from the dashboard, and they never change.

`Facts`, `RowFacts`, and `BarFacts` in `crates/thunderbox/src/lib.rs` hold
these facts in values that implement `PartialEq`, and `must_draw` compares them. The facts
borrow the variables, so a wake that draws no frame copies nothing. The loop
copies the variables only for a frame that it draws. The example
`crates/thunderbox-dashboard/examples/full_embed.rs` holds the same decision
for its own facts. Its line of text is one more fact.

Five rules follow:

- The loop applies each event that waits before it reads the snapshot. The
  next wake therefore draws a frame that shows the result of the whole burst.
- The function `apply_key` reads the snapshot again for each key. A key
  `Enter` that collapses a row panel changes the snapshot. The key `Tab` after
  it must skip the panels that the row panel hides now.
- The loop reads the age from the snapshot that it draws, so the frame shows
  the age of its own numbers.
- A wake that draws no frame still calls `set_panel_area`, `set_marker`, and
  `tick`. The program must wake at least ten times each second, so that the
  runtime starts a refresh and takes an area that waited. The wait of the loop
  is never zero, so the loop does not spin.
- A new input of a frame needs a fact of its own when it reads the clock. It
  also needs one when it changes with no event and no new snapshot. The doc
  comment of `Facts` lists the inputs that need none, and it gives the reason
  for each.

[ADR 0094](adr/0094-the-program-draws-a-frame-only-when-the-screen-can-change.md)
states the decision, and it records the designs that the project rejected.

One more rule delays a frame. The loop holds a frame while the answer of a set
of queries is near. An answer is near when a refresh is due now, and while a
set of queries runs that is younger than `FRAME_HOLD`, which is 100
milliseconds.
A refresh of a whole count of seconds starts at a whole second, and the time
now of the title bar changes at that moment. The hold puts the new second and
the new numbers into one frame. The loop holds no frame of a key, no frame of a
new size, and no first frame. `answer_age` and `holds_frame` in
`crates/thunderbox/src/lib.rs` hold the rule. While a set is that young, the
loop waits for a time equal to the age of the set, and `hold_wait` gives that
time. The example `full_embed` draws no clock, so it holds no such rule.
Section 5.2 gives the measurement, and
[ADR 0136](adr/0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md)
states the decision.

#### Method of the measurement

The method of the measurement, and the measurements of this change:

The tool `scripts/measure.py` makes each measurement of this section and of
section 5.2. It starts each program in a pseudo-terminal. A pseudo-terminal is
a terminal that a program simulates for another program. The tool builds
nothing, so build each program first. This command compares an older build
with the build of the workspace, three runs of each, in turns:

```
python3 scripts/measure.py --runs 3 \
    ../old/target/debug/thunderbox target/debug/thunderbox \
    -- dashboards/variables.toml
```

The text at the start of the script states each option.
[ADR 0183](adr/0183-one-script-of-the-project-measures-the-frames-and-the-processor-time-of-the-program.md)
records the decisions of the tool. The tool gives each program the file
`dashboards/variables.toml` in a pseudo-terminal of 110 by 32 cells. It sends
no key for 10 seconds. It then sends `q`, which opens the dialog of
[ADR 0156](adr/0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md),
and `y`, which stops the program. It counts each frame that the program ends
within those 10 seconds. It also counts the frames of the whole run, because
the dialog draws frames after the 10 seconds.

A frame ends with the sequence that resets the colours. The tool splits the
output at each copy of that sequence. A frame wrote no cell when it holds only
these sequences:

- `ESC [?2026h` and `ESC [?2026l`, which start and end the synchronized update
  of [ADR 0101](adr/0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md);
- `ESC [?25l`, the command that hides the cursor;
- a command that moves the cursor.

Any other frame wrote a cell. The first form of this rule did not name the two
sequences of ADR 0101, because it is older than that record. A tool that reads
the first form counts each frame after ADR 0101 as a frame that wrote a cell.

The tool reads the processor time of each program with `wait4` when the
program stops. That call returns the user time and the system time of that
child process alone, and it works the same way on macOS. The tool divides the
sum by the wall time of the run, which is the time that a clock shows. The call
`getrusage(RUSAGE_CHILDREN)` adds the time of every child that stopped, so a
tool that runs several programs from one process cannot use it. The tool runs
each program a stated number of times, and it alternates the programs. It
gives the median of each measure.

#### Measurements of the frames

The author of ADR 0094 measured this table before the project held the tool.
That method took the steps above with the key `q` alone. It read
`getrusage(RUSAGE_CHILDREN)` after each run. The build is a debug build, and
each number is the median of three runs.

| program | frames | frames that wrote no cell | frames that wrote a cell | processor time |
|---|---|---|---|---|
| before the change | 92 | 81 | 11 | 7.14 percent |
| after the change | 11 | 0 | 11 | 1.11 percent |

The tool ran the command above on 2026-12-16 with three debug builds:

- `c5efc4c`, the commit before ADR 0094;
- `0207e6c`, the commit of ADR 0094;
- `1489331`, the head of `main` on that day.

Each build used the release of Rust that the file `rust-toolchain.toml` of its
commit names. That release is 1.100.0 for the two older commits and 1.100.1 for
`1489331`. Each number is the median of three runs. The processor time compares
only with a processor time of the same machine.

| platform | program | frames in 10 seconds | frames that wrote no cell | frames that wrote a cell | frames of the whole run | processor time |
|---|---|---|---|---|---|---|
| macOS 26, Darwin 25.6.0, arm64, 10 processors, load average 2.18 to 3.53 | `c5efc4c` | 93 | 82 | 11 | 94 | 5.70 percent |
| the same | `0207e6c` | 11 | 0 | 11 | 11 | 1.18 percent |
| the same | `1489331` | 11 | 0 | 11 | 13 | 2.23 percent |
| Linux 6.8.0, aarch64, a virtual machine of Colima with 6 processors, load average 0.46 to 1.77 | `c5efc4c` | 92 | 81 | 11 | 92 | 5.78 percent |
| the same | `0207e6c` | 11 | 0 | 11 | 11 | 1.06 percent |
| the same | `1489331` | 12 | 0 | 12 | 13 | 2.42 percent |

The counts of the frames agree with the table of ADR 0094 on both platforms.
`1489331` uses about twice the processor time of `0207e6c` with the same input.
Nobody measured the cause.

The change keeps the screen quick to react. The option `--actions 5` of the
tool sends the key `Tab` five times. It then changes the window size five times
with `TIOCSWINSZ`, and the kernel then sends `SIGWINCH` to the program.
`TIOCSWINSZ` is the request that sets the size of a terminal, and `SIGWINCH` is
the signal that tells a program about the new size. The tool sends each action
at the middle of a second of the wall clock. The frame of a new second then
does not meet the action. The tool measures the time from each action to the
next frame. This command made the measurement of 2026-12-16:

```
python3 scripts/measure.py --runs 3 --seconds 15 --actions 5 \
    target/debug/thunderbox -- dashboards/variables.toml
```

The author of ADR 0094 ran the check twice, before the project held the tool.
The tool ran it three times on `1489331` on 2026-12-16, on the two platforms of
the table above. Each delay was shorter than 200 milliseconds:

| measurement | action | shortest delay | median delay | longest delay |
|---|---|---|---|---|
| ADR 0094 | the key `Tab` | 3.4 milliseconds | not measured | 17.2 milliseconds |
| ADR 0094 | a change of the window size | 4.7 milliseconds | not measured | 17.4 milliseconds |
| macOS, 2026-12-16 | the key `Tab` | 7.2 milliseconds | 7.6 milliseconds | 20.3 milliseconds |
| macOS, 2026-12-16 | a change of the window size | 7.6 milliseconds | 9.1 milliseconds | 23.8 milliseconds |
| Linux, 2026-12-16 | the key `Tab` | 7.9 milliseconds | 12.0 milliseconds | 24.1 milliseconds |
| Linux, 2026-12-16 | a change of the window size | 8.0 milliseconds | 13.5 milliseconds | 24.9 milliseconds |

#### Budget of allocations

Each frame of the panels has a budget of allocations. An allocation is one
request for memory on the heap. The heap is the memory that a program asks for
while it runs. The test file `crates/thunderbox-dashboard/tests/allocations.rs`
installs an allocator that counts each request. It counts the allocations of
one call of `DashboardView::render`, and the count of each frame must equal its
budget. A count above the budget returns an error, and so does a count below
it. The test counts three frames:

| frame | area of the panels | allocations | bytes, release 1.100.1 | bytes, release 1.88.0 |
|---|---|---|---|---|
| the scene `app` on 110 by 32 cells | 110 by 30 cells | 8,150 | 1,764,053 | 1,764,125 |
| the scene `app` on 200 by 60 cells | 200 by 58 cells | 15,178 | 4,568,711 | 4,568,783 |
| a panel of each kind on 110 by 32 cells | 110 by 30 cells | 3,545 | 631,325, before ADR 0194 | 634,565, before ADR 0194 |

The method of the test:

- The test builds the dashboard of the scene `app` from
  `crates/thunderbox/src/floc.toml` and the changes in
  `crates/thunderbox-dashboard/tests/app_scene.toml`.
  `scripts/record-demo.py` reads the same two files. The test also fixes the
  window, because the data of testdata follows the window.
- The test waits for the answers of the area of the panels. It then draws
  the view that the program draws, with the title padding and the marker of
  the dashboard.
- It draws each frame three times. The first draw of a new view gives a
  different count on each run, so the test counts the second draw. The third
  draw must give the same count.
- The allocator counts on the thread of the draw alone. The data sources
  answer on other threads.
- Each panel must stand on the screen and show data. A panel that shows
  `loading…`, `no data`, or an error makes fewer allocations.

The test does not count the title bar, the row of the variables, the status
row, or the bytes that ratatui writes to the terminal. It counts no time,
because a time changes with the machine. The bytes change with the release, so
the test holds no budget of bytes.

The counts of the table come from macOS arm64. A debug build and a release
build gave the same counts, and so did the two releases. The bytes of the
table come from the debug build. The workflow run 49656995251 passed the
first budgets on Linux x86_64 and on macOS, with both releases. Those budgets
were 8,481 and 15,406 for the scene `app`. The plain view of
`DashboardView::new` has no title padding and no marker. On the same Mac, it
made 8,240 and 15,189 allocations for the two frames of the scene `app` of that
time. The author of the request measured the same two counts on Linux x86_64.
[ADR 0176](adr/0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md)
states the decision. The table of the cores then left the built-in dashboard,
and the two counts of the scene `app` fell to 8,174 and 14,686
([ADR 0177](adr/0177-the-built-in-dashboard-shows-no-table-of-the-cores.md)).
The bar panel of the cores then left too. The count on 110 by 32 cells fell to
8,110, and the count on 200 by 60 cells rose to 15,089. The panels `memory`
and `network` became wider, and nobody measured the cause of the rise
([ADR 0179](adr/0179-the-built-in-dashboard-shows-no-bar-of-each-core.md)).
The column `cputime` of the list of the processes then raised the three counts
to 8,141, 15,162, and 3,527
([ADR 0180](adr/0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md)).
That column then became a column of numbers with the unit `duration`, and the
three counts rose to 8,150, 15,178, and 3,539
([ADR 0189](adr/0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md)).
The count of the rows above the view of a table panel then raised the third
count to 3,545. The two counts of the scene `app` stayed the same
([ADR 0194](adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md)). The bytes of the third frame of the table come from the
commit before that change. A probe of ADR 0194 counted the new size of each
`realloc`, so its bytes differ from the bytes of the table. With release
1.100.1, the probe measured 631,784 bytes before the change and 631,883 bytes
after it.

The test file `frame_pins.rs` beside it draws two whole frames. It compares each
cell with a pin, which is a stored form of the frame
([ADR 0215](adr/0215-a-test-compares-each-cell-of-two-whole-frames-with-a-pin.md)).

#### Synchronized update

Each frame lies between the start and the end of a synchronized update. This
is a mode of a terminal. The sequence `ESC [?2026h` starts it, and
`ESC [?2026l` ends it. A terminal that knows the mode keeps the last complete
screen, and it shows the new screen when the mode ends. A frame needs this
rule because the standard output of Rust holds a buffer of 1024 bytes. The
largest frame of the measurement below held 9,081 bytes, so it reached the
terminal in nine writes or more.

The type `SynchronizedUpdate` in `crates/thunderbox/src/lib.rs` holds the
rule. `begin` queues the start. `Drop` writes the end and flushes the writer.
The end therefore reaches the terminal when a draw returns, when it returns an
error, and when it panics. `draw_frame` makes the guard, so a wake that draws no frame
writes no byte. The example `full_embed` holds a copy of the type, because the
libraries hold no code that controls a terminal. Its function `draw_wake`
makes the guard only for a wake that draws a frame, and the loop of the example
calls it. Four tests of the example call `draw_wake` too. They check a wake
that draws a frame, a wake with no change, a draw that returns an error, and a
draw that panics. On a panic, the hook of ratatui restores the terminal before
the guard writes the end.
[ADR 0101](adr/0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md) states the decision.

The measurement ran the program for 10 seconds in a pseudo-terminal of 110 by
32 cells. Before the change it wrote 37,957 bytes in 10 frames, with 0 starts
and 0 ends, and its largest frame held 9,081 bytes. After the change it wrote
36,228 bytes in 10 frames, with 10 starts and 10 ends, and its largest frame
held 9,086 bytes. Each frame holds 16 more bytes. The data of a run also
changes the size of each frame, so the two largest frames differ by 5 bytes
and not by 16. Nobody measured a half frame on a screen, so the fault is
inferred.

### The cost of the store file

A write appends the samples of one minute to the file of the day. The section
"Measurements" of
[ADR 0232](adr/0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md)
holds its cost. The rest of this section measures an older release, which wrote the
whole store at each write.

The tool above measured the store file of
[ADR 0185](adr/0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
on 2026-12-16 with release builds and the built-in dashboard, three runs of 75
seconds each. The build before the change took a median of 1.36 percent of one
processor, and the build of the change took 1.44 percent. The same build with
`--no-store` took 1.66 percent, and with a store file 1.99 percent. The load
average of the machine was 30 to 105, and the runs of one program spread by up
to 0.48 points. The tool therefore cannot resolve the cost of the file. One
write of a store of 1 hour of 56 series takes about 15 ms, which is about 0.03
percent of one processor each minute. One write of 24 hours takes about 0.26 to
0.6 seconds, which is about 0.4 to 1 percent. The built-in dashboard keeps 24
hours since [ADR 0187](adr/0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md). A probe with values of more
noise took 1.6 seconds for one write of 24 hours of 56 series, which is about
2.7 percent of one processor. The write holds no lock while it encodes, so the
draw loop and the collector do not wait for it.

### The functions that use the processor time

The tool above measures the processor time of a whole run. The tool
`scripts/profile.py` tells which function uses that time. A profiler is a
program that stops another program many times each second and records the
stack of each thread. The tool runs one of three profilers: xctrace or samply
on macOS, and perf or samply on Linux. It starts the program in a
pseudo-terminal with the runner of `scripts/measure.py`. It writes the
processor share and the count of context switches. It then writes the top
functions by self time and by total time, for the whole program and for each
thread.

The loop of this section waits for most of each second. A profiler that counts
each sample would therefore put most of the time on a wait call, such as
`kevent` or `epoll_wait`. The tool gives each sample its processor time
instead, so a thread that waits gets no share. samply on macOS still puts a
large share on a wait call, and the report then writes a note.
[Find where the program spends its processor time](processor-time.md) gives
the commands, and
[ADR 0193](adr/0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md)
records the decisions.

### A signal stops the loop

The program registers a handler for `SIGHUP`, `SIGINT`, `SIGQUIT`, and
`SIGTERM` before it changes the terminal. A handler is a function that the
system calls when a signal comes. Each handler only sets a flag. The type
`Signals` in `crates/thunderbox/src/stop.rs` holds the flags. `draw_loop` calls
`stop::end_of_wake` at the end of each wake. The loop then ends as a key that
stops the program ends it, and `run` restores the terminal. The exit code is
128 plus the number of the signal, and a stop by a key returns 0. A signal asks
nothing, also while the dialog of section 10 shows. A second signal of the same
kind ends the process at once. The example `full_embed` holds no such handler,
because a signal belongs to the process of the program that embeds the crate.
[ADR 0151](adr/0151-the-program-restores-the-terminal-when-a-signal-stops-it.md)
states the decision.

After the restore of the terminal, `run` writes the new samples of section 9 one
last time. A stop by a key, a stop by a signal, and an error of the loop all
reach that write. A second signal ends the process before the write.
[ADR 0185](adr/0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
states the rule.

### 5.2 The clock of the refreshes

The runtime holds the moment when the interval starts the next refresh. The
type `Due` in `crates/thunderbox-dashboard/src/runtime.rs` holds that moment,
and the interval selects one of two clocks. A steady clock is a clock that
counts the time that passes, and that no person can set. The wall clock is the
clock of the machine that tells the time of day.

An interval that is not a whole count of seconds follows the steady clock. The
runtime starts the first refresh one interval after it starts. After a refresh
that the interval started, the next moment is one interval after the last due
moment. It is not one interval after the wake. A late wake therefore delays one
refresh and no later refresh. A wake that comes more than one interval late
starts one refresh. The next moment is then the first moment of the same clock
that lies after the wake.

A refresh that another event started sets the steady clock again. These events
start such a refresh when they cost a set of queries:

- the key `r`;
- a new value of a variable;
- a new time range;
- a new marker;
- a new area;
- a collapsed row.

The next refresh is then due one interval after that start. The runtime held
this rule before the fixed clock, and the fixed clock keeps it.

An interval that is a whole count of seconds follows the wall clock. Each
refresh is due at a moment that is a whole multiple of the interval after the
Unix epoch. The Unix epoch is the start of the year 1970 in UTC. An interval of
5 seconds is therefore due at the seconds 0, 5, 10, and so on of each minute.
These rules hold for that clock:

- The first set of queries runs when the runtime starts. The next refresh is
  due at the first such moment after that start.
- A late wake starts the refresh, and the next refresh is due at the first
  such moment after that wake.
- A set of queries that another event started does not move the due moment.
- The due moment is never later than the first such moment after the present
  moment. A wall clock that jumps forward therefore starts one refresh. A wall
  clock that jumps back starts none, and the runtime then waits no longer than
  one interval.

`tick` compares the wall clock in whole milliseconds, so a refresh never
starts before its whole second. The type `Moment` holds one moment of each
clock. `tick_at`, `time_until_refresh_at`, and `new_at` take a `Moment`, so a
test drives both clocks with no wait.
[ADR 0136](adr/0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md)
states the decision.

`DashboardRuntime::time_until_refresh` returns the time until the next due
moment. It returns `None` for a dashboard with no interval, and while a set of
queries runs, because `tick` starts nothing then. The function `wait_of` in
`crates/thunderbox/src/lib.rs` chooses the wait of the loop from that value.
`full_embed` holds a copy of that function.

The measurement ran `dashboards/variables.toml` for 60 seconds in a
pseudo-terminal of 110 by 32 cells. It recorded the time of each frame, and it
ignored the first gap, which holds the start of the program.

| build | loop | smallest gap | largest gap | mean gap | processor time |
|---|---|---|---|---|---|
| debug | before | 1,016 ms | 1,061 ms | 1,026.7 ms | 0.544 s |
| debug | after | 959 ms | 1,041 ms | 1,000.1 ms | 0.518 s |
| release | before | 1,008 ms | 1,063 ms | 1,022.6 ms | 0.122 s |
| release | after | 954 ms | 1,043 ms | 1,000.1 ms | 0.111 s |

The mean gap fell to the interval. The smallest and largest gaps of the after
runs come from the time at which the measurement reads the pseudo-terminal. One
late read makes one short gap and one long gap, and the two gaps sum to about
2,000 milliseconds. The option `--frames` of `scripts/measure.py` writes the
time of each frame, so a person can read each gap again with
`--seconds 60 --runs 1 --frames`. [ADR 0114](adr/0114-a-refresh-follows-a-fixed-clock.md) states
the decision.

A later measurement ran the same dashboard for 10 seconds with the method of
section 5.1. It also recorded the time of the wall clock at which each frame
arrived, and the rows that each frame wrote. A frame that writes row 1 changes
the time now of the title bar. A frame that writes a row between the first row
and the last row changes the numbers of a panel. Each number is the median of
three runs of a debug build. Each run started only when the load average of one
minute was below 8. The load average at the start of these runs was 4.70 to
7.52 on 10 cores.

| program | frames | time from the whole second to the frame of the time now | time from the whole second to the frame of the new numbers | processor time |
|---|---|---|---|---|
| before ADR 0136 | 21 | 58 ms | 208, 438, and 643 ms in the three runs | 2.31 percent |
| after ADR 0136 | 12 | 11 ms | 11 ms | 1.19 percent |

Before ADR 0136, the time now and the numbers changed in two frames of each
second. After it, one frame holds both. Two of the 12 frames belong to the
start of the program.

The command of section 5.1 also gives these two times. For each run, the tool
writes the median time from the whole second to each frame that writes row 1.
It also writes the median time to each frame that writes a row of a panel. The runs of 2026-12-16 of
section 5.1 gave these medians for `1489331`:

| platform | time from the whole second to the frame of the time now | time from the whole second to the frame of the new numbers | processor time |
|---|---|---|---|
| macOS, the platform of section 5.1 | 21.1 milliseconds | 21.8 milliseconds | 2.23 percent |
| Linux, the platform of section 5.1 | 20.8 milliseconds | 21.9 milliseconds | 2.42 percent |

The new second and the new numbers still reach the screen in one frame. The
time from the whole second is about 10 milliseconds longer than the 11
milliseconds of ADR 0136. Nobody measured the cause.

## 6. How a panel draws

`thunderbox-widgets` holds one renderer for each kind of panel:

| kind | renderer | what it draws |
|---|---|---|
| `timeseries` | `TimeSeriesPanel` | a chart of values against time |
| `stat` | `StatPanel` | one large number for each series |
| `gauge` | `GaugePanel` | a meter, with the range written out in a row below the bar, unless the panel states `range_row = false` |
| `bargauge` | `BarGaugePanel` | one named bar for each series |
| `table` | `TablePanel`, which is a `SheetPanel` with the row rule `Recent` | the columns of the frames |
| `top` | `TopPanel`, which is a `SheetPanel` with the row rule `Ranked` | the rows of the frames, in order by one column |
| `grid` | `GridPanel` | one cell of small parts for each value of a label |
| `strip` | `StripPanel` | several charts against time, one above the other, with one column for each value axis |
| `row` | `RowPanel` | the line of a row panel, which shows no data |

Each renderer that shows data takes a title, the data, a theme, and a
`PanelOptions` value. The theme holds the style of each heading. The field
`title` styles the title of a panel and the title of a row panel. The field
`header` styles the header row of the table panel and of the top panel. The
default theme makes both bold. A panel adds no modifier of its own
([ADR 0110](adr/0110-the-title-of-a-panel-and-the-header-of-a-table-are-bold.md)).
The fields `bar_text_dark` and `bar_text_light` of the theme state the two
colours of the number of a gauge on the filled part of the bar.
`Theme::bar_text_for` picks one of them by the luminance of the colour of the
bar. `GaugePanel::restyle_label` decides the colour of each cell of the number
by itself
([ADR 0134](adr/0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md),
[ADR 0145](adr/0145-the-text-on-a-gauge-bar-is-dark-or-light-by-the-colour-of-the-bar.md)).
The arm `PanelKind::Gauge` of `DashboardView::render_panel` gives
`Panel::draws_range_row` to `GaugePanel::show_range`. A gauge that states
`range_row = false` therefore draws no range row, and the bar takes that row.
The full screen draws the panel through the same arm
([ADR 0199](adr/0199-a-gauge-can-hide-its-range-row-and-give-the-row-to-the-bar.md)).
The measurement: `scripts/mutate.py` caught 5 of the 6 mutants of
`docs/contributor/mutants/0199-the-range-row-of-a-gauge.toml`. The sixth
changes no output, and the file expects it to be missed. The allocations of
each frame of `crates/thunderbox-dashboard/tests/allocations.rs` did not
change. The picture `docs/media/range_row.gif` holds 9,263 bytes.
The field `title_padding` of the theme states the padding on each side of the
title of a panel. The function `panel_block` is the one place that draws it.
The program and the example `full_embed` copy the field of the dashboard into
the theme of the view
([ADR 0112](adr/0112-the-title-of-a-panel-can-have-padding-on-each-side.md)).
The type `TitlePadding` holds the forms `None`, `Space`, `Corners`, `Square`,
and `Text`. The form `Corners` takes its characters from the border type of the
panel. The form `Square` takes its characters from a plain border
([ADR 0116](adr/0116-a-panel-title-can-stand-between-square-corners-and-the-built-in-dashboard-uses-round-corners.md)).
`crates/thunderbox-widgets/src/panel.rs` holds the parts
that those renderers share: the border, the three states that a panel reports,
the step that reduces a column, and the step that cuts a name to a width.
`crates/thunderbox-widgets/src/sheet_panel.rs` holds the struct `SheetPanel`,
which is the one widget of the table panel and of the top panel. `TablePanel`
and `TopPanel` are two names of that struct with two row rules. The rule of the
table panel is `collect` in `table.rs`, and the rule of the top panel is `rank`
in `top.rs`. One `render` calls the rule, and it adds the note of the hidden
rows to the border as a bottom title
([ADR 0174](adr/0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md)).
`crates/thunderbox-widgets/src/table.rs` holds the layout of a sheet, which the
table panel and the top panel share. Each column of that sheet takes an equal
share of the width of the panel, and the text of a cell never changes a width.
A column of numbers stands at the right of its cells. A column of text stands at
the left, unless its configuration states `align_right`. The header of a column
stands at the same side as its values
([ADR 0181](adr/0181-a-column-of-text-can-stand-at-the-right-with-its-header.md)).
`crates/thunderbox-widgets/src/order.rs` holds the order of the rows that a
key of the sort chooses. `compare` puts the largest number and the newest time
first. It puts a text in the order of its code points, and a row with no value
last.
`step_from` gives the next column of a key, and it passes through the order of
the data on a table panel. The header of each sortable column keeps one cell
for the arrow `▼` or `▲`, so no width depends on the order
([ADR 0188](adr/0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)).
`crates/thunderbox-core/src/lift.rs` holds the lift of the lazy order of the
program btop. A column that states `lift_by` in its configuration names the
column that lifts its rows. `rank` of `crates/thunderbox-widgets/src/top.rs`
puts the rows in order first, and it then calls `Lift::apply`, which moves the
busy rows up to the top in place. The table panel lifts no row, and a
reversed order lifts no row. The field `lift` of a top panel holds the two
limits. The field `threshold_columns` names more columns that take the
thresholds of the panel
([ADR 0195](adr/0195-the-list-of-the-processes-shows-the-share-over-the-life-and-sorts-by-the-lazy-order-of-btop.md)).
`compare_in` of `order.rs` gives the reverse order of each column, with a row
that holds no value still last ([ADR 0202](adr/0202-the-key-i-reverses-the-order-of-a-table-panel-or-a-top-panel.md)).
`crates/thunderbox-widgets/src/cells.rs` holds the planner that places equal
cells in an area. The planner draws nothing. It takes the area and the count of cells. It
also takes the smallest width and the height of one cell. It takes the gap between
two cells of a row, the gap between two rows, and the order.
It takes the limits of the columns and of the rows, and the choice of the count
of columns. The choice `Fewest` takes the fewest columns that show every cell,
and the grid panel uses it. The choice `Widest` takes as many columns as fit,
and the stat panel uses it. In column order with the choice `Fewest`, the planner balances
the columns when every cell fits: it uses the fewest rows that hold every cell in the chosen
count of columns ([ADR 0132](adr/0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md)). The planner returns the rectangle of each cell that fits, the
count of the cells that do not fit, and the row of the note. The stat panel uses
the planner for the shape of its grid. The stat panel keeps its own rule for the
size of a tile: it shares each spare cell across the tiles, so the tiles cover
the whole area and differ by one cell. The planner gives every cell the same
size, so the stat panel does not use the rectangles of the planner.
`crates/thunderbox-widgets/src/bar.rs` holds the text of a bar in the four forms
of [ADR 0115](adr/0115-a-bar-gauge-can-draw-thin-bars-in-the-middle-of-its-row.md),
and the track. The bar gauge panel and the bar part of the grid panel both call
these functions. The two panels therefore draw the same cells for the same
number and the same width ([ADR 0121](adr/0121-a-part-of-a-grid-can-draw-a-bar-and-the-built-in-panel-cores-is-a-grid.md)).
`crates/thunderbox-widgets/src/smallchart.rs` holds the small chart, which is
the wrapper of ADR 0008 for one series. The chart has no axis, no label, and no
legend, so the plot fills the whole area, and the area can be one row high. It
takes the points, optional limits, a colour, and a marker. A hole in the data
draws no dot, and a hole that leaves no column of dots empty draws no gap
([ADR 0227](adr/0227-a-hole-that-leaves-no-column-empty-draws-no-gap.md)). The marker `Block` and the two line markers hold one level in a
row. A chart of one row with one of them draws the bar characters. The marker
`Block` draws `▄` and `█`, and the line markers draw the eight bars from `▁` to
`█`. The stat panel draws its own small chart with the same bar code, `draw_bars`.
That function gives each number a bar, so a blank cell holds no data
([ADR 0212](adr/0212-a-small-chart-draws-a-bar-for-each-number.md)).
The grid panel uses the wrapper.
`Series` of the same file puts the points on the columns of the chart, and
`Series::cells` gives what each cell shows. A chart with a window puts each
point on the column of its moment, so it shows the whole window across its
width. A chart with no window draws the most recent points that fit the width.
[ADR 0155](adr/0155-a-small-chart-draws-the-whole-window-across-its-width.md)
records the rule. The chart moves by whole cells, so each cell keeps the
colour of its value while the window moves
([ADR 0158](adr/0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md)).
`crates/thunderbox-widgets/src/grid.rs` holds the grid panel. It makes one cell
for each value of one label. A cell is one row of parts: a label, a chart, a
bar, and a value. The panel joins the series of several targets by that label. It
takes the name of the target of each frame as a list beside the frames. The
view of `thunderbox-dashboard` builds that list from the field `Frame::target`,
and it builds the parts from the field `Panel::parts` with `GridPart::from_part`.
The panel asks the planner for the place of each cell, in the order of rows or in the
order of columns. The widths of the parts follow the rule of the columns of a table:
`share_weighted` of `table.rs` gives a fixed part its width. It gives the flex
parts a share of the rest, in the ratio of their weights. Each flex part
takes its `min_width` at the least. A part with `min_width = 0` can take no
cell, and it then takes no gap ([ADR 0118](adr/0118-a-part-of-a-grid-can-state-its-smallest-width.md)).
A bar with `min_width = 0` also takes no cell when its share is under 3 cells.
`spread_widths` removes such a bar and shares the room again
([ADR 0146](adr/0146-a-bar-of-a-grid-that-is-too-thin-leaves-the-cell.md)). [ADR 0106](adr/0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md)
states the rules.
The field `Panel::border` holds a `GridBorder`, which `crates/thunderbox-dashboard/src/view.rs`
gives to the grid panel. The function `geometry` of `grid.rs` is the one place
that turns the border into five values: the area of the grid, the gap of the
columns, the gap of the rows, the height of a place, and the frame. The planner
reads those values. A line between two columns is a gap of 3 cells, and a line between two
rows is a gap of 1 row. A box is a place of 3 rows, so the planner takes the
smallest width of a cell plus 2. The functions `draw_lines`, `draw_joins`, and
`draw_frame` draw the lines, the tees, the frame, and the boxes after the panel
draws its cells. A line between two columns stops after the last row that holds a
cell, unless the border has `join` or `outer`
([ADR 0131](adr/0131-a-line-between-two-columns-of-a-grid-stops-after-the-last-row-of-cells.md)).
[ADR 0125](adr/0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md)
states the other rules.

[ADR 0007](adr/0007-the-settings-of-a-panel-win-over-the-column.md) states how
the settings of a panel and the configuration of a column combine.
`PanelOptions::format_for` is the one place that applies that rule. It returns
a `NumberFormat`, which holds the unit, the decimal places, the scale, the short
form, and the form in bits of a number. Every panel writes a number with that value.
[ADR 0097](adr/0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md)
states the scale and the form of a count of bytes.
[ADR 0189](adr/0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md) states the unit `duration`, which writes a number of seconds
as `H:MM:SS`. It is the one unit that ignores the decimal places.
`NumberFormat::reads_decimals` returns `false` for it, so a table panel builds
no shorter form of its number.
[ADR 0100](adr/0100-a-panel-can-show-a-count-of-bytes-in-bits.md) states the
form in bits. A column stays in bytes, and the panel multiplies each number by
`BITS_IN_A_BYTE` when it writes the number. `PanelOptions::bounds_for` and
`PanelOptions::color_for` read the limits of the panel in bits, and they leave
the limits of the column in bytes.
`PanelOptions::color_for` is the one place that gives a number its colour. A
panel that states a gradient takes the colour of the gradient at the value, in
the range that `PanelOptions::bounds_for` returns. Every other panel takes the
colour of the threshold that the value reaches. Each panel that shows a number
calls that method, so one rule holds for all five kinds.
[ADR 0108](adr/0108-a-gradient-can-colour-a-number-by-its-value.md) records
that rule. A table panel and a top panel give each column the range of its
entry of the field `ranges`: `with_range` of `table.rs` copies the options of
the column and puts the two numbers of the entry in the place of `min` and
`max`. The gradient of a top panel colours the column of its field `sort`.
`rank` of `top.rs` also gives the gradient, with no stated level, to each
other column that `ranges` names. A key of the sort moves no colour
([ADR 0208](adr/0208-a-table-panel-and-a-top-panel-give-each-column-its-own-range-of-the-gradient.md)).
[ADR 0008](adr/0008-draw-each-chart-through-a-wrapper-of-the-project.md) states
the wrapper that each chart must use, and that the code does not use yet.

A time series panel, a strip panel, and a row panel never call
`PanelOptions::color_for`, so they draw no colour of a threshold.
`Dashboard::validate` therefore returns an error for a `[[panel.threshold]]`
table on each of the three.
[ADR 0200](adr/0200-the-program-rejects-a-threshold-on-a-time-series-panel-a-strip-panel-or-a-row-panel.md)
records the rule. A probe drew each kind with and without one threshold, and 0
cells of the three kinds changed. The other five kinds changed 23 to 638 cells.
A scan of 156 texts of TOML of the repository found no such threshold before the
change. Each of the 5 mutants of the record gave the result caught. The picture
`docs/media/threshold_chart.gif` holds 2,758 bytes.

A row panel draws no number, so it reads none of the fields `unit`, `decimals`,
`scale`, `short`, `bits`, `min`, and `max`. Only a stat panel, a gauge panel,
and a bar gauge panel call `reduce_frames`, so only they read the field
`reduce`. `Dashboard::validate_ignored_fields` returns an error for each such
field on each other kind, before each other check of a field. The field
`Panel::reduce` is an `Option<Reduce>`, so the check also sees the step `last`.
`Panel::reduce_in_effect` gives each widget the step, or `last` for no step.
[ADR 0205](adr/0205-the-program-rejects-a-field-of-a-number-on-a-row-panel-and-the-field-reduce-on-a-panel-that-reduces-no-column.md)
records the rule and decides the question of
[ADR 0201](adr/0201-a-row-panel-and-a-chart-accept-fields-that-they-ignore.md).

A chart draws each point with a marker. A terminal cell holds one character, and
some characters divide the cell into smaller parts. This document calls each
such part a sub-cell.

`thunderbox-core` holds the type `Marker`, because the dashboard file states it.
`thunderbox-widgets` exports the type again. It also holds the two rules that
need `ratatui-core`. The top level of the file states the marker of
the dashboard, and a time series panel can state a marker of its own. The view
and the runtime both choose the marker of a panel with the same rule: the marker
of the panel, else the marker of the dashboard. The key `m` changes the marker of
the dashboard alone.
[ADR 0138](adr/0138-the-dashboard-file-can-state-the-marker-of-a-chart.md)
records the rule.

A stacked chart draws with braille in place of a line marker, and
`Marker::for_chart` holds that rule. `TimeSeriesPanel::marker_of` and
`DashboardRuntime::marker_of` both call it, so the drawn chart and the point
limit agree. A strip panel gives its charts one grid of time. One stacked chart
therefore gives every chart of the strip the grid of braille, and
`StripPanel::grid_marker` holds that rule for the renderer.
`Panel::draws_a_stack` holds it for the runtime.
[ADR 0210](adr/0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md)
records the rules.

| marker | sub-cells in one cell | note |
|---|---|---|
| `Braille` (default) | 2 across, 4 down | Most fonts hold these characters. |
| `Octant` | 2 across, 4 down | No space separates two cells, but fewer fonts hold these characters. |
| `HalfBlock` | 1 across, 2 down | Every font holds these characters. |
| `Block` | 1 across, 1 down | For a plain terminal. |
| `Line` | 1 across, 1 down | A line of the arc characters `─ │ ╭ ╮ ╯ ╰`, with no fill. |
| `HeavyLine` | 1 across, 1 down | A line of the heavy characters `━ ┃ ┏ ┓ ┛ ┗`, with no fill. |

The two line markers do not draw through ratatui. `TimeSeriesPanel::render_line`
in `crates/thunderbox-widgets/src/timeseries.rs` lets `Chart` draw the border,
the axes, the labels, and the legend, as ADR 0008 asks. It then writes the
characters of each series into the cells of the plot. `levels`, `line_cell`,
and `draw_line` in `crates/thunderbox-widgets/src/linemarker.rs` hold the rules.
`line_cell` chooses the character of one cell from the rows of two columns that
follow each other, and it draws nothing.
[ADR 0123](adr/0123-a-chart-can-draw-its-line-with-box-drawing-characters.md)
records the rules. A small chart of a stat panel or of a grid panel draws bars with
a line marker, and no line
([ADR 0212](adr/0212-a-small-chart-draws-a-bar-for-each-number.md)).

A chart of one series can colour each cell by its height. The field `gradient`
of a panel states the colours, the levels, and the blend. A `Dataset` of ratatui
holds one style for all of its points, so a point cannot take a colour of its
own. The panel therefore draws the chart through ratatui, and it then changes
the colour of each data cell. It finds the data cells in scratch buffers, as the
chart of several series does. `thunderbox-core` holds the rule that selects the
colour of one value, in `AxisGradient::color_at`, and it holds no type of a
terminal.
[ADR 0102](adr/0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md)
states the rule.

A chart with fewer rows of cells than the gradient holds colours keeps the hot
colours. `AxisGradient::color_of_short_plot` holds that rule, and `row_colour`
of `timeseries.rs` selects between the rules.
[ADR 0109](adr/0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md)
states the rule.

A gradient of steps that states no level gives each colour the same count of
rows. The rows that remain go to the hottest colours, one row each.
`AxisGradient::color_of_shared_rows` holds that rule, and `row_colour` asks it
after the rule of a short plot. A gradient that states its levels and a blend
keep the colour of the value at the middle of each row.
[ADR 0216](adr/0216-the-rows-of-a-chart-that-remain-go-to-the-hottest-colours.md)
states the rule.

A diverging chart holds a zero line in the middle of its plot. A target of the
dashboard file states `below = true`, and the runtime writes that fact into
`FieldConfig::below` of each series of the answer (`mark_below` in
`query.rs`). The runtime changes no number. The time series panel mirrors each
such series, and it draws the chart through the same code as each other chart.
The module `diverging.rs` of `thunderbox-widgets` holds the arithmetic, and it
draws nothing: the rows of each side, the end of each side, the place of a
value, and the text of each label. The axis of such a chart counts in rows of
dots. Each side holds a row of dots of its own for the value 0, so the two
sides share no cell. The chart needs the count of the rows of its plot first,
so it draws two charts more than a chart with no zero line.
[ADR 0111](adr/0111-a-chart-can-draw-some-series-below-a-zero-line.md) states
the rules.

A stacked chart draws each series on top of the sum of the series before it. A
panel states `stack_series = true`, and `view.rs` passes `Panel::stacks` to the
chart. The module `bands.rs` of `thunderbox-widgets` holds the arithmetic, and
it draws nothing. `bands::stack` adds the series at each moment where one
series holds a point. The functions `dots_of` and `symbol_of` read and write
the dots of a symbol. `dot_owners` and `column_owners` choose the band of each
dot and the colour of each cell. `TimeSeriesPanel::plot` puts the sums in
place of the series (`stack_plot`) before the grid of time. `render_stacked`
then draws the area of each band into a scratch buffer, and `Stack::paint`
writes each cell. A cell of braille holds one colour, so a thin band takes a
cell of its own where the column has room for it. The stack draws `n + 3`
charts for `n` series, and no chart of the lines.
[ADR 0140](adr/0140-a-chart-can-stack-its-series.md) states the rules.

The chart of ratatui draws no area for a segment that lies wholly past an end
of the plot. `Plot::cut_to_the_axis` therefore cuts the upper edge of each area
to the ends of the axis before the panel gives the points to ratatui. A point
past an end moves onto that end, and a line that crosses an end gets a point
where it crosses. The end that the base of the area lies on keeps each point
past it. The panel cuts each area of a stacked chart, of a filled chart, and
of a filled diverging chart, and it cuts no line.
[ADR 0192](adr/0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md) states the rules.

A time series panel can write its legend in the top border of its panel. The
field `legend` of a panel selects the place, and `ChartLegend` of
`thunderbox-core` holds the three values: the box of ratatui, the border, and
no legend. `view.rs` passes the field to `TimeSeriesPanel::legend`.
`TimeSeriesPanel::draw_border_legend` writes the legend after each other step
of the panel. The module `legend.rs` of `thunderbox-widgets` holds the rules,
and it draws nothing. `border_legend` places the legend in the cells of the
line that the title and its padding leave, after one cell of that line. It
takes the first form that fits. `forms` of `legend.rs` holds the order of the
forms: each level of the names with the values, then each level without the
values. `entry_spans` writes the entries of one form, and the header row of a
strip chart calls `forms` and `entry_spans` too. `legend_padding_texts` of `panel.rs` gives the
padding on each side of the legend, in the style of the padding of the title.
`TimeSeriesPanel::border_entries` lists the upper side of a diverging chart
first.
[ADR 0159](adr/0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md)
states the rules.

The field `legend` of a target holds one name or a list of names, from the
longest to the shortest. `Target::legend` of `thunderbox-core` holds the list,
and `Dashboard::validate` measures each name with the crate `unicode-width`.
`legend::apply_names` builds the display name from the first pattern, and each
shorter name into `FieldConfig::short_names`. The runtime calls it in
`run_panel`. A time series panel copies the list into `Series::shorter` and
`LegendEntry::shorter`, and `LegendEntry::name_at` returns the name of one
level. The box of ratatui and every other panel read the first name alone.
[ADR 0165](adr/0165-a-series-can-state-shorter-forms-of-its-legend-name.md)
states the rules.

Each value of the legend in the border takes a width that the chart plans
before the data arrives. Each value of the header of a strip chart does too.
`TimeSeriesPanel::value_width` passes the range of
`TimeSeriesPanel::known_values` to `plan_number_width` as `Known::Range`, or the
format alone when no range is known. The range reads the fields `min` and `max`
and the limits that the columns declare, and it reads no value of the data.
`widest_in_range` of `plan.rs` writes a short list of values of the range with
the real format, and it returns the widest text. `NumberFormat::letters` of
`value.rs` gives that list the factor of the bits and the size of each letter.
`fit_number` of `plan.rs` writes each value in its width, with spaces at its
left, or `MISSING` when the value is wider. `legend_entries` and
`legend_total` call it, so `forms`, `border_legend`, and `header` measure each
form at the planned widths. The form therefore stays the same at each refresh.
[ADR 0166](adr/0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md)
states the rules.

A time series panel can write the values of its legend in the border as whole
numbers. The field `legend_decimals` of `Panel` holds the number of decimal
places, and `view.rs` passes it to `TimeSeriesPanel::legend_decimals`. The
method `TimeSeriesPanel::legend_format` takes the format of the axis of values
and replaces its `decimals` with that number. `legend_entries`,
`legend_total`, and `value_width` read that format, so each value and its
planned width agree. `planned_width` of the label column keeps the format of
the axis. The rule of the number is the rule of `NumberFormat` for
`decimals = Some(0)`: `scaled_down` of `value.rs` takes the next letter when
the rounded number reaches 1000, and `NumberFormat::widest_label` plans 3
digits. [ADR 0173](adr/0173-a-panel-can-write-its-legend-values-as-whole-numbers-of-at-most-three-digits.md)
states the rules.

A strip panel draws several charts, one above the other, inside one border.
`crates/thunderbox-widgets/src/strip.rs` holds `StripPanel` and `StripChart`.
Each chart is a `TimeSeriesPanel` with no border and no legend
(`TimeSeriesPanel::border`). Only the last chart draws the axis of time
(`TimeSeriesPanel::time_axis`). The panel lays out its charts first, and it
measures each chart that it draws with `measure_label_width_in`. That method
returns the planned width of the chart. The panel gives the widest width to
every chart through `label_width`, so the line of each value axis stands in
one column. A chart that does not fit gives no width
([ADR 0161](adr/0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md)).
The function `rows` gives each chart a header row and its plot rows. The
function `columns` gives the first column of each plot and the column of the
line. Each chart finds its frames by the name of each target. The module
`crates/thunderbox-core/src/strip.rs` holds the list `[[panel.chart]]`, and
`StripChart::fields_in` gives a chart each field that it leaves out from the
panel. The view builds the panel in `DashboardView::strip`, and
`label_widths` measures it for the rule `align = "column"`.
[ADR 0149](adr/0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) states the rules.

## 7. The layout of the grid

A dashboard places each panel on a grid of 24 columns. The rows of the grid
belong to the dashboard, and the renderer scales them onto the height of the
area. `crates/thunderbox-dashboard/src/grid.rs` holds that arithmetic, and both
the renderer and the runtime read the function `places`. The two parts therefore
agree about the size of each panel.

| subject | records |
|---|---|
| the width of each panel, and its point limit | [0023](adr/0023-each-panel-asks-for-the-points-of-its-own-width.md), [0138](adr/0138-the-dashboard-file-can-state-the-marker-of-a-chart.md), [0210](adr/0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md) |
| the rows of the grid | [0025](adr/0025-the-rows-of-the-grid-belong-to-the-dashboard.md) |
| a panel that the renderer drops | [0024](adr/0024-a-panel-that-the-renderer-drops-asks-for-nothing.md), [0026](adr/0026-panel-state-gains-no-fourth-variant.md), [0031](adr/0031-a-snapshot-waits-in-a-third-case.md) |
| a stack of charts | [0039](adr/0039-a-stack-of-charts-can-share-one-width.md) |
| several charts inside one panel, with one column for each value axis | [0149](adr/0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) |
| row panels | [0050](adr/0050-a-row-panel-holds-panels-by-their-place.md), [0051](adr/0051-a-row-panel-takes-one-line.md), [0052](adr/0052-the-runtime-owns-the-collapse.md), [0053](adr/0053-a-panel-that-appears-costs-a-set-of-queries.md) |
| the full screen, on which one panel fills the whole area | [0139](adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md) |

## 8. The number of points

A panel states how many points it can draw, and the data source reduces the
points to that number. The formula is the width of the panel in cells, times
the sub-cells across one cell of the marker that the panel draws with.
`thunderbox_core::max_data_points` holds it. [ADR 0009](adr/0009-the-data-source-reduces-the-points.md) records
the decision, and [ADR 0062](adr/0062-downsamples-promises-a-step-that-no-code-takes.md)
records the step that thunderbox does not take.

The data sources `sysinfo` and `testdata` reduce on a `TimeGrid` that does not
move with the window. The width of a step is the width of the window divided by
the point limit. One step then keeps its value while the window moves. The
`sysinfo` data source keeps the largest sample of a step, and it never drops the
largest sample of a window. The `testdata` data source puts each point on the
first moment of a step. [ADR 0113](adr/0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md)
records the decision.

A stack group of the `sysinfo` data source takes another rule. A stack group is
a set of series that one sample records together, such as `cpu.user` and
`cpu.system`. `crates/thunderbox-source-sysinfo/src/stack.rs` names each group.
Each step of a series of a group takes one sample of the step. That sample
holds the largest sum of the ranked series of the group. Each part then takes its own
value of that sample, so the sum of the parts of a step is the sum of one
sample. `History::reduce_group` holds the rule. `Store::end_of_group` keeps
the newest sample of each group at the first query of a moment. Each later
query of that moment reads no later sample. The two queries of one panel
therefore read the same samples.
[ADR 0192](adr/0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md) records the decision.

A stat panel, a gauge panel, and a bar gauge panel reduce each series to one
number. The points of an answer hold the largest sample of each step, so a step
such as `min` or `mean` cannot read them. `Panel::reduce_of_queries` therefore
gives the step to `QueryRequest::reduce`. The `sysinfo` data source calculates the
number from each sample with `History::reduce`, and it writes the number into
`Field::reduced`. `Field::reduce` returns it to the panel. A data source that
writes no number stays correct, and the panel then reduces the points.
[ADR 0223](adr/0223-the-data-source-sysinfo-reduces-a-panel-of-one-number-from-each-sample-of-the-window.md) records the decision.

The time series panel follows the same rule on the way from a sample to a dot.
`crates/thunderbox-widgets/src/timecolumns.rs` holds the map from a moment to a
column of dots, and it draws nothing. `TimeSeriesPanel::settle` in
`timeseries.rs` uses it in these steps:

1. The panel draws a probe into a scratch buffer and reads the columns of the
   plot there (`plot_cells`). ratatui tells no caller where the plot lies.
2. `TimeColumns::of` builds a `TimeGrid` from the width of the window and the
   count of the columns of dots. The step that holds the end of the window is
   the last column of the plot.
3. `on_columns` replaces the time of each point with the number of its column.
   The axis of time of the chart then runs from column 0 to the last column,
   so ratatui puts each point in its own column. `join_runs` then joins two runs
   of one series that leave no column of dots empty between them
   ([ADR 0227](adr/0227-a-hole-that-leaves-no-column-empty-draws-no-gap.md)).
4. The labels of the axis of time still name the two ends of the window.

The small chart of a grid part and of a stat tile follows the same rule. The
view gives the window of the snapshot to `GridPanel::window` and to
`StatPanel::window`. `Series` in `crates/thunderbox-widgets/src/smallchart.rs`
then puts each point on a column of dots with `TimeColumns::of`. The count of
points that a data source gives therefore no longer sets the time that a small
chart shows.
[ADR 0155](adr/0155-a-small-chart-draws-the-whole-window-across-its-width.md)
records the rule.

A chart that colours each cell by the value of its points moves by whole
cells. The small chart is such a chart, and so is a plot of one row with a
gradient. `Series::placed` and `TimeSeriesPanel::place` give `TimeColumns::of`
the count of the columns of dots of one cell as its group. A cell then holds the same steps
in each frame, so it keeps its colour while the window moves.
[ADR 0158](adr/0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md)
records the rule.

The axis of values follows a rule of the same kind. `axis_ends` in
`crates/thunderbox-widgets/src/axis.rs` holds it, and it draws nothing. It
takes the two ends of the data, the unit, and the scale, and it returns the
two ends of the axis. Each end is a round number, so the axis changes only when
the data passes a round number. `TimeSeriesPanel::plot` applies it before the
limits of the panel, and a diverging chart applies `round_up` to each side.

A panel can set the top of that axis to a percentile of the values in the
window, with the field `max_percentile`. `percentile` in `axis.rs` finds the
value at the percentile, by the rule of the function `quantile` of PromQL. It
returns `None` for too few values. `percentile_ends` keeps the bottom of
`axis_ends`, and it gives the round number above the percentile as the top.
`TimeSeriesPanel::plot` passes the percentile of all the values to
`round_ends`, or the percentile of the sums for a stacked chart. `round_ends`
takes the smaller of that top and the top of a chart with no percentile, so
the percentile never raises the top. `Ends::of` takes the percentile of each
side of a diverging chart by itself, with the same rule. After
`settle`, `TimeSeriesPanel::clip` replaces each value above the top with the
top, and it keeps the place of each such value. `mark_clipped` then gives the
top cell of each such column the colour `Theme::clipped` in its foreground. It
gives no colour to a cell of the legend, and `draw_ends` writes its labels
after it.
[ADR 0157](adr/0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md)
states the rules.

A chart can also keep that top from one frame to the next. The public type
`KeptEnds` of `timeseries.rs` holds the end of the axis, or of each side of a
diverging chart. `TimeSeriesPanel::kept_ends` takes the ends of the frame
before, and `TimeSeriesPanel::ends_to_keep` returns the ends of this frame.
`percentile_top` in `axis.rs` holds the rule with state. The first frame
takes 1.2 times the percentile. The end grows at once when the percentile
passes it, and it shrinks when the percentile falls below half of it.
`two_digits_up` rounds a new end to two significant digits of the number
that the label writes, and `NumberFormat::label_unit` of `value.rs` names
that number. A chart with no state keeps the round number of ADR 0157.
`StripChart::kept_ends` and `StripPanel::ends_to_keep` do the same for each
chart of a strip panel.

`DashboardView` holds the state, in the private type `KeptAxes` of
`crates/thunderbox-dashboard/src/kept.rs`. The key of an end is the index of
the panel and the index of the chart inside a strip panel. `render` takes
`&self`, so a lock holds the ends. `KeptAxes::start_frame` forgets every end
when the dashboard, `Snapshot::range`, or `Snapshot::variables` differs from
the frame before. A field of the file can hold `nan`, which never equals
itself, so `Owner::holds` then compares the texts of `Debug` of the two
dashboards. `TimeSeriesPanel::ends_to_keep` returns at once for a chart that
follows no percentile, so it builds no plot for such a chart. `render_panel` stores the ends of each chart that it draws,
so the full screen and the dashboard share one end. The runtime never reads
the view, so the ends change no query (ADR 0023).
[ADR 0167](adr/0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md)
states the rules.

The column of the labels of the axis of values also has a fixed width, which
the chart plans before the data arrives. No width of a number comes from the
value on the screen now. `plan_number_width` in
`crates/thunderbox-widgets/src/plan.rs` is the one place that plans the width
of a number. It takes the format of the number and the fact that the caller
knows (`Known`): a stated width, the numbers that a known range gives, or the
format alone. `NumberFormat::widest_label` in
`crates/thunderbox-widgets/src/value.rs` holds the table of the widths of the
formats. `TimeSeriesPanel::planned_width` passes the field `label_width`, then
the numbers of `TimeSeriesPanel::known_labels`, then the format.
`known_labels` reads the fields `min` and `max` and the limits that the
columns declare, and it reads no value of the data. `parts_with_labels` adds
the first time label below the line, and `fit_labels` gives the symbol
`MISSING` to a label that is wider than the column. `pad_labels` then pads
each label to the column. `measure_label_width` reads the same width, so a
stack of charts starts at one cell with no measure of each frame.
`DashboardRuntime::plot_dots_of` asks a data source for the time of each width
that the plan can give. The request then covers the plot that the chart draws
after the first answer.
[ADR 0161](adr/0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md)
states the rules. The values of a legend in the border and of a strip header
also read `plan_number_width`, through the variant `Known::Range`
([ADR 0166](adr/0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md)).

A short plot writes fewer labels of the axis of values. ratatui puts the label
of index `i` of `n` labels at the row `i * (rows - 1) / (n - 1)`. The middle
label of three would therefore replace the bottom label of a plot of 2 rows.
`settle` builds the chart with three labels, because the rows of the plot do
not change the width of the column. `write_the_ends_of_a_short_plot` then reads
the rows of the plot. It builds the parts again with the bottom label and the
top label for a plot of 2 rows. For a plot of 1 row it uses the top label
alone. `parts_with_labels` pads those labels to the planned width, so the
column keeps its width at each height.
[ADR 0143](adr/0143-a-short-plot-writes-the-ends-of-its-value-axis.md)
states the rules.

A chart can give that column, and the line of its value axis, to its plot. The
field `axis` of a panel selects the form of the value axis alone.
`parts_with_labels` decides the form in one
place: a form other than `full` gives ratatui no label of the axis of values,
so ratatui draws no column and no line of that axis. `ChartParts::draw_ends`
then writes the largest value of the range over the first row of the plot.
It writes the smallest value over the last row. It uses the cells that
`plot_cells` reports. Such a chart writes its own labels of the axis of time
when it draws that axis.
Such a chart measures a label width of 0, so it takes no part in the width of a
stack. `DashboardRuntime::plot_dots_of` gives it the exact count of the columns
of its plot.
[ADR 0126](adr/0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md)
records the rules.
[ADR 0164](adr/0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md)
splits the two axes: the field `axis` sets the value axis, and the field
`time_labels` sets the time axis. The enum `TimeLabelPlace` of
`thunderbox-core` holds the four choices of the time axis, and the widgets read
the time axis from that enum alone.

A chart can also give the row of its time labels to its plot. The field
`time_labels` of a panel selects the time axis. Its value `none` draws no line
and no label, and the plot takes both rows. `parts_with_labels` decides the place
in one step, `labels_in_the_line`, and `ChartParts` then holds the labels in its
field `in_line`. `ChartParts::chart` gives ratatui a block with no bottom
border, so ratatui puts its row of time labels on the row of the border. The
plot takes the row above it. `parts_with_labels` gives ratatui three blank time
labels, so ratatui reserves the row of the line and counts no time label in
the label column. The first time label in the line stands to the right of the
corner.
`ChartParts::draw_ends` is the last step of each such chart. It draws the bottom
border again, and it writes each label that `places_in_the_line` places into the
line of the axis of time.
[ADR 0142](adr/0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md)
records the rules.

The value `inside` of `time_labels` puts the time axis inside the plot. The
method `reserves_the_rows_of_the_axis_of_time` returns `false` for it, so
ratatui gets no time label and reserves no row, as for the value `none`.
`counts_the_first_time_label` returns `false` for it, so the label column
counts no time label, as for the value `none`
([ADR 0161](adr/0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md)).
`DashboardRuntime::plot_dots_of` reads each place other than `below` in the same
way, so it asks for the columns of that plot. `parts_with_labels` puts the
three time labels into the field `axis_inside` of `ChartParts`, beside the
fact that the plot diverges. `ChartParts::draw_ends` then calls
`ChartParts::draw_the_axis_inside`, which writes the line and the labels over
one row of the plot. `AxisInside::row` selects that row: the last row of the
upper side of a diverging chart (`diverging::side_rows`), or the last row of
each other plot. The same method keeps the value labels of the forms inside the
plot out of that row. A strip panel gives the axis no row, and its last chart
takes `time_axis(true)`.
[ADR 0168](adr/0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md)
records the rules.

A chart that holds two series or more on one side of its plot moves by whole
cells. The last column of its plot is then always the last column of dots of a
cell. A panel that holds no window takes no grid, and it draws as it did before
this rule. The field `step` of a panel selects the exact step or a round step.
A chart with a round step shows more time than its window. `plot_range` in
`crates/thunderbox-dashboard/src/query.rs` then asks the data source for that
time, and a panel with the exact step asks for the window alone.

One draw of a chart of one series holds one more chart than before: the probe.
Measured in a release build on one machine, a chart of 73 by 9 cells took 21
microseconds before the grid and 36 with it. A chart of 110 by 32 cells took
158 and 216.

## 9. The data sources

| data source | crate that it reads | state |
|---|---|---|
| testdata | none | built. It makes test data, and the project built it first. |
| sysinfo | `sysinfo`, and on macOS the kernel for the list of the processes, for the network, and for the types of the cores | built. It makes the program that runs alone work. |
| prometheus | `prometheus-http-query` 0.9 | built |
| PromQL text | `promql-parser` 0.10 | later, and optional. It would check a query and complete it. |
| influxdb | `influx_db_client` 0.7, `influxdb3-client` | later |

[The research](research.md) records the evidence for each library. These
records govern the data sources that exist:

- sysinfo: [0038](adr/0038-a-sysinfo-sample-carries-the-moment-of-the-machine.md), [0047](adr/0047-the-process-list-of-sysinfo-keeps-no-past.md), [0048](adr/0048-the-process-list-reads-the-machine-through-its-own-system.md), [0049](adr/0049-the-number-of-a-process-is-text.md), [0083](adr/0083-a-column-can-hold-identifiers.md), [0088](adr/0088-the-process-list-names-its-memory-column-memb-and-states-no-unit.md), [0097](adr/0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md), [0104](adr/0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md), [0120](adr/0120-the-process-list-shows-the-user-of-each-process.md), [0135](adr/0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md), [0144](adr/0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md), [0148](adr/0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md), [0150](adr/0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md), [0153](adr/0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md), [0160](adr/0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md), [0171](adr/0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [0180](adr/0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md), [0182](adr/0182-the-store-of-sysinfo-keeps-its-samples-in-memory-alone.md), [0185](adr/0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [0187](adr/0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md), [0189](adr/0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md), [0192](adr/0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md), [0195](adr/0195-the-list-of-the-processes-shows-the-share-over-the-life-and-sorts-by-the-lazy-order-of-btop.md), [0197](adr/0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md), [0198](adr/0198-the-data-source-sysinfo-keeps-the-load-average-as-three-series-and-the-built-in-dashboard-draws-no-chart-of-it.md);
- the faults of the store file of sysinfo: [0222](adr/0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md);
- the day files of sysinfo: [0231](adr/0231-the-start-joins-the-store-file-with-one-file-for-each-utc-day.md), [0232](adr/0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md), [0233](adr/0233-the-start-copies-the-store-file-of-an-older-release-into-the-day-files.md), [0234](adr/0234-a-logger-holds-only-the-samples-that-no-write-saved.md);
- the one number of a panel over sysinfo: [0223](adr/0223-the-data-source-sysinfo-reduces-a-panel-of-one-number-from-each-sample-of-the-window.md);
- the network of sysinfo: [0169](adr/0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md), [0207](adr/0207-on-macos-the-data-source-sysinfo-reads-the-network-with-its-own-code.md), [0224](adr/0224-the-sum-of-the-network-adds-the-rate-of-each-interface-that-two-reads-hold.md);
- the types of the cores of sysinfo: [0213](adr/0213-the-data-source-sysinfo-gives-each-core-the-letter-of-its-type-and-floc-shows-it.md);
- prometheus: [0033](adr/0033-no-text-writes-the-password-of-an-address.md), [0064](adr/0064-plain-http-needs-no-ca-file.md), [0178](adr/0178-the-test-of-a-server-that-is-not-there-sends-its-query-to-port-0.md);
- more than one data source on one dashboard: [0034](adr/0034-a-dashboard-reads-more-than-one-data-source.md).

A test that needs an address where no server listens sends its request to port
0 of `127.0.0.1`. No process can listen on that port, so no server of another
test can receive the request (ADR 0178).

The data source sysinfo is the one data source that keeps samples. Its store
lives in memory, and the program saves it to one file for each UTC day. The section
"The files of the samples" below states the rules.
[ADR 0182](adr/0182-the-store-of-sysinfo-keeps-its-samples-in-memory-alone.md)
measures the size of the store in seven file formats on Linux, and in 52
formats on macOS. The option `history`
of its declaration states how long the store keeps each sample: a duration from
`1m` to `24h`, and `1h` by default. `History` in
`crates/thunderbox-source-sysinfo/src/history.rs` holds two rules. A series
drops each sample that is older than the history, and each sample that is later
than a new sample. A series holds the history divided by `MIN_SAMPLE_GAP`, plus
one, samples or fewer.
[ADR 0160](adr/0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md)
records the rules.

Each sample of the collector writes the three series `load.1m`, `load.5m`, and
`load.15m` of the load average. `record_load` in
`crates/thunderbox-source-sysinfo/src/sample.rs` adds them, and a system with
no load average gets no sample of them. Each is a level in no stack group, so
the reduce keeps the largest sample of a step. The built-in dashboard draws no
chart of them.
[ADR 0198](adr/0198-the-data-source-sysinfo-keeps-the-load-average-as-three-series-and-the-built-in-dashboard-draws-no-chart-of-it.md)
records the rules.

The type `Samples` of the same file holds one series in blocks of `BLOCK`,
1,024 samples, and each block sits behind an `Arc`. A clone of a series shares
its blocks and copies no sample. A series copies a shared block before it
changes that block, and it drops a sample at its start with a count. A full day
of one series at one sample each second therefore takes about 1.33 MiB, and
not the 2 MiB of a buffer that doubles. `Samples::between` finds the first
block of a range with a binary search, so a query of 2 minutes reads few
samples of a history of 24 hours. A query of a long range reduces its samples
while it reads them from the blocks, so it copies no sample.
`TimeGrid::largest_of_each_step` and `History::reduce_group` calculate a step one
time for each step, and not one time for each sample. The built-in dashboard
states `history = "24h"`, and the default of the crate stays `1h`.
[ADR 0187](adr/0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md) records the rules.

A collector fills the store on its own clock, apart from the field `refresh` of
the dashboard. The option `collect` of the declaration states when the store
takes its samples. The option `processes` states when the list of the
processes takes its samples. Each option takes the type `Schedule` of
`crates/thunderbox-source-sysinfo/src/lib.rs`:

- `Schedule::Every` is a duration from `250ms` to `1m`. A thread takes a
  sample at each interval. The default of `collect` is `1s`, and the default of
  `processes` is `2s`. The constants `DEFAULT_COLLECT` and `DEFAULT_PROCESSES`
  hold the two defaults.
- `Schedule::Query` is the text `"query"`. A query takes a sample when a panel
  asks, at most one each `MIN_SAMPLE_GAP`, and no thread runs for that part.

The module `crates/thunderbox-source-sysinfo/src/collect.rs` holds the
collector, and these are its parts:

- A constructor of `SysinfoSource` takes the first sample of the store on the
  thread of the caller, in the mode of an interval.
- The type `Part` holds a sampler until a thread owns it. The first query of a
  signal of the store starts the thread of the store, which owns the
  `Sampler`. The first query of `processes` starts the thread of the list,
  which owns the `ProcessSampler`. Each thread runs the same loop `run` with a
  job of its own.
- A thread that ended after a panic does not start again. `start_part` runs at
  each query, and it asks `Collector::fault` whether the thread ended. The part
  then takes the value `Part::Failed`, and each later query of the part returns
  an error that names the thread. ADR 0225 records the rule.
- The thread of the list replaces the `ProcessList` in the shared part, and a
  query of `processes` builds its frame from that list. The list carries the
  moment of its read.
- The frame of `processes` holds the column `cputime` as whole seconds, with
  the unit `duration` and the width of 9 cells. The data source drops the
  part of a second, and the data source `testdata` gives the same column. On
  Linux, the refresh of the processes asks for the CPU time with `with_cpu()`,
  as it does for the share. ADR 0180 records the column, and ADR 0189 records
  the unit.
- The `ProcessSampler` holds one `Reader`, and the compiler selects it. On
  macOS the reader is a `ProcessTable` of `process_table.rs`, and the module
  `macos_procs.rs` makes its calls to the kernel. One sample makes one call
  `sysctl` with `KERN_PROC_ALL` for the list, and one call `proc_pidinfo` with
  `PROC_PIDTASKINFO` for each process. The table turns the Mach ticks into
  nanoseconds with the timebase. It keeps the name and the ticks of each
  process for the next sample. On every other system the reader holds a
  `System` of the crate `sysinfo`. `UsageReader` takes the same split. The
  modules `macos_procs`, `macos_vm`, `macos_net`, and `macos_cores` are the only
  modules of the product code that hold `unsafe` code. ADR 0197 records the reader, and
  ADR 0148 records the rules of `unsafe` code.
  `NumberFormat` of `crates/thunderbox-widgets/src/value.rs` writes the form
  `H:MM:SS`. The column is a column of numbers, so it stands at the right with
  its header.
- The `Sampler` reads the totals of each network interface in the same way.
  On macOS the function `read_interfaces` of `network_table.rs` reads them,
  and the module `macos_net.rs` makes its calls to the kernel. One sample makes
  one call `sysctl` with `IFMIB_IFCOUNT` for the largest number of an
  interface. It then makes one call `sysctl` with `IFMIB_IFDATA` for each
  number. On every other system the sampler holds `Networks` of the crate
  `sysinfo`. ADR 0207 records the reader.
- The `Sampler` keeps the last totals of each network interface. The rate of an
  interface needs two reads in turn that both hold its name. The signals
  `network.rx` and `network.tx` are the sums of those rates. ADR 0224 records
  the rules.
- The constructor of `SysinfoSource` reads the type of each core one time,
  with `read` of `core_types.rs`. The sampler gives the number of each core. On
  macOS the module `macos_cores.rs` reads the device tree through IOKit, and on
  Linux the function `read_lists` reads three files of the kernel. A query writes
  the letter of the type into the label `core_type` of each series of a core. The
  store and its file do not hold the types. ADR 0213 records the rules.
- The thread waits with `recv_timeout` on the receiver of a channel. A drop of
  the data source drops the sender, so the wait ends at once. `Drop` then joins
  the thread.
- The thread reads the machine into a second `History` with no lock. It then
  takes the lock of the shared store, and `History::take_from` moves the
  samples into that store. A query never waits for a read of the machine.
- `Plan` holds the grid of the samples: the whole multiples of the interval on
  the wall clock. The thread wakes `LEAD_MS` (200 ms) before each moment of the
  grid, and `Plan::moment_of` gives the sample that moment. A refresh of a
  whole count of seconds therefore finds the sample of its own second.
- A query reads the store and takes no sample. A query of
  `temperature.cores` sets a flag, and the thread reads the sensors from its
  next sample. A query of `network.rx.interfaces` or `network.tx.interfaces`
  sets a second flag, and the thread records each interface from its next
  sample.
- The loop takes a `Clock`, so a test drives it with a made-up clock.

[ADR 0171](adr/0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md) records the rules.

### The files of the samples

The program appends the new samples of sysinfo to one file for each UTC day. It reads
the files of the history at the start. A **day file** is such a file. The
**store file** is the one file of an older release. Its path still names the folder,
the locks, and the day files. These are the parts:

- `crates/thunderbox-source-sysinfo/src/file.rs` holds the format of a chunk: one
  gzip stream of columns, with one shared time column in the delta form. The
  function `write` encodes the series and gives the bytes to gzip as it
  encodes them, and `decode` gives each bit of each sample again.
  `decompress` wraps the crate `flate2`.
- `crates/thunderbox-source-sysinfo/src/days.rs` holds the format of a day file,
  which is a sequence of chunks. `scan_chunks` gives one chunk at a time to its
  caller, and it tells a cut end from damage. `scan` joins the samples of the chunks.
  `join` joins the samples of a store file and of a day file.
- `crates/thunderbox-source-sysinfo/src/unsaved.rs` holds the queue `Unsaved`.
  `Store::take_from` adds each new sample to the store and to that queue.
- `crates/thunderbox-source-sysinfo/src/day_files.rs` holds the type `DayFiles`.
  `read` reads the files of the history. `save` appends one chunk to the file of
  each day. `import` copies the samples of a store file into the day files.
  `delete_old` keeps 8 files. `take_faults` returns the damage that the writes found.
- `crates/thunderbox-source-sysinfo/src/disk.rs` holds the trait `Disk`, through
  which the two modules above and below reach the disk. A test uses a disk in
  memory in its place.
- `crates/thunderbox-source-sysinfo/src/keeper.rs` holds the lock and the thread
  `thunderbox-store-file`. `open` makes the folder with the mode `0700` and takes
  an exclusive `flock` on `NAME.lock`. `prepare` then reads the files. It renames a
  damaged store file to a free `.bad` name. It leaves a file that is no store file in
  its place, and `open` then starts no thread.
  [ADR 0222](adr/0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md)
  records these rules. The thread waits 60 seconds with `recv_timeout`. `save` then
  takes the lock of the store only to take the queue. It encodes, writes, and waits
  for the disk with no lock. The drop of `Keeper` writes one last time and joins the
  thread.
- `crates/thunderbox-source-sysinfo/src/keeper/tests/model.rs` holds the state model.
  It makes sequences of actions at random, and it compares the files with a plain map
  of the samples.
- `History::restore` drops each saved sample that is older than the history
  or later than the time now. It adds a hole between the saved samples and the
  new samples. A chart then draws a gap for the time while the program did not
  run. The reduced path of `History::range_until` returns a hole for a step of
  holes, so a wide window keeps that gap.
- `crates/thunderbox-source-sysinfo/src/gaps.rs` holds the rule for a time with no
  sample, such as a sleep of the machine. `Store::add` of `collect.rs` adds the hole
  while the program runs, and the queue then takes it to the files. `prepare` adds the
  holes that the files of an older release do not hold, in the memory alone.
  [ADR 0244](adr/0244-a-time-with-no-sample-gets-a-hole.md) records the rule.

[ADR 0231](adr/0231-the-start-joins-the-store-file-with-one-file-for-each-utc-day.md)
records the format and the read,
[ADR 0232](adr/0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md)
the writes and the 8 files, and
[ADR 0233](adr/0233-the-start-copies-the-store-file-of-an-older-release-into-the-day-files.md)
the copy of a store file.

- `SysinfoSource::open_store_file` opens the file for one data source. The
  field `store = false` of a declaration turns the file off for that data
  source.
- `crates/thunderbox/src/store_file.rs` holds the place and the sentences of
  the status row. `place` takes the arguments and a function that reads a
  variable, so a test sets no variable of its process. `Files::open` gives the
  file to the first data source that keeps a store. `run` in `lib.rs` opens
  the file after the check of the terminal, and it calls `Files::close` after
  `ratatui::restore`. `Files::close` returns one line for each fault, and `run`
  writes the lines to the standard error.

The key of the machine is its host name, and the file name is
`sysinfo-KEY.bin.gz`. A second program on one machine finds the lock taken,
runs with no file, and says so in the status row. No test writes a file into
the home folder. The function `program` of `crates/thunderbox/tests/cli.rs`
sets `THUNDERBOX_NO_STORE=1` and a temporary `HOME` for each test.

An older release wrote the whole store at each write. The measurements below are of
that release.

A file of 15 minutes of the built-in dashboard on a Mac held 1.304 bytes for
one sample. A store of 24 hours of 33 series then takes about 3.55 MiB. One
write of a store of 1 hour of 56 series took 15 ms, and one write of 24 hours
took 0.26 seconds to about 0.6 seconds. Section 5.1 gives the processor time.
[ADR 0185](adr/0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
records each rule and each measurement.

A probe filled a store of 24 hours of 56 series. The table below compares
the code before and after [ADR 0187](adr/0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md).

| measure | before | after |
|---|---|---|
| the time that a write holds the lock of the store | 34.8 ms | 0.026 ms |
| more memory during a write | 113 MiB | 1.1 MiB |
| the memory of the store | 112 MiB | 74 MiB |

The first frame waits for the read of the files. ADR 0232 states the time.

A new series needs no new version of the format, because the file names each
series. A program reads each series of a file, also a series that no signal of
that program names. ADR 0198 added the three series of the load average to
version 1 in this way.

### The logger

A logger keeps the store file while no dashboard runs. The option
`--log` of either program runs one. These are the parts:

- `crates/thunderbox-source-sysinfo/src/logger.rs` holds the type
  `Logger`. It is a store, the collector thread, and the thread
  `thunderbox-store-file`, with no data source, no query, and no list of the
  processes. It sets the flags `sensors` and `interfaces` of `Shared`, which
  a dashboard sets through a query. It takes one sample each second, and it writes
  the new samples each 60 seconds. The constant `HISTORY_MS` gives its store no
  history, so the store holds the newest sample of each series alone. The queue
  `Unsaved` holds the samples that no write saved.
- `keeper.rs` holds three locks of `flock`. `NAME.lock` is the lock of the
  writer, as before. A logger also holds `NAME.logger`. A dashboard
  program that waits for a logger holds a shared lock on `NAME.request`.
  `take_for_dashboard` is the way of a dashboard program, and
  `take_for_logger` is the way of a logger. The type `Held` lets `NAME.lock` go before
  `NAME.logger`. `Request::asked` tells a logger that a dashboard program
  waits.
- The function `room_of` of `crates/thunderbox-source-sysinfo/src/file.rs`
  gives the buffer of a read of the store file its whole room first. A buffer
  that grows takes more memory.
- `crates/thunderbox/src/logger.rs` holds the loop of the logger. Four
  times each second, the loop reads the stop signals and the request. For a
  request, it drops the `Logger`, which writes the file and lets the locks
  go. It then tries `Logger::start` four times each second. The loop
  starts no async runtime and no terminal, and it writes one line to the
  standard error for each change of its state.
- The type `Watch` of the same module counts the reads in a row that found
  no new sample. After `STALL_TICKS` such reads, the loop returns an error,
  and a service manager starts the logger again. A collector thread that
  stopped therefore does not leave a logger that logs nothing.
- The same module holds `launchd` and `systemd`, which write the file for a
  service manager, and `service_file`, which the option `--service-file`
  runs. `pinned` gives the option of the store file that the service file
  states.

No code sends a signal. The request of a dashboard program is therefore a lock.

`crates/thunderbox/src/service.rs` holds the options `--install-logger` and
`--remove-logger`:

- `install` writes the text of `service_file` to its place, and it tells the
  service manager to start the logger. `remove` tells the service manager to
  stop the logger, and it deletes the file.
- `Account::place` gives the place of the file, and `Account::look` tells a file
  of the program from the file of another writer.
- Each command of the service manager goes through the trait `Manager`. A test
  gives a value that records the commands. The type `ThisMachine` calls
  `start_manager`, which is the one function of the program that starts
  `launchctl` or `systemctl`.

[ADR 0226](adr/0226-the-option-install-logger-gives-the-logger-to-the-service-manager.md)
records these rules.
[ADR 0219](adr/0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md)
records each rule, each measurement, and each design that the project
rejected.
[ADR 0234](adr/0234-a-logger-holds-only-the-samples-that-no-write-saved.md)
records what a logger holds in its memory.

## 10. The program, and the keys

The package `thunderbox` builds two programs from one library.
`crates/thunderbox/src/lib.rs` holds the whole program and the loop. It
exports the enum `Program` and the function `main`. `src/main.rs` calls
`main(Program::Thunderbox)`, and `src/bin/floc.rs` calls `main(Program::Floc)`.
The value of `Program` selects the dashboard with no file and the name in each
text that names the program. [ADR 0203](adr/0203-the-program-floc-shows-this-machine-and-thunderbox-with-no-file-shows-test-data.md) records the decision.

The program `thunderbox` with no file shows
`crates/thunderbox/src/thunderbox.toml`, a dashboard over the data source
`testdata` alone. That dashboard holds a panel of each kind of `PanelKind`,
and [ADR 0204](adr/0204-the-dashboard-inside-thunderbox-shows-each-kind-of-panel.md)
records the rule. The program `floc` with no file shows a dashboard over the
data source `sysinfo`.
[ADR 0010](adr/0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md)
records that decision, and ADR 0203 gave it to floc.
`crates/thunderbox/src/floc.toml` holds the dashboard of floc. That dashboard
holds six panels. It holds no table panel and no bar panel of the cores.
The grid `core charts` names each core by its type and its number
([ADR 0213](adr/0213-the-data-source-sysinfo-gives-each-core-the-letter-of-its-type-and-floc-shows-it.md)).
It shows the load of each core
([ADR 0177](adr/0177-the-built-in-dashboard-shows-no-table-of-the-cores.md),
[ADR 0179](adr/0179-the-built-in-dashboard-shows-no-bar-of-each-core.md)). The panel `user+system` is a stacked chart of the user share
and the system share of the processor ([ADR 0150](adr/0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md)).
The panels `user+system` and `network` write their legend in their top border
([ADR 0159](adr/0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md)).
Their targets state shorter names for a narrow border
([ADR 0165](adr/0165-a-series-can-state-shorter-forms-of-its-legend-name.md)).
The panel `memory` is a strip panel of three charts: `ram`, `swap`, and
`pressure`. The chart `ram` stacks four bands: the memory of programs, the wired
memory, the compressed memory, and the cache. A chart with no series leaves, so
one panel serves Linux and macOS ([ADR 0152](adr/0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md),
[ADR 0153](adr/0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md)).
The panels `memory` and `network` share the second row in equal halves. The
last panel is a grid panel that draws one cell for each core, and it joins the
load and the temperature of each core. It draws a line
between its columns ([ADR 0125](adr/0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md)). That dashboard
states `title_padding = "corners"`, so each title stands between two round
corners.

The program divides the screen into four rows. The title bar takes the first
row, and the row of the variables takes the next row when the dashboard
declares a variable. The panels take the rows after that, and the status row
takes the last row. The title bar has the lowest rank. It leaves a short screen
before the renderer drops a panel. [ADR 0122](adr/0122-the-title-bar-shows-the-load-average-and-the-usage-of-the-program-for-a-dashboard-that-reads-this-machine.md)
adds the load average to the bar. [ADR 0119](adr/0119-the-program-draws-a-title-bar-in-the-first-row.md)
records the rule.

The function `status_row` builds the status row from plain values, and it draws
nothing. It writes the text of `status_text_of` first, then the hint of
`with_row_key`, then the hint of `with_full_screen_key`, and then the footprint
of the program. In the dashboard, the list of the keys starts with
`q/esc quit`. On the full screen, the list of the keys starts with `esc back`,
and the row shows neither hint. `with_footprint` adds the
footprint at the right end. It draws the whole footprint when the row holds the
other texts, two spaces, and the whole footprint. Otherwise it draws the short
form of `short_footprint`, which has no label, when that form fits. The
footprint is the share of the processor and the memory that the program takes,
after the label `thunderbox footprint:`. `UsageTexts::new` writes each value as
a whole number of at most three digits with the formatter of ADR 0173. It gives
the share 4 cells and the memory 5 cells. The footprint therefore keeps its
width at each refresh ([ADR 0191](adr/0191-the-values-of-the-footprint-are-whole-numbers-of-at-most-three-digits-and-take-a-fixed-width.md)).
`status_widget` draws the row as one text in one style. [ADR 0127](adr/0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md)
and [ADR 0133](adr/0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md)
record the rule. [ADR 0139](adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)
adds the hint `z full screen`, and the footprint takes the room that the hints
leave.

The function `title_bar` builds the row. It takes the form of the line as an
argument, and it draws nothing. The method `Dashboard::title_bar_line_in_effect`
of `thunderbox-core` gives that form. The field `title_bar_line` states it, and
the field `title_padding` gives it when the first field is absent. The function
returns a `TitleBar` that holds the text and the kind of each run of characters.
The kind is the title, the line, or plain text. `TitleBar::line` gives each kind
its style when the program draws the row. [ADR 0124](adr/0124-a-line-can-go-through-the-title-bar-and-it-follows-the-padding-of-the-titles.md)
records the rule.

A dashboard writes each time of day on one clock. The field `clock` of the
dashboard file selects Coordinated Universal Time (UTC), which is the default,
or the local time of the machine. Three parts hold the rule:

- `thunderbox-core` holds the enum `Clock`, which is the value of the field.
- `thunderbox-widgets` holds the trait `Zone` and the value `ClockZone`. A
  `Zone` gives the offset from UTC at one moment. A `ClockZone` writes each
  text of a time of day, and a chart, a table panel, and a top panel each take
  one. That crate reads no zone of a machine.
- `thunderbox-dashboard` holds `LocalZone`, which reads the rules of the zone
  of this machine with the crate `tz-rs`. `DashboardView::clock_zone` returns
  the clock of a dashboard. The view gives that clock to each panel, and the
  program reads the same clock for the title bar and for the status row.

A test gives the view a zone that it invents, with `DashboardView::with_zone`.
No test depends on the zone of the machine that runs it.
[ADR 0137](adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md)
records the rule.

thunderbox consumes few keys. The program binds every key that changes what the
runtime asks, and a function of `thunderbox-dashboard` holds the default map of
each group:

| group | function | record |
|---|---|---|
| the time range | `time_key` | [0035](adr/0035-the-program-binds-each-key-of-the-time-range.md), [0093](adr/0093-a-person-can-follow-the-clock-behind-the-present.md), [0076](adr/0076-a-key-that-would-pass-the-limit-leaves-the-range-as-it-was.md), [0128](adr/0128-the-key-equals-makes-the-time-range-half-as-wide-as-the-key-plus-does.md), [0190](adr/0190-the-keys-minus-and-plus-move-the-width-of-the-time-range-along-a-list-of-steps.md) |
| a variable | `variable_key` | [0043](adr/0043-the-program-binds-each-key-of-a-variable.md) |
| a row panel | `row_key` | [0054](adr/0054-the-program-binds-enter-and-space.md) |
| the full screen | `full_screen_key` | [0139](adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md) |

`DashboardView::handle_key` consumes `Tab`, `BackTab`, and `m`, because those
keys change the view alone. It also consumes `PgUp`, `PgDn`, `Home`, and `End`
on a table panel or a top panel, because they move the rows of the view alone. On the full screen, `full_screen_key` takes `Tab`
and `BackTab` first, because each one changes the panel that the runtime asks
about.

The keys `-` and `+` move the width of the time range along a list of steps.
`RangeSteps` of `crates/thunderbox-core/src/range_steps.rs` holds the steps
and the rule, and it draws nothing. `RangeSteps::wider` gives the narrowest
step that is wider than the width now, or two times the width past the widest
step. `RangeSteps::narrower` gives the widest step that is narrower, or half
of the width past the narrowest step. The field `range_steps` of the dashboard
chooses the steps, and `Dashboard::range_steps_in_effect` returns them.
`time_key` takes them as a parameter, so a program that holds a dashboard
passes the steps of that dashboard. `TimeRange::with_span_ms` still holds the
limits of 1 second and 3650 days, and it holds the later end still
([ADR 0190](adr/0190-the-keys-minus-and-plus-move-the-width-of-the-time-range-along-a-list-of-steps.md)).

The view also owns the groups of a chart, because a group changes nothing that
the runtime asks. A time series panel that states `group_by` draws one group of
its series at a time. The module `group.rs` of `thunderbox-core` holds the
rules, and it draws nothing. `values` lists the value of each group in the
order of `compare_names`. `in_effect` gives the next group when a group left
the answer. `frames_of` keeps the series of one group. `DashboardView`
holds the chosen group of each panel and the open menu. `handle_key` opens the
menu on `Enter` when the panel that the key reaches states `group_by`, and it
takes every key while the menu is open. `render` passes the frames of the group
to the chart, and `group_title` of `menu.rs` in `thunderbox-widgets` names the
group in the top border. `GroupMenu` of the same module draws the menu over the
panel. The runtime asks for every target at each refresh, so a choice starts no
set of queries. `apply_key` of `lib.rs` passes each key to the view while the
menu is open, after `Ctrl+C` and the dialog.
[ADR 0169](adr/0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
records the rules.

The view also owns the order that the keys of the sort choose. The keys `,`,
`<`, `.`, and `>` reach a table panel or a top panel whose field `sortable` is
not an empty list. `handle_key` builds the panel, and `SheetPanel::order_after`
gives the next order from the columns that the frames hold. `DashboardView`
keeps the header of the chosen column of each panel in the map `sorts`, and
`render` passes it to `SheetPanel::choose_sort`. The runtime asks for every
target at each refresh, so a key starts no set of queries. The settings of a
top panel stay with the column that `sort` names. `with_sort_key` of `lib.rs`
adds the hint `,.i sort` to the status row
([ADR 0188](adr/0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)).
The key `i` reverses the order of such a panel. `DashboardView` keeps the
position of each reversed panel in the set `reversed`, and `render` passes it
to `SheetPanel::reverse`. A new column of the sort clears it
([ADR 0202](adr/0202-the-key-i-reverses-the-order-of-a-table-panel-or-a-top-panel.md)).

The view also owns the place of the rows of each table panel and top panel.
`RowPlace` of `scroll.rs` in `thunderbox-widgets` is that place. `Follow` is
the default place. `Held` holds the position of the first row. For a table
panel in the order of the data, it also holds the time of that row. `DashboardView` keeps a held place
of each panel in the map `rows`, and `render` passes it to
`SheetPanel::row_place`. `collect` of `table.rs` and `rank` of `top.rs` read
the place, and they return the counts of the rows above and below the view.
`SheetPanel::render` writes the counts in the two borders, and the type `Bar`
of `scroll.rs` draws the scroll bar in the right border.
`SheetPanel::place_after` gives the place after one `Scroll`, and a move to the
default place returns `Follow`. A new order of the sort removes the held place
([ADR 0194](adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md)).

The view keeps the area of its last call of `render`. The keys of the page
read the number of rows that a panel showed there.
`DashboardView::handle_mouse` finds the panel under the pointer with
`places_of_screen` of that area. `handle_mouse` takes a `Mouse`, a type of the
crate, and not an event of crossterm, because the libraries depend on no
terminal library. A click selects the panel, and a step of the wheel moves the
rows of the panel under the pointer. `SheetPanel::bar_part` tells which part
of the bar a click reaches. The method returns `Consumed::Yes` only when it
changed the selection or a place. The loop therefore draws no frame for an
event that changed nothing ([ADR 0094](adr/0094-the-program-draws-a-frame-only-when-the-screen-can-change.md)).

The program captures the mouse at the start. `start_mouse` of `lib.rs`
writes `ESC [?1000h`, `ESC [?1002h`, and `ESC [?1006h`: the buttons, the drags
with a button down, and the SGR form of the event. The program asks for no
move with no button down, so the terminal sends no event for a plain move.
`end_mouse` writes the three ends in the opposite order. The program calls it
before `ratatui::restore` at each stop, and `end_mouse_on_panic` adds it to the
panic hook. The option `--no-mouse` and the variable `THUNDERBOX_NO_MOUSE` turn
the capture off. The example `full_embed` captures the mouse with the commands
of crossterm, and it passes each event to `handle_mouse` in the same way.
Those commands also ask for each plain move. `handle_mouse` returns
`Consumed::No` for a move, so the example draws no frame for it
([ADR 0194](adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md)).

The full screen is the state in which one panel fills the whole area of the
panels. The runtime owns that state, as it owns the collapse, and each snapshot
carries it. `places_of_screen` of `grid.rs` gives that panel the whole area and
every other panel no place. The renderer and the runtime both read that
function. The runtime therefore asks about that panel alone, at the point limit
of the whole width. A change of the state starts a set of queries at once when
a panel that the new screen draws holds a new point limit. The program keeps
the rows of the dashboard on the full screen, so it reports the same area of
the panels in both states. `screen_areas` of `lib.rs` holds that rule.

The program asks the person to confirm before it stops. In the dashboard, the
keys `q` and `Esc` open a dialog. On the full screen, the key `q` opens it. The
module `dialog` in `crates/thunderbox/src/dialog.rs` holds the state of the
dialog, the rule of its keys, and the function that draws it. `apply_key`
reads `Ctrl+C` first, so that key stops the program in every state. While the
dialog shows, it takes each other key. `draw_frame` draws the dialog over the
panels. When the area of the panels cannot hold the dialog, the status row
shows the question in place of its other texts. A short terminal holds no
status row, and the question then takes the last row of the terminal. The
loop drives the runtime as before, so the queries still run while the dialog
shows. The example
`full_embed` holds no dialog. [ADR 0156](adr/0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md) records the rules.

## 11. The libraries, the build, and the licence

| subject | record |
|---|---|
| ratatui, crossterm, and tokio | [ADR 0006](adr/0006-use-ratatui-crossterm-and-tokio.md) |
| the dashboard file in TOML | [ADR 0014](adr/0014-the-file-format-of-a-dashboard-is-toml.md) |
| the Nix flake | [ADR 0055](adr/0055-build-the-package-with-a-nix-flake.md), [ADR 0056](adr/0056-the-check-phase-of-the-package-reads-a-ca-file.md) |
| the workflow `checks`, its matrix, and the limit of time of each test and of each step | [ADR 0095](adr/0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md), [ADR 0184](adr/0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md) |
| the step of the workflow `checks` that compiles and tests the build with no Prometheus data source | [ADR 0218](adr/0218-the-workflow-checks-the-build-that-holds-no-prometheus-data-source.md) |
| the job `advisories` of the workflow `checks`, which compares `Cargo.lock` with the advisories of RustSec, and the updates of the crates | [ADR 0209](adr/0209-the-workflow-checks-cargo-lock-against-the-advisories-of-rustsec.md) |
| the script that takes each rule out of the code and reports the tests that fail | [ADR 0186](adr/0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md) |
| `proptest`, which makes the inputs of the property tests, and the fixed seed of these tests | [ADR 0230](adr/0230-the-property-tests-of-the-store-file-and-of-the-layout-use-proptest-with-a-fixed-seed.md), [ADR 0239](adr/0239-the-panels-the-parser-and-the-time-take-property-tests-and-extreme-numbers-have-limits.md) |
| `tz-rs`, which reads the rules of a time zone | [ADR 0137](adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md), [the evidence](research.md#time-zone-library-tz-rs) |
| the licence | [ADR 0057](adr/0057-license-under-mit-or-apache.md) |
| what a comment in the code states, and what the record of a decision holds | [ADR 0229](adr/0229-a-comment-states-the-rule-of-today-and-the-record-holds-the-history.md) |
| the groups of the index of the guides, and the one page that owns each fact | [ADR 0238](adr/0238-the-index-groups-the-guides-and-one-page-owns-each-fact.md) |
| the style of every document, and the marks that the script of the style reports | [ADR 0002](adr/0002-write-every-document-in-simplified-technical-english.md), [ADR 0228](adr/0228-the-lint-script-reports-a-back-quote-or-a-fence-that-no-line-closes.md) |

### 11.1 The limits of time of the workflow

nextest runs the tests of the workflow `checks`. It stops a test after 120
seconds, and the log names that test. Each step of both workflows holds a limit
of its own. A step of the tests or of `nix flake check` takes 15 minutes. The step
of the build with no Prometheus data source takes 10 minutes. Each other step takes
5 minutes. ADR 0184 and ADR 0218 give each limit with its measurement. The
job `advisories` compiles nothing, so its own limit is 10 minutes. ADR 0209 gives
the times of that check.
These are the main measurements of 2026-12-16:

- The slowest test took 43.3 seconds, in the Linux job with the oldest
  release. The slowest test of each of the other three jobs took 28.0 to
  30.0 seconds.
- Before the change, the median job took 2.1 to 3.0 minutes, and the slowest
  job took 6.9 minutes. After the change, one run took 2.1 minutes on Linux
  and 4.4 minutes on macOS, with the newest release.
- In each of the four jobs, a test that slept for one hour ended at the limit.
  Its last line was `TRY 2 TMT [ 120.014s]` or a line of the same form, and
  every other test passed.
- A command that slept for 400 seconds in a step of 5 minutes ended with the
  line `The action 'Build the site' has timed out after 5 minutes.`

### 11.2 The script that takes each rule out of the code

A mutant is a copy of the code with one exact change. Section 4.3 of
[CLAUDE.md](../../CLAUDE.md) takes each rule out of the code in that way. The
script `scripts/mutate.py` reads a file of mutants from
`docs/contributor/mutants`. It tests each mutant in a copy of the repository
under `target/mutate`, with a build folder of its own. It never writes a file
of the main tree. It reports each mutant as caught, missed, or unviable,
and it names each test that failed. ADR 0186 states each rule. These are the
measurements of 2026-12-16:

- The file `docs/contributor/mutants/0186-three-results.toml` holds three
  mutants of `apply_limits` in `crates/thunderbox-widgets/src/timeseries.rs`.
  Each run gave caught, unviable, and missed, and it named the same two tests
  for the caught mutant.
- On macOS 26 with 10 processors, with nextest, the run with no mutant took
  190.5 seconds with the first build of the copy. The three mutants took 124.1,
  2.1, and 154.9 seconds. The same file on commit `a60cb6f`, with
  `cargo test --no-fail-fast`, took 454.7, 212.0, 4.0, and 184.0 seconds.
- On Linux in a virtual machine with 6 processors, with
  `cargo test --no-fail-fast`, the same runs took 488.4, 821.8, 21.0, and
  271.8 seconds.
- Other builds loaded the Mac during each run. The load average of one minute
  was 35 to 140, so each time is slow and noisy.
- The copy held 9.4 mebibytes. Its build folder held 2.4 gibibytes on macOS
  and 4.5 gibibytes on Linux.
- The self test took 16.5 to 20.5 seconds on macOS and 15.6 seconds on Linux.

## 12. What to build, and when

**Version 1** holds these parts, and the project has built each of them:

- a dashboard as a document on disk;
- a time range that every panel shares, and that a person can move and scale;
- a refresh interval;
- a grid of panels;
- variables that a person selects;
- the panels TimeSeries, Stat, Gauge, BarGauge, and Table;
- the data sources testdata, sysinfo, and prometheus;
- more than one data source on one dashboard.

The project then added the top panel and the row panels.

**Later** holds these parts:

- more steps in the transform pipeline than `reduce`;
- a mode in which a person writes a query directly;
- notes that mark an event on a chart;
- the Heatmap panel and the Logs panel;
- the way through SSH.

**Never** holds these parts:

- alarms, because they belong to a different product;
- storage, retention, and summary tables.

The store file of sysinfo is not such storage. It keeps the history of one
machine, for at most the 24 hours of ADR 0160, so that a restart keeps it.
ADR 0185 records the decision.

## 13. The questions that remain open

Each record of the status Proposed holds one question:
[0013](adr/0013-one-connection-carries-both-ways-over-ssh.md),
[0058](adr/0058-the-public-interface-holds-ratatui-core.md),
[0059](adr/0059-version-1-may-need-no-server.md),
[0060](adr/0060-a-height-that-uncovers-a-panel-asks-every-panel.md),
[0062](adr/0062-downsamples-promises-a-step-that-no-code-takes.md),
[0063](adr/0063-a-narrow-top-panel-drops-the-sort-column.md),
[0064](adr/0064-plain-http-needs-no-ca-file.md), and
[0068](adr/0068-the-site-shows-one-version.md).
[The open findings](open-findings.md) hold the faults that a sweep of the
repository found, and that no record holds yet.

## 14. What other projects did

- **`grafatui`** is a terminal program for Prometheus in the shape of Grafana. It
  reads Grafana dashboard files in the JSON format for several kinds of panel,
  and it supports variables, thresholds, and a grid. It is small, and it reads
  Prometheus alone. It took the decision of
  [ADR 0014](adr/0014-the-file-format-of-a-dashboard-is-toml.md) in the other
  direction. Read it first.
- **`rebels-in-the-sky`** and `frittura-ssh-core` serve ratatui through SSH to
  people today.
- **`btop`** is a monitor of a machine for the terminal, under the Apache
  License 2.0. Its order "cpu lazy" puts the processes in order by the share of
  the processor over the life of each process. It also lifts a busy process to
  the top. The list of the processes of thunderbox copies that rule
  ([ADR 0195](adr/0195-the-list-of-the-processes-shows-the-share-over-the-life-and-sorts-by-the-lazy-order-of-btop.md)).
- **`timeless`** is a crate that holds measurements in memory. Its `ChunkedData`
  type holds a series that has holes, and it stores no value for a hole. That
  idea suits this project. Do not depend on the crate, because its own
  documentation states that it changes often.

## 15. The features, and their documents

[The contributor guide](guide.md) states the rule: each feature holds
user documentation and contributor documentation. This table holds the
documents of each feature that exists.

| feature | user documents | records |
|---|---|---|
| the dashboard file | [reference](../user/reference/dashboard-file.md), [tutorial](../user/tutorials/write-your-first-dashboard.md) | 0014, 0041, 0073, 0074, 0080 |
| the program that runs alone | [tutorial](../user/tutorials/watch-this-machine.md), [reference](../user/reference/command-line.md) | 0010, 0071, 0072, 0094, 0101 |
| the two programs `thunderbox` and `floc`, and the dashboard of each with no file | [reference](../user/reference/command-line.md#two-programs), [tutorial](../user/tutorials/watch-this-machine.md), [how-to](../user/how-to/install-thunderbox.md), [explanation](../user/explanation/how-thunderbox-works.md) | 0010, 0203, 0204 |
| the field `refresh`, and the clock that starts a refresh of a whole count of seconds on the whole second | [reference of the dashboard file](../user/reference/dashboard-file.md#field-refresh), [explanation](../user/explanation/how-thunderbox-works.md#the-runtime-runs-the-queries) | 0094, 0114, 0136 |
| the time series panel | [reference](../user/reference/panels/timeseries.md) | 0007, 0008, 0036, 0069, 0091, 0096, 0227 |
| the field `gradient` of a time series panel | [reference of the dashboard file](../user/reference/dashboard-file.md#field-gradient), [time series panel](../user/reference/panels/timeseries.md#gradient), [how-to](../user/how-to/colour-a-chart-by-its-height.md) | 0102, 0109, 0211, 0216 |
| the field `gradient` of a panel of numbers | [reference of the dashboard file](../user/reference/dashboard-file.md#field-gradient), [numbers and units](../user/reference/numbers-and-units.md#gradient-of-a-number), [how-to](../user/how-to/colour-a-number-by-its-value.md) | 0108 |
| the field `ranges`, which gives each column of a table panel or a top panel its own range of the gradient | [table panel](../user/reference/panels/table.md#range-of-each-column), [top panel](../user/reference/panels/top.md#range-of-the-gradient), [reference of the dashboard file](../user/reference/dashboard-file.md), [how-to](../user/how-to/colour-a-number-by-its-value.md) | 0208 |
| the field `unit_color` of a panel of numbers and of a part `value` | [numbers and units](../user/reference/numbers-and-units.md#colour-of-the-unit), [reference of the dashboard file](../user/reference/dashboard-file.md), [how-to](../user/how-to/colour-a-number-by-its-value.md#colour-the-unit-too) | 0129, 0134 |
| the field `below` of a target, and the diverging chart | [reference of the dashboard file](../user/reference/dashboard-file.md#table-paneltarget), [time series panel](../user/reference/panels/timeseries.md#diverging-chart), [how-to](../user/how-to/draw-the-download-above-and-the-upload-below-one-line.md) | 0096, 0111 |
| the field `stack_series` of a time series panel, and the stacked chart | [reference of the dashboard file](../user/reference/dashboard-file.md), [time series panel](../user/reference/panels/timeseries.md#stacked-chart), [how-to](../user/how-to/stack-the-series-of-a-chart.md) | 0140, 0141, 0192, 0210 |
| the field `legend` of a time series panel, which writes the legend in the top border of the panel | [reference of the dashboard file](../user/reference/dashboard-file.md), [time series panel](../user/reference/panels/timeseries.md#field-legend), [how-to](../user/how-to/name-each-series.md#show-the-names-in-the-top-border), [tutorial](../user/tutorials/watch-this-machine.md) | 0159 |
| the width of each value of the legend in the top border and of the header of a strip chart, which a chart plans before the data arrives | [time series panel](../user/reference/panels/timeseries.md#width-of-each-value), [strip panel](../user/reference/panels/strip.md#header-row), [how-to](../user/how-to/name-each-series.md#show-the-names-in-the-top-border) | 0166 |
| the list of shorter names in the field `legend` of a target | [reference of the dashboard file](../user/reference/dashboard-file.md#table-paneltarget), [legend patterns](../user/reference/legend-patterns.md#shorter-names), [time series panel](../user/reference/panels/timeseries.md#shorter-names-in-the-border), [strip panel](../user/reference/panels/strip.md#total-in-the-header), [how-to](../user/how-to/name-each-series.md#give-each-name-a-shorter-form), [tutorial](../user/tutorials/watch-this-machine.md) | 0165 |
| the strip panel, which draws several charts in one border with one column for each value axis, and its field `empty_chart` | [reference](../user/reference/panels/strip.md), [how-to](../user/how-to/show-several-charts-in-one-panel.md), [reference of the dashboard file](../user/reference/dashboard-file.md#table-panelchart) | 0149 |
| the field `value_labels` of a time series panel | [reference of the dashboard file](../user/reference/dashboard-file.md), [time series panel](../user/reference/panels/timeseries.md) | 0039, 0089 |
| the grid of time of a chart, and the field `step` of a time series panel | [reference of the dashboard file](../user/reference/dashboard-file.md), [time series panel](../user/reference/panels/timeseries.md#grid-of-time), [explanation](../user/explanation/why-each-panel-asks-for-its-own-points.md) | 0113, 0158 |
| the stat panel, the gauge panel, the bar gauge panel | [stat](../user/reference/panels/stat.md), [gauge](../user/reference/panels/gauge.md), [bar gauge](../user/reference/panels/bargauge.md) | 0007, 0065, 0155, 0212 |
| the field `bar` of a bar gauge panel | [reference of the dashboard file](../user/reference/dashboard-file.md), [bar gauge panel](../user/reference/panels/bargauge.md), [how-to](../user/how-to/draw-thin-bars-with-space-between-them.md) | 0115 |
| the field `range_row` of a gauge panel, which gives the range row to the bar | [reference of the dashboard file](../user/reference/dashboard-file.md), [gauge panel](../user/reference/panels/gauge.md#range-row), [how-to](../user/how-to/give-the-bar-of-a-gauge-the-row-of-its-range.md) | 0199 |
| the table panel | [reference](../user/reference/panels/table.md) | 0007, 0065, 0084, 0085, 0086, 0087, 0174, 0188, 0194 |
| the top panel | [how-to](../user/how-to/show-the-busiest-processes.md), [reference](../user/reference/panels/top.md) | 0046, 0047, 0048, 0049, 0063, 0065, 0083, 0084, 0085, 0086, 0087, 0120, 0174, 0180, 0188, 0189, 0194, 0195 |
| the column `lazy` of the list of the processes, the lift of the lazy order of btop, the hint `lift_by`, and the fields `lift` and `threshold_columns` of a top panel | [top panel](../user/reference/panels/top.md#lift-of-the-lazy-order), [data source sysinfo](../user/reference/data-sources/sysinfo.md#list-of-the-processes), [reference of the dashboard file](../user/reference/dashboard-file.md), [how-to](../user/how-to/keep-the-list-of-the-processes-still.md), [tutorial](../user/tutorials/watch-this-machine.md) | 0195 |
| the keys `,`, `<`, `.`, and `>`, which put the rows of a table panel or a top panel in order by another column, the arrow beside the header, the field `sortable`, and the hint `,.i sort` | [table panel](../user/reference/panels/table.md#keys-of-the-sort), [top panel](../user/reference/panels/top.md#keys-of-the-sort), [command line](../user/reference/command-line.md#rules-of-the-keys-of-the-sort), [reference of the dashboard file](../user/reference/dashboard-file.md), [how-to](../user/how-to/sort-the-processes-by-memory.md) | 0188 |
| the key `i`, which reverses the order of a table panel or a top panel, and the arrow of a reversed column | [table panel](../user/reference/panels/table.md#keys-of-the-sort), [top panel](../user/reference/panels/top.md#keys-of-the-sort), [command line](../user/reference/command-line.md#rules-of-the-keys-of-the-sort), [how-to](../user/how-to/sort-the-processes-by-memory.md) | 0202 |
| the scroll bar of a table panel and a top panel, the counts of the rows above and below the view, the wheel and the clicks of the mouse, the keys `PgUp`, `PgDn`, `Home`, and `End`, the option `--no-mouse`, and the method `DashboardView::handle_mouse` | [table panel](../user/reference/panels/table.md#rows-that-do-not-fit), [top panel](../user/reference/panels/top.md#rows-that-do-not-fit), [command line](../user/reference/command-line.md#mouse), [how-to](../user/how-to/see-every-row-of-a-table-panel-or-a-top-panel.md) | 0174, 0194 |
| the field `left` of a table panel and a top panel | [reference of the dashboard file](../user/reference/dashboard-file.md), [how-to](../user/how-to/show-the-busiest-processes.md) | 0085 |
| the field `widths` of a table panel and a top panel, and the hint `width` of a column | [reference of the dashboard file](../user/reference/dashboard-file.md), [table panel](../user/reference/panels/table.md) | 0087 |
| the grid panel, with its parts and its two orders | [how-to](../user/how-to/show-one-row-of-small-charts-for-each-core.md), [reference](../user/reference/panels/grid.md), [reference of the dashboard file](../user/reference/dashboard-file.md) | 0105, 0106, 0107, 0155, 0158, 0212 |
| the part `bar` of a grid panel | [how-to](../user/how-to/show-one-row-of-small-charts-for-each-core.md), [reference](../user/reference/panels/grid.md#bar), [reference of the dashboard file](../user/reference/dashboard-file.md) | 0121, 0179 |
| the field `axis` of a time series panel, which draws the ends of the range inside the plot | [reference of the dashboard file](../user/reference/dashboard-file.md), [reference](../user/reference/panels/timeseries.md#axes-inside-the-plot), [how-to](../user/how-to/give-a-chart-the-room-of-its-axis.md) | 0126, 0164 |
| the field `max_percentile` of a time series panel and of a chart of a strip panel, which sets the top of the axis of values at a percentile of the values, and the built-in panel `network` | [reference of the dashboard file](../user/reference/dashboard-file.md), [reference](../user/reference/panels/timeseries.md#top-at-a-percentile), [how-to](../user/how-to/repair-a-chart-that-one-spike-makes-flat.md) | 0157 |
| the field `label_width` of a time series panel and of a strip panel, and the width of the label column that a chart plans before the data arrives | [reference of the dashboard file](../user/reference/dashboard-file.md), [reference](../user/reference/panels/timeseries.md#the-label-column), [reference of the strip panel](../user/reference/panels/strip.md#label-column), [how-to](../user/how-to/give-a-chart-the-room-of-its-axis.md#give-the-label-column-a-fixed-width) | 0161 |
| the end of an axis that follows a percentile, which grows at once and shrinks late, and the ends that `DashboardView` keeps for each chart | [reference](../user/reference/panels/timeseries.md#top-at-a-percentile), [how-to](../user/how-to/repair-a-chart-that-one-spike-makes-flat.md), [tutorial](../user/tutorials/put-a-dashboard-inside-your-program.md) | 0167 |
| the field `time_labels` of a time series panel, which writes the time labels in the line of the axis of time | [reference of the dashboard file](../user/reference/dashboard-file.md), [reference](../user/reference/panels/timeseries.md#time-labels-in-the-line), [how-to](../user/how-to/give-a-chart-the-room-of-its-axis.md#write-the-time-labels-in-the-line) | 0142, 0164 |
| the value `inside` of the field `time_labels`, which writes the time axis over one row of the plot, and the built-in panel `network`, which draws its time axis on its zero line | [reference of the dashboard file](../user/reference/dashboard-file.md), [reference](../user/reference/panels/timeseries.md#time-axis-inside-the-plot), [how-to](../user/how-to/give-a-chart-the-room-of-its-axis.md#put-the-time-axis-inside-the-plot), [tutorial](../user/tutorials/watch-this-machine.md) | 0168 |
| the field `border` of a grid panel, which draws lines between the cells, a frame, and a box round each cell | [reference of the dashboard file](../user/reference/dashboard-file.md#border-of-a-grid), [reference](../user/reference/panels/grid.md#lines-between-the-cells), [how-to](../user/how-to/show-one-row-of-small-charts-for-each-core.md#draw-lines-between-the-cells) | 0125 |
| the row panels | [how-to](../user/how-to/group-panels-under-row-panels.md), [reference](../user/reference/panels/row.md), [explanation](../user/explanation/row-panels-and-the-place-of-a-panel.md) | 0050, 0051, 0052, 0053, 0054 |
| the field `group_by` of a time series panel, which draws one group of series at a time, and the menu that chooses the group | [how-to](../user/how-to/show-one-network-interface-at-a-time.md), [time series panel](../user/reference/panels/timeseries.md#field-group_by), [reference of the dashboard file](../user/reference/dashboard-file.md), [command line](../user/reference/command-line.md#menu-of-the-groups), [data source sysinfo](../user/reference/data-sources/sysinfo.md#the-network-interfaces) | 0169 |
| the full screen, on which the key `z` shows the selected panel alone | [how-to](../user/how-to/show-one-panel-on-the-whole-screen.md), [reference](../user/reference/command-line.md#rules-of-the-keys-of-the-full-screen), [explanation](../user/explanation/two-ways-into-another-program.md), [tutorial](../user/tutorials/watch-this-machine.md) | 0139 |
| the field `title_bar_line`, which draws a line through the title bar | [reference of the dashboard file](../user/reference/dashboard-file.md#field-title_bar_line), [how-to](../user/how-to/put-a-space-or-a-corner-beside-each-panel-title.md#draw-a-line-through-the-title-bar), [reference](../user/reference/command-line.md#title-bar) | 0124 |
| the title bar, which shows the title, the time range, the refresh rate, the load average, and the time now | [reference](../user/reference/command-line.md#title-bar), [how-to](../user/how-to/read-a-dashboard-on-a-small-terminal.md), [explanation](../user/explanation/how-thunderbox-works.md) | 0119, 0122 |
| the footprint of the program, which the status row shows at its right end | [reference](../user/reference/command-line.md#footprint-of-the-program), [how-to](../user/how-to/read-a-dashboard-on-a-small-terminal.md), [explanation](../user/explanation/how-thunderbox-works.md), [tutorial](../user/tutorials/watch-this-machine.md) | 0122, 0127, 0133, 0191 |
| the time range | [how-to](../user/how-to/show-an-earlier-window.md), [reference](../user/reference/time-ranges.md), [explanation](../user/explanation/the-time-range-and-the-window.md) | 0035, 0036, 0037, 0038, 0073, 0074, 0075, 0076, 0077, 0091, 0092 |
| the steps of the keys `-` and `+`, and the field `range_steps` that chooses them | [reference of the dashboard file](../user/reference/dashboard-file.md#field-range_steps), [time ranges](../user/reference/time-ranges.md#steps-of-the-width), [command line](../user/reference/command-line.md#rules-of-the-keys-of-the-time-range), [how-to](../user/how-to/choose-the-steps-of-the-keys-minus-and-plus.md) | 0128, 0190 |
| the field `clock`, which shows each time of day in the local time of the machine | [reference of the dashboard file](../user/reference/dashboard-file.md#field-clock), [how-to](../user/how-to/show-the-local-time.md), [time ranges](../user/reference/time-ranges.md#clock-of-a-dashboard), [command line](../user/reference/command-line.md#title-bar), [explanation](../user/explanation/the-time-range-and-the-window.md) | 0137 |
| the stop signals `SIGHUP`, `SIGINT`, `SIGQUIT`, and `SIGTERM`, which restore the terminal and return 128 plus the number of the signal | [reference](../user/reference/command-line.md#stop-signals) | 0151 |
| the rule that no code acts on another process, and the test that holds it | [reference of the processes](../user/reference/data-sources/sysinfo.md#list-of-the-processes), [command line](../user/reference/command-line.md#two-programs) | 0135, 0151, 0214, 0226 |
| the dialog that asks the person to confirm before the program stops, and the hint `q/esc quit` | [reference](../user/reference/command-line.md#dialog-that-confirms-the-stop), [how-to](../user/how-to/read-a-dashboard-on-a-small-terminal.md#answer-the-dialog-on-a-small-terminal), [tutorial](../user/tutorials/watch-this-machine.md) | 0156 |
| the key `f`, which makes a held window follow the clock behind the present moment | [how-to](../user/how-to/show-an-earlier-window.md), [reference](../user/reference/command-line.md), [explanation](../user/explanation/the-time-range-and-the-window.md) | 0093 |
| the variables | [how-to](../user/how-to/let-a-person-select-a-value.md), [reference](../user/reference/variables.md) | 0040, 0041, 0042, 0043, 0044 |
| the legend pattern | [how-to](../user/how-to/name-each-series.md), [reference](../user/reference/legend-patterns.md) | 0017 |
| the thresholds and the units | [how-to](../user/how-to/colour-a-value-that-reaches-a-bound.md), [reference](../user/reference/numbers-and-units.md) | 0007, 0080, 0200 |
| the unit `duration`, which writes a number of seconds as `H:MM:SS`, and the column `cputime` of the list of the processes in seconds | [numbers and units](../user/reference/numbers-and-units.md#duration), [data source sysinfo](../user/reference/data-sources/sysinfo.md#list-of-the-processes), [how-to](../user/how-to/sort-the-processes-by-memory.md) | 0103, 0180, 0189 |
| the field `scale` and the field `short` of a panel and of a column, which write a count of bytes | [reference of the dashboard file](../user/reference/dashboard-file.md), [numbers and units](../user/reference/numbers-and-units.md) | 0097 |
| the field `bits` of a panel and of a column, which writes a count of bytes in bits | [reference of the dashboard file](../user/reference/dashboard-file.md), [how-to](../user/how-to/show-a-rate-in-bits.md), [numbers and units](../user/reference/numbers-and-units.md) | 0100 |
| the field `input` of a target, which converts the input unit into bytes | [reference of the dashboard file](../user/reference/dashboard-file.md), [how-to](../user/how-to/convert-an-input-unit-into-bytes.md), [numbers and units](../user/reference/numbers-and-units.md) | 0098, 0099 |
| the field `title_padding`, which puts padding on each side of the title of a panel | [reference of the dashboard file](../user/reference/dashboard-file.md#field-title_padding), [how-to](../user/how-to/put-a-space-or-a-corner-beside-each-panel-title.md) | 0112, 0116 |
| one width for a stack of charts | [how-to](../user/how-to/start-each-chart-of-a-stack-at-the-same-cell.md) | 0039, 0089 |
| the marker | [how-to](../user/how-to/change-the-glyph-of-a-chart.md) | 0009 |
| the field `marker` of the dashboard and of a time series panel, which states the marker of a chart | [reference of the dashboard file](../user/reference/dashboard-file.md#field-marker), [reference of the panel](../user/reference/panels/timeseries.md#field-marker), [how-to](../user/how-to/change-the-glyph-of-a-chart.md#start-with-a-glyph-that-the-file-states), [reference](../user/reference/command-line.md) | 0138, 0210 |
| a terminal that is too small | [how-to](../user/how-to/read-a-dashboard-on-a-small-terminal.md), [explanation](../user/explanation/panels-that-the-terminal-cannot-hold.md) | 0024, 0027, 0031, 0060 |
| the data source sysinfo | [reference](../user/reference/data-sources/sysinfo.md) | 0038, 0047, 0048, 0088, 0097, 0104, 0120, 0135, 0144, 0148, 0150, 0153, 0160, 0171, 0172, 0180, 0182, 0185, 0187, 0189, 0192, 0195, 0198, 0223, 0225 |
| the three series `load.1m`, `load.5m`, and `load.15m` of the data source sysinfo, which keep the load average in the store and in the store file | [reference](../user/reference/data-sources/sysinfo.md#the-load-average), [how-to](../user/how-to/chart-the-load-average-of-this-machine.md), [command line](../user/reference/command-line.md#title-bar) | 0122, 0198 |
| the day files of the data source sysinfo, which keep the samples of 8 days after a restart, the copy of the store file of an older release into them, the options `--no-store`, `--store-file`, and `--state-dir`, the variables of the store, and the field `store` | [how-to](../user/how-to/keep-move-or-turn-off-the-history.md), [store file](../user/reference/data-sources/sysinfo.md#store-file), [command line](../user/reference/command-line.md#store-file), [explanation](../user/explanation/the-time-range-and-the-window.md) | 0185, 0187, 0198, 0222, 0231, 0232, 0233, 0244 |
| the history of 24 hours of the built-in dashboard, and the growth of its footprint over the first day | [memory of the store](../user/reference/data-sources/sysinfo.md#memory-of-the-store), [how-to](../user/how-to/keep-move-or-turn-off-the-history.md#keep-a-shorter-history), [command line](../user/reference/command-line.md#footprint-of-the-program), [tutorial](../user/tutorials/watch-this-machine.md) | 0160, 0187 |
| the option `history` of the data source sysinfo, which states how long the store keeps each sample | [reference](../user/reference/data-sources/sysinfo.md#options), [store of samples](../user/reference/data-sources/sysinfo.md#store-of-samples), [explanation](../user/explanation/the-time-range-and-the-window.md) | 0160 |
| the option `collect` of the data source sysinfo, which takes the samples on a clock apart from the refresh | [reference](../user/reference/data-sources/sysinfo.md#collector), [reference of the dashboard file](../user/reference/dashboard-file.md#field-refresh), [explanation](../user/explanation/the-time-range-and-the-window.md) | 0171 |
| the data source prometheus | [tutorial](../user/tutorials/read-a-prometheus-server.md), [how-to](../user/how-to/give-the-prometheus-source-a-ca-file.md), [reference](../user/reference/data-sources/prometheus.md) | 0009, 0033, 0064, 0073 |
| the type of each core: the label `core_type` of the queries `cpu.cores` and `temperature.cores`, and the option `efficiency_cores` of testdata | [data source sysinfo](../user/reference/data-sources/sysinfo.md#the-type-of-a-core), [data source testdata](../user/reference/data-sources/testdata.md#options), [how-to](../user/how-to/show-one-row-of-small-charts-for-each-core.md#show-the-type-of-each-core), [tutorial](../user/tutorials/watch-this-machine.md) | 0213 |
| the data source testdata | [reference](../user/reference/data-sources/testdata.md) | 0010, 0141, 0195, 0213 |
| more than one data source | [how-to](../user/how-to/show-two-data-sources-on-one-dashboard.md) | 0034 |
| one panel inside another program | [tutorial](../user/tutorials/put-a-panel-inside-your-program.md), [reference](../user/reference/crates.md) | 0004, 0015, 0070 |
| a dashboard inside another program | [tutorial](../user/tutorials/put-a-dashboard-inside-your-program.md), [explanation](../user/explanation/two-ways-into-another-program.md) | 0015, 0016 |
| a data source of your own inside another program | [how-to](../user/how-to/write-a-data-source-of-your-own.md), [reference](../user/reference/crates.md#crate-thunderbox-source) | 0005, 0011, 0012, 0240 |
| the Nix flake | [how-to](../user/how-to/install-thunderbox.md), [reference](../user/reference/nix-flake.md) | 0055, 0056 |
| the pins of two whole frames, which hold each cell that the panels draw | [guide](guide.md#check-a-change) | 0215 |
| the logger, which keeps the store file of sysinfo while no dashboard runs, the options `--log`, `--service-file`, `--install-logger`, and `--remove-logger`, and the three lock files that give the store file to a dashboard | [how-to](../user/how-to/log-this-machine-while-no-dashboard-runs.md), [logger](../user/reference/data-sources/sysinfo.md#logger), [command line](../user/reference/command-line.md#logger) | 0219, 0220, 0226 |
| the tests that compare the help text with the keys, the options, and the variables that the program reads | [reference](../user/reference/command-line.md#the-keys), [guide](guide.md#add-a-key-an-option-or-a-variable) | 0072, 0217 |
