# ADR 0139: A key shows the selected panel on the whole screen

| field | value |
|---|---|
| Status | Accepted. [ADR 0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md) replaces the rule for the keys that stop the program and the rule for the list of the keys of the full screen. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `crates/thunderbox-dashboard/src/full_screen.rs`, `fill_panel` and `places_of_screen` in `crates/thunderbox-dashboard/src/grid.rs`, `DashboardRuntime::set_full_screen` and `limits_for` in `crates/thunderbox-dashboard/src/runtime.rs`, `Snapshot::full_screen` in `crates/thunderbox-dashboard/src/snapshot.rs`, `DashboardView::render`, `DashboardView::dropped_panels`, `DashboardView::select`, and `Key::Esc` in `crates/thunderbox-dashboard/src/view.rs`, `crates/thunderbox-dashboard/examples/full_embed.rs`, `apply_key`, `translate`, `screen_areas`, `status_text_of`, `with_full_screen_key`, `status_row`, `FULL_SCREEN_KEY`, `BACK_KEY`, and `HELP` in `crates/thunderbox/src/main.rs` |
| Tests | `crates/thunderbox-dashboard/tests/full_screen.rs`, the module `tests` of `full_screen.rs`, the tests of `grid.rs`, `view.rs`, and `runtime.rs` that name the full screen, the module `full_screen_row_tests` of `main.rs`, `the_key_z_shows_the_selected_panel_and_esc_returns_and_a_second_esc_stops`, `tab_on_the_full_screen_shows_the_next_panel_and_the_selection_follows_it`, `a_burst_of_z_and_two_tab_keys_shows_the_third_panel_in_one_frame`, `each_other_key_keeps_its_work_on_the_full_screen`, `the_panel_of_the_full_screen_takes_the_whole_area_of_the_panels`, `the_help_text_names_the_keys_of_the_full_screen`, `the_help_text_lists_every_key_of_the_time_range`, `the_key_z_shows_one_panel_title_and_esc_shows_every_title_again` |
| Related | [ADR 0016](0016-a-program-that-holds-a-dashboard-holds-four-rules.md), [ADR 0021](0021-a-new-area-waits.md), [ADR 0022](0022-an-area-that-changes-no-point-limit-starts-no-set.md), [ADR 0024](0024-a-panel-that-the-renderer-drops-asks-for-nothing.md), [ADR 0027](0027-a-dropped-panel-keeps-its-answer.md), [ADR 0032](0032-each-rule-of-the-path-of-an-area-holds-a-test.md), [ADR 0052](0052-the-runtime-owns-the-collapse.md), [ADR 0053](0053-a-panel-that-appears-costs-a-set-of-queries.md), [ADR 0054](0054-the-program-binds-enter-and-space.md), [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md), [ADR 0128](0128-the-key-equals-makes-the-time-range-half-as-wide-as-the-key-plus-does.md), [ADR 0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md) |

## Context

The owner of the project asked for this feature with the words "make selected
panel "full screen" on key press with ESC to go back".

This record uses three terms:

- **The full screen** is the state in which one panel fills the whole area of
  the panels. The title bar, the row of the variables, and the status row stay.
- **The dashboard** is the state in which each panel takes its place on the
  grid.
- **A panel that can fill the area** is a panel that shows data. A row panel
  shows no data, so it cannot fill the area.

These facts held before this record:

- `DashboardView` holds the selection, and it draws the panels in the area that
  the program gives it.
- `DashboardRuntime` reads the area of the panels. It gives each panel the
  point limit of its own width, and it asks no data source about a panel that
  the renderer drops (ADR 0024).
- The keys `q` and `Esc` stopped the program. The program binds each key that
  changes what the runtime asks. A function of `thunderbox-dashboard` holds the
  default map of each group of keys (ADR 0035, ADR 0043, ADR 0054).
- The program binds no key `z`.

## Decision

The key `z` shows the selected panel on the whole area of the panels. The key
`z` or `Esc` then shows every panel again. The decision holds these rules.

### Owner of the state

1. The runtime owns the state, and each snapshot carries it.
   `DashboardRuntime::set_full_screen` changes the state, and
   `Snapshot::full_screen` carries a copy. The runtime writes each change into
   the channel at once. The function `publish` keeps the state of the channel,
   so a set of queries that started before a change cannot undo it. This is the
   shape of the collapse of ADR 0052.
2. `DashboardView::render`, `DashboardView::dropped_panels`, and the point limits
   of the runtime read one function for the place of each panel:
   `places_of_screen`. On the full screen, that panel takes the whole area, and
   every other panel takes no place. The renderer and the runtime therefore
   agree about the full screen, as they agree about the grid.

### Keys

3. thunderbox binds no key of its own. The function `full_screen_key` holds the
   default map, and the program passes each key to it. The program then passes
   the answer to `set_full_screen`, and it passes a new panel to
   `DashboardView::select`.
