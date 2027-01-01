# ADR 0194: The mouse and the keys of the page move the rows of a table panel or a top panel

| field | value |
|---|---|
| Status | Accepted. [ADR 0239](0239-the-panels-the-parser-and-the-time-take-property-tests-and-extreme-numbers-have-limits.md) replaces the rule for the place of a held table among the rows of one time. |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18, and the answers of the owner to four questions of the same day. |
| Code | `crates/thunderbox-widgets/src/scroll.rs`, `crates/thunderbox-widgets/src/sheet_panel.rs`, `crates/thunderbox-widgets/src/table.rs`, `crates/thunderbox-widgets/src/top.rs`, `crates/thunderbox-dashboard/src/view.rs`, `crates/thunderbox-dashboard/src/mouse.rs`, `crates/thunderbox-dashboard/examples/full_embed.rs`, and `captures_mouse`, `start_mouse`, `end_mouse`, `end_mouse_on_panic`, `translate`, `translate_mouse`, `apply_events`, and `HELP` in `crates/thunderbox/src/main.rs` |
| Tests | The tests of `crates/thunderbox-widgets/src/scroll_tests.rs`, of the module `tests` of `crates/thunderbox-widgets/src/scroll.rs`, of `crates/thunderbox-dashboard/src/mouse_tests.rs`, and of `crates/thunderbox/src/mouse_tests.rs`. `docs/contributor/mutants/0194-the-view-of-the-rows.toml` takes each rule out of the code, and the section Measurements gives the result. |
| Related | [ADR 0046](0046-a-top-list-is-a-kind-of-panel-of-its-own.md), [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md), [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md), [ADR 0174](0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md) |

## Context

A table panel and a top panel show the rows that fit, and they drop the rest.
A list of the processes of a machine often holds more than 100 rows, and a
panel of 12 rows shows 10 of them. A person could not read the other rows.

Before this record, the two panels treated the dropped rows in two ways:

- A top panel, and a table panel in the order of a column, showed the first
  rows. The note `N rows do not fit.` in the bottom border counted the rest
  ([ADR 0174](0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md),
  [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)).
- A table panel in the order of the data showed the newest rows, and it wrote
  no note for the older rows.

The program read no event of the mouse. The keys `PgUp`, `PgDn`, `Home`, and
`End` did nothing.

The owner asked for three parts in these two panels:

- a scroll bar;
- the counts of the rows above and below the view;
- the mouse and four keys that move the view.

The owner gave these answers:

1. The program captures the mouse by default. The option `--no-mouse` and the
   variable `THUNDERBOX_NO_MOUSE` turn the capture off. The program must end
   the capture at each stop, also after a panic.
2. The wheel moves the table panel or the top panel under the pointer, also
   when the panel is not the selected panel. A click on any panel selects it,
   as `Tab` does. The wheel over any other panel does nothing.
3. `PgUp` and `PgDn` move the view by one page. `Home` shows the first row,
   and `End` shows the last row.
4. A view at its default place follows the data. A view that a person moved
   holds its place, and the counts change. `End`, or a move to the default
   end, makes the view follow again. A top panel holds its place by the
   position in the order. This record decides how a table panel holds its
   place when the data drops old rows.

## Decision

### The place of the view

`RowPlace` of `scroll.rs` holds the place of the view of one panel. It has two
values:

- `Follow` is the default place. A table panel in the order of the data shows
  its last page, which holds the newest rows. A top panel, and a table panel
  in the order of a column, show the first page of the order.
- `Held` holds the position of the first row of the view. For a table panel in
  the order of the data, it also holds the time of that row.

A held table panel in the order of the data finds its first row by that time.
`anchor_times` of `table.rs` reads the first time column of the first frame
that holds every row. The view starts at the first row whose time is the held
time or later. When no row is that new, the view shows the last page. When the
data drops the old rows, the view therefore keeps the rows that the person
reads, and only the counts change. A table panel with no such time column, a
table panel in the order of a column, and a top panel hold the position. A
held place never passes the first row of the last page.

`place_after` of `scroll.rs` gives the place after one move. A move that
reaches the default place returns `Follow`, so the view follows the data
again. For a table panel in the order of the data, that move is `End` or a
move to the last page. For every other order, it is `Home` or a move to the
first page.

