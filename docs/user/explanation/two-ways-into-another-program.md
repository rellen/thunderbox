# Two ways into another program

thunderbox runs as a program of its own. It can also run inside another
program that draws on the terminal. Such a program takes thunderbox in one of
two ways: the widgets alone, or the whole dashboard. This page answers these
questions:

- When does each way fit?
- What does each layer never do?
- Why does the program bind the keys?

The page gives no steps.
[Put a panel inside your program](../tutorials/put-a-panel-inside-your-program.md)
and
[Put a dashboard inside your program](../tutorials/put-a-dashboard-inside-your-program.md)
teach the steps. [The crates](../reference/crates.md) gives each crate. An
architecture decision record (ADR) states one decision of the project and the
reasons for it. This page summarises each idea and links to the ADR that holds
the detail.

## Two layers, and not two choices

The two ways are two layers, and the larger layer uses the smaller one:

- The crate `thunderbox-widgets` holds the renderer of each kind of panel. A
  program passes its data as frames, and a panel draws them. A frame is a table
  of named columns. This layer runs no query.
- The crate `thunderbox-dashboard` reads a dashboard, runs its queries, and
  refreshes them. It holds the time range, the variables, and the panel that a
  person selected. It draws each panel with the renderers of the first layer.

[ADR 0015](../../contributor/adr/0015-both-ways-into-another-program-are-in-scope.md)
states that both ways belong to the project.

## When each way fits

Take the widgets alone when a program already holds its own data. The example
`panel_embed` makes its own signal. One function of that program builds a frame
from its data, and that function is the whole connection to thunderbox. This
way needs no async runtime. An async runtime is a library that runs many tasks
at the same time.

![A program owns its border and its text, and it holds two thunderbox panels.](../../media/panel_embed.gif)

Take the whole dashboard when a program wants thunderbox to read the data
sources. The program then receives the features of the program `thunderbox`:

- the dashboard file;
- the data sources;
- the refresh interval;
- the time range;
- the variables;
- the row panels.

The program keeps its terminal. It gives the dashboard layer a handle, which is
a value that gives access to the async runtime of the program. The example
`full_embed` holds a whole dashboard in this way.

![A program owns its border and its text, and it holds five thunderbox panels.](../../media/full_embed.gif)

A program that reads its own data in some places, and a data source in other
places, can use both layers at the same time.

## Why the design starts from the way inside another program

The way inside another program is the hardest way to run thunderbox. Another
program owns the terminal, the event loop, and the keys. A design that ignored
that way would make the code that draws depend on the async runtime. A later
version would then need to separate the two. The project therefore designed for
that way first.
[ADR 0004](../../contributor/adr/0004-design-for-the-way-inside-another-program-first.md)
states the decision.

Two constraints follow from that decision:

- The widgets depend on the core parts of ratatui, which is the library that
  draws on the terminal. They hold no code that controls a terminal, they need
  no async runtime, and they read no file.
- The code that draws reads data that it already owns. No step of a frame waits
  for a query.

The program `thunderbox` holds its dashboard in the same way as any other
program. It makes the async runtime, it owns the terminal, and it reads each key
first. The project plans a way to run thunderbox through SSH, and that way can
use the same layers. Only the owner of the terminal changes.

## What each layer never does

The widgets never own the terminal. The program gives each panel an area of its
own screen, and the panel draws inside that area alone. The widgets make no
async runtime, they run no query, and they read no file.

The dashboard layer behaves as a library. It keeps these six promises:

- It never makes an async runtime. It takes a handle to the async runtime of the
  program.
- It never owns the terminal. It sets no mode of the terminal, and it reads no
  input. The program reports the size of the area of the panels, and the layer
  never measures that area itself.
- It never owns the key bindings. It reads a key only when the program passes
  that key, and it reports whether it used the key.
- It changes nothing outside itself. It installs no code that writes log
  messages, and no code that runs when the process stops on a fault or receives
  a signal.
- It stops its work when the program discards it. It ends each task that it
  started.