4. In the dashboard, `z` shows the selected panel. The key does nothing for a
   row panel, and nothing for a panel that a collapsed row panel hides.
5. On the full screen, `z` and `Esc` show the dashboard. `Tab` shows the next
   panel that can fill the area, and `Shift+Tab` shows the panel before. The
   step skips each row panel and each hidden panel. It starts at the panel on
   the screen. It answers also when no other panel can fill the area, and it
   then names the same panel.
6. `Esc` stops the program in the dashboard alone. `q` and `Ctrl+C` stop the
   program in both states. Each other key keeps its work on the full screen:
   the keys of the time range, `r`, `m`, and the keys of a variable.

### Size and queries

7. The panel draws at the whole area with every rule of its kind. Its point
   limit is the point limit of the whole width. A chart with a round step asks
   for the columns of the plot of that width.
8. `set_full_screen` compares the point limit of each panel before and after
   the change. It starts a set of queries at once when a panel that the new
   screen draws holds a new point limit. A panel that appears counts. The set
   keeps the answers, so the panel draws its answer at the new size until the
   set answers. A change that only hides panels starts no set, and it clears
   the error of each panel that it hides. An equal state does nothing.
9. The change of the state does not wait as a new area waits (ADR 0021). The
   program reports the same area of the panels in both states, and one key is
   one change.
10. On the full screen, the runtime asks a data source about no other panel.
    Each other panel keeps its answer (ADR 0027), as a panel that a collapsed
    row panel hides does (ADR 0053). The return to the dashboard therefore
    draws those answers at once, and it starts a set of queries for them.

### Screen

11. The full screen keeps the rows of the dashboard. The program decides the
    title bar by the panels that the dashboard drops, and not by the panels
    that the full screen drops (ADR 0119). The panel therefore takes exactly
    the area that the panels of the dashboard take.
12. A terminal that is too small for the dashboard can still show one panel on
    the whole area. On the full screen, `DashboardView::dropped_panels` counts
    the panels of that screen alone: 0, or 1 when the area is under 3 cells in
    a direction. The sentence `The terminal is too small for 1 panel.` then
    shows only when the area is too small for the one panel. The sentence of
    the dashboard returns after `Esc`.
13. A dashboard that never enters the full screen draws the screens of before,
    except for the hint of rule 14.

### Status row

14. In the dashboard, the row adds the hint `z full screen` after the list of
    the keys, and after the hint `enter fold` when that hint shows. It adds the
    hint only while the row holds it, as it adds `enter fold`. The footprint of
    the program comes after the hints, and the hints take their room first.
15. On the full screen, the list of the keys is `esc back`, two spaces, and the
    list of the dashboard. The row shows neither hint there. The key `Enter`
    does nothing on the full screen, and the list names `esc back` as the key
    that returns. The list keeps each rule of the list of the
    dashboard: it gives way as a whole beside a sentence, and the terminal cuts
    its end when it is the only text of a narrow row. Each sentence of the row
    keeps its rule.

### Help text

16. The help text names the keys `q`, `Esc`, and `z` in rows of their own. This
    record also repairs a row of the help text: the key `=` stands beside `+`,
    and the key `0` stands alone. ADR 0128 changed the work of `=` in `time_key`
    and checked the status row alone. No test compared the help text with the
    keys that `time_key` binds.

This record replaces one rule of ADR 0133: the text that the row writes before
the footprint now holds the hint `z full screen` as well. Each other rule of ADR
0133 holds.

## Consequences

**Two changes break a program that embeds thunderbox.** Every crate holds the
version 0.0.0, so the project took both:

- `Key` gains the variant `Esc`. An exhaustive `match` of a program no longer
  compiles.
- `Snapshot` gains the public field `full_screen`. A struct literal without
  `..` no longer compiles.

**The widths of the status row.** The list of the keys takes 75 cells. The
hint and its two spaces take 15 cells:

| status text | cells | the hint `z full screen` shows from |
|---|---|---|
| the list of the keys | 75 | 90 |
| the list and the hint `enter fold` | 87 | 102 |
| the list of the full screen | 85 | never |

The footprint of ADR 0127 and ADR 0133 takes the room that stays. The values
`cpu 0.8%` and `mem 24Mi` are invented:

| status text | the short form shows from | the whole footprint shows from |
|---|---|---|
| the list of the keys, which takes the hint at these widths | 110 | 132 |
| the list and both hints, for a dashboard with a row panel | 122 | 144 |
| the list of the full screen | 105 | 127 |
| the sentence of a held window, which takes no hint | 113 | 135 |

Before this record, the first two rows were 95 and 117, and 107 and 129.

**Four tests of ADR 0133 changed:**