`DashboardView` keeps a held place of each panel in the map `rows`. It keeps
no entry for `Follow`. These events keep the place: the keys `0` and `r`, a
new size of the terminal, the full screen, and each new answer. A new order of
the sort removes the place, because a position in the old order names no row
of the new order. The program never writes a place to a file, and no reload
of the dashboard file exists.

### The moves

| move | the change of the first row |
|---|---|
| a step of the wheel | 3 rows, `WHEEL_ROWS` |
| a click on `▲` or `▼` | 1 row |
| a click on the track above or below the thumb | one page |
| a drag of the thumb | the row under the pointer |
| `PgUp`, `PgDn` | one page |
| `Home`, `End` | the first row, or the first row of the last page |

One page is the number of rows that the panel shows. The view keeps the area
of the last call of `render`, so a key of the page reads that number there.
Before the first call, a key of the page moves no row.

`DashboardView::handle_key` takes the four keys on a table panel or a top
panel. It takes them on the panel of the full screen while the snapshot names
one, and on the selected panel at every other time. On a panel of another
kind it returns `Consumed::No`. The arrow keys still move the time range.

### The scroll bar

The panel draws a scroll bar when it shows one row or more and fewer rows than
it holds. Its area must also be 3 cells wide or more and 4 cells high or more.

- The bar takes the column of the right border, in the rows inside the two
  corners. The corners stay.
- The first of those rows holds `▲` (U+25B2), and the last holds `▼` (U+25BC).
  The rows between them hold the track `░` (U+2591) and the thumb `█`
  (U+2588).
- The thumb takes `round(T × D ÷ N)` rows, at least 1 and at most `T`. `T` is
  the number of rows of the track, and `D` is the number of rows of the view.
  `N` is the number of rows of the panel. The thumb starts
  `round((T − size) × first ÷ (N − D))` rows below the top of the track.
- The bar takes the style of the border, so the bar of the selected panel is
  cyan.
- The bar stands over the border. The columns keep their cells when the bar
  comes and when it leaves.

A panel that shows every row draws its border as before, so the bar costs no
cell and no allocation then.

### The counts

The top border counts the rows above the view at its right end. The bottom
border counts the rows below the view at its right end. Each count takes the
style `theme.muted`, as the note of ADR 0174 did.

| count | complete sentence | short form |
|---|---|---|
| the rows above | `1 row is above.` or `N rows are above.` | `↑N` |
| the rows below | `1 row is below.` or `N rows are below.` | `↓N` |

`dropped_text` of `table.rs` writes both counts. It follows the rule of
section 1.5 of `CLAUDE.md`: it writes the sentence when the sentence fits, the
short form when only the short form fits, and a cut short form when neither
fits. The count above leaves the title whole. At least one cell of the line of
the border stands between the title, with its padding, and the count. A table
panel in the order of the data now counts its older rows too.

### The mouse

`DashboardView::handle_mouse` takes a `Mouse`, a type of
`thunderbox-dashboard` that holds the kind, the column, and the row of one
event. The libraries depend on no terminal library, so the program translates
each event of crossterm itself. The view finds the panel under the pointer
with `places_of_screen` and the area of the last call of `render`.

- A press of the left button on a panel selects it, as `Tab` does.
- A press on the bar of a table panel or a top panel also moves its rows. A
  press on the thumb starts a drag, which ends at the release of the button.
- The wheel moves the table panel or the top panel under the pointer, and it
  does not select it. The wheel over any other panel does nothing.
- On the full screen, the panel on the screen takes each event.
- While the menu of the groups is open, the view takes no event.
- The view takes no event while `DashboardView::set_focused` states that the
  dashboard does not have the attention of the person.

`handle_mouse` returns `Consumed::Yes` only when the event changed the
selection or a place of the rows. The loop of the program counts such an
event as an applied event, and it draws a frame for it alone
([ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md)).
These events draw no frame:

- a move of the pointer, and a release;
- a press on the thumb of a selected panel;
- a step of the wheel at the end of the rows.

The program does not pass an event of the mouse to the view while the dialog
that confirms the stop shows
([ADR 0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md)).

### The capture

The program captures the mouse after `ratatui::try_init`. `start_mouse`
writes three modes of the terminal:

