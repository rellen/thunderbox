# ADR 0188: The keys of the sort put the rows of a table panel or a top panel in order by another column

| field | value |
|---|---|
| Status | Accepted. [ADR 0189](0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md) replaces the consequence about the column `cputime`: the column holds seconds, so the keys put the largest CPU time first. [ADR 0194](0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md) replaces the rule for the rows of a table panel in the order of the data. [ADR 0202](0202-the-key-i-reverses-the-order-of-a-table-panel-or-a-top-panel.md) replaces the rule that no key changes the direction of a column. |
| Recorded | 2026-12-17 |
| Source | A request of the owner of the project, on 2026-12-17. |
| Code | `crates/thunderbox-widgets/src/order.rs`, `crates/thunderbox-widgets/src/sheet_panel.rs`, `crates/thunderbox-widgets/src/table.rs`, `crates/thunderbox-widgets/src/top.rs`, `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-dashboard/src/view.rs`, `SORT_KEY`, `with_sort_key`, `with_full_screen_key`, `status_row`, and `HELP` in `crates/thunderbox/src/main.rs` |
| Tests | The tests of `crates/thunderbox-widgets/src/sort_tests.rs`, of `crates/thunderbox-dashboard/src/sort_tests.rs`, and of `crates/thunderbox/src/sort_tests.rs`. The tests `compare_*`, `key_of_*`, and `step_from_*` of `crates/thunderbox-widgets/src/order.rs`. The tests `a_table_panel_and_a_top_panel_read_the_columns_that_a_key_of_the_sort_selects`, `an_empty_list_of_sortable_columns_turns_the_keys_off_and_survives_a_round_trip`, `a_panel_that_states_no_sortable_column_writes_no_field`, `validate_returns_an_error_for_a_sortable_list_on_a_panel_that_is_not_a_table_or_a_top`, and `validate_returns_an_error_for_a_sortable_column_with_an_empty_name` of `crates/thunderbox-core/src/dashboard.rs`. The file `docs/contributor/mutants/0188-the-keys-of-the-sort.toml` holds one mutant for each rule. |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0046](0046-a-top-list-is-a-kind-of-panel-of-its-own.md), [ADR 0063](0063-a-narrow-top-panel-drops-the-sort-column.md), [ADR 0083](0083-a-column-can-hold-identifiers.md), [ADR 0110](0110-the-title-of-a-panel-and-the-header-of-a-table-are-bold.md), [ADR 0120](0120-the-process-list-shows-the-user-of-each-process.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md), [ADR 0174](0174-one-sheet-panel-draws-the-table-panel-and-the-top-panel-and-its-border-holds-the-note-of-the-hidden-rows.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md) |

## Context

A top panel puts its rows in order by the column that its field `sort` names.
A table panel keeps the order of the data. A person who runs the program cannot
change either order. The list of the processes of the built-in dashboard
therefore always shows the processes in order by `cpu`. A person who looks for
the process that uses the most memory must edit the dashboard file.

The owner of the project asked for two keys. The key `,` and the key `<` move
the order to the column at the left. The key `.` and the key `>` move it to the
column at the right. A column of numbers puts the largest number first, and a
column of text puts its text from A to Z. A mark beside the header shows the
order, and no header moves when the order moves.

Before this record, three records stated that a top panel never takes its order
from a column of text or from an identifier:

- Rule 4 of [ADR 0083](0083-a-column-can-hold-identifiers.md): the field
  `sort = "pid"` returns the error `No column of numbers shows the header "pid".`
- Rule 6 of [ADR 0120](0120-the-process-list-shows-the-user-of-each-process.md):
  the field `sort = "user"` returns the same error.
- Rule 7 of [ADR 0180](0180-the-list-of-the-processes-shows-the-cpu-time-of-each-process.md):
  the field `sort = "cputime"` returns the same error.

The owner asked that every column can give the order, so these three rules
change.

## Decision

1. **The keys.** `DashboardView::handle_key` reads the key `,` and the key `<`
   as `SortStep::Left`. It reads the key `.` and the key `>` as
   `SortStep::Right`. The keys act on the panel that the other keys of the view
   reach: the panel of the full screen, or else the selected panel. They act
   only on a table panel or a top panel whose keys are on. On every other panel
   the view does not use the key, and it returns `Consumed::No`.