- It never blocks the code that draws. The code that draws reads the most
  recent answers, and it returns immediately.

The dashboard layer also starts no timer of its own, because it owns no event
loop. The program calls one method on each wake, and that method starts a
refresh when the refresh interval passes.

The reason is the same for each promise. A program that holds a dashboard
already owns the terminal, the async runtime, the keys, and the event loop. A
library that took one of them would take it from the program.

## What the program must do

The library cannot keep every rule alone, because some faults do not show inside
it. Only the program sees its own async runtime, its own loop, and its own list
of data sources. A program that breaks such a rule often gets no error:

- A program can change the time range on each wake, which is one pass of its
  loop. Each change starts a new set of queries, which is the whole group of
  queries of one refresh. The next change then stops that set before it answers.
- A dashboard inside another program often declares no data source, because the
  program builds its own list of data sources. thunderbox then accepts a wrong
  name, and each panel shows the error only after the program draws.

The async runtime is the clearest example. A thread is one sequence of steps that
the processor runs beside other sequences. The loop that draws waits for a key,
and that wait stops its thread. A runtime of one thread therefore runs no query
while the loop waits. Every panel then shows `loading…` for ever, and no error
reaches the screen. The runtime must run its tasks on another thread.

The reference lists
[the rules of a program that holds a dashboard](../reference/crates.md#rules-of-a-program-that-holds-a-dashboard).
[ADR 0016](../../contributor/adr/0016-a-program-that-holds-a-dashboard-holds-four-rules.md)
records four of them and the reason for each.

## Why the program draws a frame only when the screen can change

A frame is one complete draw of the cells of the screen. A dashboard that
refreshes each second changes its numbers once each second. A program that
draws a frame on each wake therefore repeats the frame before it on nine
wakes of ten. ratatui writes no cell for such a frame, but it still draws the whole
dashboard into a buffer.

The program `thunderbox` and the example `full_embed` therefore compare the
facts of a wake with the facts of the last frame. They draw a frame only when
a fact differs. A fact is one of these:

- a new snapshot, which the receiver of `DashboardRuntime::subscribe` reports;
- a new size of the terminal;
- an event that the program applied, such as a key;
- a fact that the program shows outside the dashboard, such as its own line of
  text or the row of the variables.

The program `thunderbox` shows the time now in its title bar. That text
changes once each second, so the program draws at least one frame each second,
also for a dashboard that never refreshes. A program that embeds a dashboard
draws such a text only when its author adds it.

A refresh interval that is a whole count of seconds starts each refresh on a
whole second of the clock of the machine. The time now changes at that same
moment, and the answer arrives a short time later. The program `thunderbox`
holds the frame of the new second for up to 100 milliseconds, until the answer
arrives. The time now and the numbers then change in one frame. A program that
embeds a dashboard and draws a clock of its own can copy that rule. The
functions `answer_age`, `holds_frame`, and `hold_wait` in
`crates/thunderbox/src/lib.rs` hold it.
[ADR 0136](../../contributor/adr/0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md)
states the decision. The example `full_embed` draws no clock, so it needs no
such rule.

The program still wakes at least ten times each second. A key and a new size
therefore reach the screen at once. The program applies each event that waits
before it draws, so a burst of keys costs one frame.

A program that embeds a dashboard can copy that decision from the example
`full_embed`. [ADR 0094](../../contributor/adr/0094-the-program-draws-a-frame-only-when-the-screen-can-change.md)
states the decision and its measurement.

## Why the program shows each frame at once

A terminal can draw the bytes of a frame while they arrive, and a large frame
arrives in several writes. A synchronized update is a mode of a terminal that
holds each frame back until the whole frame has arrived. The program writes the sequence `ESC [?2026h` before a frame,
and it writes `ESC [?2026l` after the frame. A terminal that knows the mode
keeps the last complete screen, and it shows the new screen when the mode ends.
A terminal that does not know the mode ignores both sequences.

The program `thunderbox` and the example `full_embed` hold a small guard type
that writes the two sequences. A program that embeds the whole dashboard copies
that guard from `full_embed`. It also copies the function `draw_wake`, which
makes the guard only for a wake that draws a frame. The example `panel_embed` does not use the mode,
because it is the smallest example.
[ADR 0101](../../contributor/adr/0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md)
states the decision.

## Why the program binds the keys

The layer of the dashboard consumes a key only while the dashboard has the focus
of the person. Two keys work with every kind of panel. The key `Tab`, also with
`Shift`, moves the selection, and the key `m` changes the marker. The marker is
the set of characters that a chart draws its points with. Each other key of the
layer needs a selected panel that can use it. The keys of the sort, for example,
need a table panel or a top panel. The layer leaves every other key to the
program.

The menu of the groups is the one exception. In that menu, a person chooses the
group of series that a panel draws. While that menu is open, the layer
consumes every key, so the program must pass each key to it first.
[The command line](../reference/command-line.md#the-keys-that-the-crate-thunderbox-dashboard-binds)
lists the keys of the layer, and [The crates](../reference/crates.md) gives the
order in which a program passes a key on.

Four groups of keys follow one pattern: the keys of the time range, of a
variable, of a row panel, and of the full screen. The full screen is the state
in which one panel fills the whole area of the panels. The layer of the
dashboard offers a default map for each group: the functions `time_key`,
`variable_key`, `row_key`, and `full_screen_key`. Each map takes a key and
returns the change that the key asks for. No map consumes a key.
The program reads each key of its terminal, and it decides which key reaches a
map. The program then passes the change to the runtime.

The pattern has three reasons:

- A program that holds a dashboard often wants those keys for itself. The arrow
  keys, `Enter`, and `Space` are common keys of a program on the terminal. A
  library that consumed them would take them from the program.
- One map holds each rule, such as "a move is half of the width". No program
  holds a copy of that rule, so the program `thunderbox` and
  the example `full_embed` behave in the same way.
- A program that wants another rule ignores the default map. It calculates its
  own change, and it passes that change to the runtime.

[ADR 0035](../../contributor/adr/0035-the-program-binds-each-key-of-the-time-range.md)
states the rule for the time range.
[ADR 0043](../../contributor/adr/0043-the-program-binds-each-key-of-a-variable.md)
applies it to a variable, and
[ADR 0054](../../contributor/adr/0054-the-program-binds-enter-and-space.md)
applies it to a row panel, and
[ADR 0139](../../contributor/adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)
applies it to the full screen.

The full screen changes what the runtime asks, because the panel on the screen
asks for the points of the whole width. The runtime therefore owns that state,
as it owns the row panels that a person collapsed. The view reads the state
from the snapshot, so the renderer and the runtime show the same panel.

## One cost of the widgets

The widgets take the type of an area and the type of a buffer of cells from
`ratatui-core`, which is the core crate of ratatui. A program that holds a
thunderbox panel therefore uses the release of `ratatui-core` that thunderbox
uses. A release of ratatui that changes those types also changes the interface
of thunderbox.
[ADR 0058](../../contributor/adr/0058-the-public-interface-holds-ratatui-core.md)
records that open question.

## Where to read more

These records hold the detail:

- [ADR 0004](../../contributor/adr/0004-design-for-the-way-inside-another-program-first.md):
  design for the way inside another program first.
- [ADR 0015](../../contributor/adr/0015-both-ways-into-another-program-are-in-scope.md):
  both ways into another program are in scope.
- [ADR 0016](../../contributor/adr/0016-a-program-that-holds-a-dashboard-holds-four-rules.md):
  a program that holds a dashboard holds four rules.
- [ADR 0035](../../contributor/adr/0035-the-program-binds-each-key-of-the-time-range.md):
  the program binds each key of the time range.
- [ADR 0043](../../contributor/adr/0043-the-program-binds-each-key-of-a-variable.md):
  the program binds each key of a variable.

These pages give the facts:

- [How thunderbox works](how-thunderbox-works.md) explains what the runtime
  does with the queries.
- [The crates](../reference/crates.md) gives each crate and what it holds.