- `ESC [?1000h` reports a press and a release of a button, and the wheel.
- `ESC [?1002h` reports a move while a button is down, which a drag needs.
- `ESC [?1006h` writes each event in the SGR form, which holds a column or a
  row above 223.

The program asks for no plain move, the mode `ESC [?1003h`. `end_mouse` writes
the three ends in the opposite order. The program calls it before
`ratatui::restore` when the loop ends: after a stop key, after a stop signal,
and after an error of the loop. It also calls it when the start of the
capture returns an error. `end_mouse_on_panic` puts a hook before the
panic hook of ratatui, so a panic also ends the capture.

The option `--no-mouse` and the variable `THUNDERBOX_NO_MOUSE` turn the
capture off. The variable takes the values of `THUNDERBOX_NO_STORE`: `1`,
`true`, `yes`, or `on`, in uppercase or lowercase letters. The keys still move
the view.

The example `full_embed` captures the mouse with `EnableMouseCapture` of
crossterm, and it passes each event to `handle_mouse`. That command also asks
for each plain move. The view returns `Consumed::No` for such a move, so the
example draws no frame for it. The example ends the capture before
`ratatui::restore`, and in its own panic hook.

### The help text and the status row

The help text names the option, the variable, the four keys, the mouse, and
the rules of the place. The status row adds no hint. Its list of the keys
takes 79 cells, so it fits a terminal of 80 columns. The hint `,. sort` needs
88 columns already. A hint such as `pgup pgdn rows` would need 95 columns.

## Consequences

- [ADR 0174](0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md)
  wrote the note `N rows do not fit.` in the bottom border. This record
  replaces that note with the two counts. The note of the strip panel stays.
- Rule 6 of [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md)
  stated that a table panel in the order of the data writes no note. This
  record replaces that rule. The table panel counts the rows above its view.
- The function `dropped_text` of `table.rs` writes the forms `↑N` and `↓N`.
  Section 1.5 of `CLAUDE.md` holds a row for them, and the row of `+3` no
  longer names a row.
- The budget of the frame with a panel of each kind rose from 3,539 to 3,545
  allocations. The table panel of that frame holds more rows than it shows.
  It now writes the count `N rows are above.` The two budgets of the scene
  `app` stayed at 8,150 and 15,178. Its top panel already wrote a note, and
  the count of the rows below took its place.
- A later change that adds a panel with rows that do not fit uses
  `RowPlace`, `Bar`, and the two counts. The map `rows` of the view and
  `handle_mouse` then need the new kind in the function `scrolls`.
- The capture takes the mouse from the terminal, so a drag no longer selects
  text. The option `--no-mouse` gives the mouse back.
- A terminal that does not know the modes ignores them. The keys still work.

## Measurements

The tests, on macOS arm64 with release 1.100.1, inside `nix develop`:

- `cargo nextest run --workspace` before the documents: 3,716 tests, and each
  passed.
- `crates/thunderbox-dashboard/tests/allocations.rs`: the frame with a panel
  of each kind made 3,545 allocations, and its budget of 3,539 failed. The
  frames of the scene `app` made 8,150 and 15,178 allocations, as before.
- A probe copied that test, and it added the bytes of each `alloc`,
  `alloc_zeroed`, and the new size of each `realloc`. It counted 631,784 bytes
  before the change and 631,883 bytes after it for the frame with a panel of
  each kind. It counted 1,764,389 and 1,764,387 bytes for the scene `app` on
  110 by 32 cells, and 4,569,047 and 4,569,026 bytes on 200 by 60 cells.

`python3 scripts/mutate.py docs/contributor/mutants/0194-the-view-of-the-rows.toml`
runs 32 mutants. The first run caught 28 and missed 4. Three of the 4 showed
a rule that no test held, and a new test now holds each:

- `a_held_sorted_table_panel_keeps_its_position_in_the_order` in
  `scroll_tests.rs` holds mutant 15.
- `the_buttons_of_the_bar_move_one_row` in `mouse_tests.rs` now moves down by
  one row from the middle of the rows, where one page gives another place. It
  holds mutant 20.
- `the_mouse_does_nothing_while_the_menu_is_open` in `group_tests.rs` holds
  mutant 24.

