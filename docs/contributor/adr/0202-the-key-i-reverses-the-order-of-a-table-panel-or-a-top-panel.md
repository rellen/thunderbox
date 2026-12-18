# ADR 0202: The key i reverses the order of a table panel or a top panel

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | The owner of the project wrote "yes we need one" on 2026-12-18, as the answer to the question whether the keys of the sort need a key that reverses the order. |
| Code | `compare_in` in `crates/thunderbox-widgets/src/order.rs`; `collect` in `crates/thunderbox-widgets/src/table.rs`; `rank` in `crates/thunderbox-widgets/src/top.rs`; `SheetPanel::reverse` in `crates/thunderbox-widgets/src/sheet_panel.rs`; `DashboardView::reversed`, `DashboardView::set_reversed`, `DashboardView::set_sort`, and the key `i` of `DashboardView::handle_key` in `crates/thunderbox-dashboard/src/view.rs`; `SORT_KEY` and `HELP` in `crates/thunderbox/src/main.rs` |
| Tests | The tests `compare_in_*` of `crates/thunderbox-widgets/src/order.rs`. The tests of `crates/thunderbox-widgets/src/reverse_tests.rs`. The tests `the_key_i_*` and `a_new_column_of_the_sort_starts_in_its_own_direction` of `crates/thunderbox-dashboard/src/sort_tests.rs`. The test `the_reverse_order_returns_the_rows_to_their_default_place` of `crates/thunderbox-dashboard/src/mouse_tests.rs`. The tests of `crates/thunderbox/src/sort_tests.rs`. The file `docs/contributor/mutants/0202-the-key-i-reverses-the-order.toml` holds one mutant for each rule. |
| Related | [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md), [ADR 0194](0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md), [ADR 0195](0195-the-list-of-the-processes-shows-the-share-over-the-life-and-sorts-by-the-lazy-order-of-btop.md) |

## Context

ADR 0188 gave each kind of column one direction. A column of numbers puts its
largest number first. A time column puts its newest time first, and a column
of text puts its text from A to Z. That record rejected a key that changes the direction,
because the owner of the project then asked for one direction for each kind.

The lazy order of ADR 0195 put a question again. A person who looks for the
idle processes, or for the newest process, needs the smallest value first.
The program btop offers a key for that order, and in btop a reversed order
lifts no process. The owner of the project answered "yes we need one" on
2026-12-18.

The key `r` already refreshes every panel. The key `i` was free. No key of
the program and no key of the menu of the groups used it.

## Decision

1. **The key.** The key `i` reverses the order of the panel that a key of the
   sort reaches. The key `I` does the same, as `<` does what `,` does. A
   second press gives the order of the column again. The key reaches the same
   panels as the keys of the sort: the selected table panel or top panel whose
   keys are on, or that panel on the full screen.
2. **The reverse order.** `compare_in` reverses the result of `compare` of
   ADR 0188. A column of numbers then puts its smallest number first. A time
   column puts its oldest time first, and a column of text puts its text from
   Z to A. A row
   with no value still comes last, and two equal rows still keep the order of
   the data.
3. **The arrow.** The arrow beside the header points the other way. A column
   of numbers then shows `▲`, and a column of text shows `▼`.
4. **A new column.** A key of the sort that selects another column clears the
   reverse. Each column therefore starts in its own direction, as ADR 0188
   states. The key `i` on a table panel in the order of the data does
   nothing, because that order has no column. The view still reports that it
   used the key, as it does for a key of the sort.
5. **No lift.** A reversed order lifts no row of the lazy order of ADR 0195,
   as btop lifts no process in a reversed order.
6. **The place of the view.** A change of the direction returns the view of
   the rows to the place that follows the data. ADR 0194 states that rule for
   a new order of the sort.
7. **The memory.** The view keeps the reverse of each panel in memory alone,
   as it keeps the order. The program never writes it to the dashboard file.
8. **The hint.** The hint of the keys of the sort reads `,.i sort`. It takes
   one cell more than `,. sort`. The list of the keys and the hint therefore
   need 89 columns, and 104 columns beside the hint `z full screen`.

## Consequences

- A person can reverse each column of each table panel and top panel. The
  dashboard file holds no field for the direction, so each start of the
  program shows the direction of each column again.
- The help text names the key in the list of the keys and in the section
  `Sort`. The reference pages of the table panel, of the top panel, and of
  the command line state the rules.
- A terminal of 88 columns now shows no hint of the sort. The hint `,. sort`
  fitted that width.
- The data order of a table panel stays one order. A later change that adds
  a reverse of the data order needs a new record.

## Designs that the project rejected

**The key `r`.** The key `r` refreshes every panel. A second purpose on the
same key breaks a habit of each person who uses the program.

**A reverse that stays across columns.** The view could keep the reverse when
a key of the sort selects another column. btop does so. A person then meets
the smallest share first on a column that the person never reversed, and the
arrow is the only sign. ADR 0188 gives each column its own direction, so a
new column clears the reverse.

**A reverse that keeps the lift.** The lift moves a busy process to the top.
In a reversed order, the top holds the idle processes, so a lift there mixes
two orders. btop turns the lift off in a reversed order, and this project
does the same.