2. **The direction of each column.** `compare` of `order.rs` holds the rule:
   - A column of numbers puts the largest number first. An identifier is a
     column of numbers, so it does the same.
   - A time column puts the newest time first.
   - A column of text puts its text in the order from A to Z. The order compares the
     Unicode code points, one character at a time. This order is the order of
     `str::cmp` of Rust, and it is the same as the order of the bytes of
     UTF-8. A capital letter of English comes before each small letter.
   - A column of `true` and `false` compares the two words, so `false` comes
     first.
   - A row that holds no value comes last. A number that is not finite counts
     as no value.
   - The sort is stable. Two rows that hold the same value keep the order of
     the data.
   No key changes the direction of a column.
3. **The field `sort`.** The field `sort` of a top panel can name every column:
   a column of numbers, of text, of time, or an identifier. The field returns
   an error for a name that no header shows. The error reads
   `No column shows the header "NAME".` A panel
   that states no `sort` field still takes its first column of numbers that is
   not an identifier. The field stays a field of the top panel alone, as
   [ADR 0046](0046-a-top-list-is-a-kind-of-panel-of-its-own.md) states.
4. **The settings of a top panel.** The fields `unit` and `decimals` and the
   thresholds and the gradient of a top panel stay with its first column: the
   column that `sort` names, or the default column. A key moves the order and
   not the settings. [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md)
   states why these settings fit one column alone.
5. **The ends of the list.** On a top panel, the key `.` on the last sortable
   column selects the first, and the key `,` on the first selects the last. A
   table panel also holds the order of the data as one more place. The key `.`
   on the last sortable column returns to that order, and the key `,` on the
   first sortable column does the same. From the order of the data, the key
   `.` selects the first sortable column and the key `,` selects the last.
6. **The rows of a sorted table panel.** A table panel in the order of a column
   shows the first rows of that order that fit. It counts the rows that it
   drops in the note of the bottom border, with the words of the note of the
   top panel. A table panel in the order of the data still shows the last rows,
   and it writes no note, as before.
7. **The field `sortable`.** Every column of a table panel or a top panel is
   sortable by default. The field `sortable` names the headers of the columns
   that the keys select. The keys follow the order of the columns on the
   screen, and not the order of the list. A name that no header shows has no
   effect, because a data source can drop a column. The field `sortable = []`
   turns the keys off. `Dashboard::validate` returns an error for the field on
   a panel of another kind, also for an empty list. It returns an error for an
   empty name. A column of the list that is not sortable keeps its place in
   the order. A key from such a column moves to the nearest sortable column.
8. **The mark.** The header of the column that gives the order keeps its line,
   as [ADR 0110](0110-the-title-of-a-panel-and-the-header-of-a-table-are-bold.md)
   states. It also carries the arrow `▼` for a column that puts its largest
   value first, or the arrow `▲` for a column of text. The arrow carries no
   line. Each sortable column keeps one cell of its width for the arrow, and
   the cell is a space while the column gives no order. The text of the header
   therefore has one cell less than the column. The arrow stands after a header
   at the left of its column, and before a header at the right of its column.
   The text of a header at the right then stays above the last digit of each
   number. No width of a column depends on the order, so no header and no
   column moves when the order moves.
9. **The state.** `DashboardView` keeps the chosen column of each panel in
   memory, in the map `sorts`. The methods `sort` and `set_sort` read and set
   it. The key `0` and the key `r` keep it. The program never writes it to the
   dashboard file. A chosen column that no header shows leaves the order of the
   dashboard: the order of the data on a table panel, and the order of `sort`
   on a top panel. It writes no error.
10. **The hint.** The status row adds the hint `,. sort` while the panel that a
    key reaches takes the keys of the sort. `with_sort_key` adds the hint in
    the place of the hint `enter group`. A panel of groups is a time series
    panel, so the two hints never show together. The hint follows the list of
    the keys, the hint `enter fold`, or the list of the full screen. The hint
    `z full screen` then follows the hint `,. sort` when the longer row fits.
11. **The help text.** `HELP` names the keys `,` `<` and `.` `>` with a
    sentence each, and a section `Sort` states the rules.

## Consequences