| the name in ADR 0133 | the name now | the reason |
|---|---|---|
| `the_form_of_the_footprint_changes_at_95_and_117_cells_and_at_107_and_129_with_a_row_panel` | `the_form_of_the_footprint_changes_at_110_and_132_cells_and_at_122_and_144_with_a_row_panel` | The name states the widths. |
| `a_terminal_of_100_columns_shows_the_short_form_of_the_footprint_with_no_label` | `a_terminal_of_115_columns_shows_the_short_form_of_the_footprint_with_no_label` | A terminal of 100 columns now shows the hint and no footprint. |
| `the_hint_of_a_row_panel_takes_its_room_before_the_footprint` | the same name | The test now holds both hints, at 144, 143, 122, and 121 cells. |
| `the_two_rows_of_the_program_at_140_100_and_70_cells` | the same name | The rows at 140 cells and 100 cells hold the hint. |

**Other consequences:**

- A key that a person holds down costs one set of queries for each repeat, as
  a key of a row panel does. A held `Tab` on the full screen is such a key.
- A panel with a range such as `now-5m` keeps the answer of an older moment
  while the screen does not show it. The return draws that answer until the
  set of queries answers. A row panel that expands draws the same thing.
- A new time range on the full screen puts every panel back to the state that
  has no answer (ADR 0027). A new value of a variable does the same. The return
  then shows `loading…` until the set answers.
- A program that does not call `DashboardView::select` keeps a correct screen.
  The panel of the full screen draws as the selected panel all the same. After
  the return, the selection holds the panel of the key `z`.
- The key `Tab` selects a panel that the renderer drops (ADR 0024, item 2). The
  key `z` now shows such a panel on the whole area.
- The example `full_embed.rs` binds the same two keys. Its row of the keys is a
  copy of the list of the keys, and the hints are not in that list. Its row
  therefore does not change. No test reads the keys of the example. That was
  true before this record as well.

## Measurements

**The buffers of before.** A test that the project does not keep drew five
dashboards before the change and after it. The dashboards were the four files
of `dashboards` and `crates/thunderbox/src/default.toml`. Each one drew with no
answer and with an answer, at 3 selections, and at 7 sizes from 0 by 0 to 200
by 60 cells. The test wrote the symbol, the two colours, and the modifier of
each cell. The 210 buffers made one file of 10,619,780 bytes. The two files were
the same, and `cmp` found no difference.

**The test of each size.** The test
`each_kind_of_panel_draws_on_the_whole_area_without_a_panic` draws each kind of
panel on the full screen. Each pair of a width from 0 to 200 and a height from 0
to 60 holds 12,261 sizes, and that test took 206 seconds in a debug build. The
test holds 1,938 sizes: each width at the heights 0 to 5, and each height at the
widths 0 to 8, 37, 120, and 200. It takes 7.2 seconds.

**The step of `CLAUDE.md` section 4.3.** The writer took each rule out of the
code in turn and ran `cargo test --no-fail-fast`:

- 29 changes for rules 1 to 13. 28 of them made one test or more fail. One
  change made the example `full_embed.rs` stop on `Esc` on the full screen. It
  made no test fail, because no test reads the keys of the example.
- The first change of the guard of an equal state made no test fail either.
  The comparison of the point limits already starts no set. A test then
  gained a check of the channel, and the change fails that test now.
- 9 changes for rules 14 to 16. Each one made one test or more fail.

## Designs that the project rejected

- **The view holds the state, and the program reports it on each wake.** This
  is the shape of the marker. A program that forgets the report draws a panel
  on the whole area. The runtime then asks for the points of its place on the
  grid. A panel that the terminal is too small for then reads `loading…` for
  ever. ADR 0052 rejected the same shape for the collapse, for the same fault.
- **The view takes `Tab` on the full screen, and the program then tells the
  runtime.** A program that forgets that step moves an unseen selection, and
  the screen does not change. The rule `full_screen_key` takes `Tab` first, so
  one call holds the step.
- **`Tab` asks for nothing when no other panel can fill the area.** The key
  then reaches the view, and the view moves the selection to a row panel that
  the screen does not show. The test
  `tab_on_the_full_screen_of_the_only_panel_that_can_fill_the_area_keeps_that_panel`
  fails for that design.
- **The change of the state waits as a new area waits.** The panel would draw
  the points of its small place for 250 milliseconds or more. A key is one
  change, and not a stream of areas, so the wait holds back nothing.
- **The full screen decides the title bar by its own panel.** On a short
  terminal, the dashboard leaves out the title bar and the full screen draws
  it. The area of the panels then changes by one row on each change of the
  state. That new area waits for 250 milliseconds, and the return can then
  start a second set of queries. The test
  `the_panel_of_the_full_screen_takes_the_whole_area_of_the_panels` fails for
  that design.
- **The hint `z full screen` inside the list of the keys.** The list would take
  90 cells, and it would no longer fit a terminal of 80 columns.
- **On the full screen, the list drops its keys one at a time.** The list of 85
  cells would then keep `esc back` beside a sentence on a narrower row. The
  list of the dashboard gives way as a whole, and the two lists keep one rule.