Each new test failed when its rule was out of the code, and it passed when
the rule was back. A second run of the four mutants caught 15, 20, and 24.
Mutant 18 changes no result, because `scroll` returns no place for a panel of
another kind. The file of mutants expects it to be missed, and it states that
reason.

| mutant | rule | result |
|---|---|---|
| 1 | the default place of a table panel in the order of the data is the newest rows | caught |
| 2 | a held table panel in the order of the data keeps the time of its first row | caught |
| 3 | a held place never passes the last page | caught |
| 4 | a move to the default place makes the view follow again | caught |
| 5 | a move of a table panel in the order of the data keeps the time of the first row | caught |
| 6 | a panel that shows every row draws no scroll bar | caught |
| 7 | the size of the thumb shows the part of the rows that the view shows | caught |
| 8 | a step of the wheel moves the rows by 3 rows | caught |
| 9 | the scroll bar of the selected panel takes the colour of its border | caught |
| 10 | the top border counts the rows above the view | caught |
| 11 | the bottom border counts the rows below the view | caught |
| 12 | one cell of the border line stands between the title and the count above | caught |
| 13 | the short form of the rows above takes the arrow up | caught |
| 14 | the sentence of one row above takes the singular | caught |
| 15 | a sorted table panel keeps the position of its first row | caught, after a new test |
| 16 | a top panel keeps the position of its first row | caught |
| 17 | the wheel moves the rows of the panel under the pointer | caught |
| 18 | the wheel over a panel of another kind does nothing | missed, as the file expects |
| 19 | a click on a panel selects it | caught |
| 20 | a click on a button of the bar moves the rows by one row | caught, after a new test |
| 21 | a click on the track moves the rows by one page | caught |
| 22 | a press on the thumb starts a drag | caught |
| 23 | an event that changes no place of the rows reports no use | caught |
| 24 | the mouse does nothing while the menu of the groups is open | caught, after a new test |
| 25 | a new order of the sort returns the view to the default place | caught |
| 26 | the key PgDn moves the rows by one page | caught |
| 27 | the key End shows the last rows | caught |
| 28 | the keys of the page do nothing on a panel of another kind | caught |
| 29 | the dialog takes no event of the mouse | caught |
| 30 | the variable THUNDERBOX_NO_MOUSE turns the capture off | caught |
| 31 | the option --no-mouse turns the capture off | caught |
| 32 | the program translates the key PageUp | caught |

The cast of the scene `scroll` holds each byte that the program wrote. It
holds `ESC [?1000h`, `ESC [?1002h`, and `ESC [?1006h` one time each, at the
start. It holds no `ESC [?1003h`. It holds the three ends one time each,
within the last 40 of its 9,723 characters.

## Designs that the project rejected

**The capture of the mouse off by default.** A person then needs an option to
use the wheel, and few people read the help text first. The owner chose the
capture by default, with `--no-mouse` for a person who selects text.

**The wheel moves the selected panel alone.** A person then clicks before each
use of the wheel, and the wheel over a panel moves another panel. The owner
chose the panel under the pointer.

**The view always returns to the default place at each refresh.** A refresh
comes each second or two, so a person could not read a row below the first
page. The owner chose to hold the place.

**A table panel holds its place by the position of the row.** The data source
adds a row at the end and drops a row at the start on each refresh. A view at
position 20 then shows a newer row at each refresh, and each row that the
person reads moves up by one row. The time of the first row stays with that row.
The project keeps the position only for a table panel that holds no time
column in a frame with every row.

**The mode `ESC [?1003h`.** That mode reports each move of the pointer, also
with no button down. The view does nothing with such a move. The program
would read an event for each cell that the pointer crosses, and it would wake
for each.

**A hint of the keys of the page in the status row.** The list of the keys
takes 79 cells. A hint of 14 cells and two spaces would need 95 columns, more
than the hint `,. sort` needs. The help text names the keys.

**The scroll bar inside the border, in the last column of the rows.** The
columns would then lose one cell when the bar comes, and they would move at
the moment when a row appears or leaves. The bar over the border keeps each
cell of the columns.

**A count of the rows in the form `+N` of the old note.** A sign `+` tells
nothing of the side of the view. The arrows `↑` and `↓` name the side in one
cell.