- The list of the processes of the built-in dashboard can show the processes in
  order by memory, by name, by user, or by number. No edit of a file is
  necessary.
- The header of each sortable column is one cell narrower for its text. A
  header that filled its column before now loses its last character to the
  cell of the arrow. The field `sortable` gives the cell back to each column
  that it does not name.
- The hint `,. sort` is shorter than the hint `enter fold`. The rule "each hint
  is longer than the hint before it" therefore no longer holds for this hint.
  A row of 88 to 90 columns shows `,. sort` without `enter fold`.
- A key can choose a column that a narrow top panel does not draw. The order
  then follows a column that the person does not see.
  [ADR 0063](0063-a-narrow-top-panel-drops-the-sort-column.md) states that
  question for the column of `sort`, and it stays Proposed.
- The column `cputime` of the data source `sysinfo` is text with spaces at the
  left. A key that selects it puts the rows in the order of that text from A to Z.
  That order is not the order of the times. A space comes before each
  digit, so a short text comes first: `1033h` stands before `0:14:51`, and
  `177:11:08` stands last. A column of numbers for the time would give the
  order of the times. This record does not change the data source.
- The column `pid` is an identifier. A key that selects it puts the largest
  number first.
- This record replaces rule 4 of ADR 0083, rule 6 of ADR 0120, and rule 7 of
  ADR 0180. Each of those records names this record in its status.
- The table panel still states no field `sort`. ADR 0046 holds.

## Measurements

The budgets of the allocations of [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md)
stay as they are. The command
`cargo nextest run -p thunderbox-dashboard --test allocations` passes with the
budgets 8141 for the dashboard `app`, 15162 for the large dashboard, and 3527
for the dashboard of every kind. A first draft of `collect` copied each header
into a list, and the frame of every kind then took 3532 allocations. The draft
that reads each header from the frame, one at a time, takes 3527 again.

The widths of the status row, in characters:

| row | width |
|---|---|
| the list of the keys and `,. sort` | 88 |
| the list, `enter fold`, and `,. sort` | 100 |
| the list, `,. sort`, and `z full screen` | 103 |
| the list, `enter fold`, `,. sort`, and `z full screen` | 115 |
| the list of the full screen and `,. sort` | 94 |

The tests of `crates/thunderbox/src/sort_tests.rs` hold each width, and one
column less.

The command
`python3 scripts/mutate.py docs/contributor/mutants/0188-the-keys-of-the-sort.toml`
ran 32 mutants. The first run caught 30 of them and missed two:

- Mutant 27 took the list `sortable` away from the panel that the view draws.
  No test of the view drew a header that the list changes. The test
  `the_view_gives_the_list_sortable_to_the_panel_that_it_draws` now catches
  it. A second run of that mutant gave the result caught.
- Mutant 32 gives the status row the fact `sorts: false` in `draw_frame`. That
  function writes to the terminal of the program, and no test calls it. The
  line `groups` of ADR 0169 has the same gap. The file of mutants states the
  result missed for this mutant, with that reason.

## Designs that the project rejected

**A key that changes the direction.** The owner of the project asked for one
direction for each kind of column. A second key would need a second hint and a
second mark.

**One sort of the order of the data in the list of a top panel.** A top panel
always shows a list in an order of its own. The order of the data of a list of
processes is the order of the data source, and it tells a person nothing. The
keys of a top panel therefore wrap from the last column to the first.

**A cell for the arrow only while the column gives the order.** The text of the
header then moves by one cell each time that the order moves. The owner of the
project asked that no header moves.

**The arrow at the right of every header.** The arrow of a header at the right
of its column then stands above the space at the right of the numbers. The
text of the header then moves one cell to the left of the last digit.

**The settings of a top panel move with the order.** A threshold of 85 on the
share of the processor then colours each count of bytes, because each count
passes 85. ADR 0007 states that fault.

**Case-blind order of text.** A rule that puts `apple` before `Zed` needs a
choice of a locale, and the program reads no locale. The order of the code
points is the order of Rust, and it costs no allocation.

**An error for a chosen column that no header shows.** A data source can drop
a column between two refreshes. The panel then keeps its order of the
dashboard, and it shows the rows.

**The keys write the order to the dashboard file.** The program never writes
the dashboard file. A person who wants a fixed order states the field `sort`.
