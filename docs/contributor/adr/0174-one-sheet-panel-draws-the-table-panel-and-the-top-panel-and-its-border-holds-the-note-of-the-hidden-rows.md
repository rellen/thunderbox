# ADR 0174: One sheet panel draws the table panel and the top panel, and its border holds the note of the hidden rows

| field | value |
|---|---|
| Status | Accepted. [ADR 0194](0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md) replaces the rule for the note of the hidden rows. |
| Recorded | 2026-12-09 |
| Source | The owner of the project asked "how could we make "the most recent..." and "processes" panels specialisations of a common tabular panel", and then wrote "do option 1 with item 1 as ADR 0174" on 2026-12-09. Option 1 was one widget in the code with two kinds in the dashboard file. Item 1 was the bottom title of the border for the note of the hidden rows. |
| Code | `crates/thunderbox-widgets/src/sheet_panel.rs`, `crates/thunderbox-widgets/src/table.rs`, `crates/thunderbox-widgets/src/top.rs`, `crates/thunderbox-widgets/src/strip.rs`, `crates/thunderbox-dashboard/src/view.rs` |
| Tests | `the_note_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style`, `the_short_note_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style`, `the_note_of_a_selected_panel_keeps_the_focused_border_around_it`, `the_note_of_the_charts_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style`, and `the_short_note_of_the_charts_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0046](0046-a-top-list-is-a-kind-of-panel-of-its-own.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) |

## Context

The table panel and the top panel held two structs with the same eight fields.
They held the same six builder methods. Their two `render` methods differed in
one call. A change to a builder method needed two edits.

The top panel and the strip panel drew the note of the hidden rows by hand. Each
panel computed a `Rect` of one row on the bottom border and rendered a `Line`
into it. The border of `ratatui-widgets` 0.3.2 can draw that note itself, as a
right aligned bottom title.

## Decision

The project keeps the two kinds `table` and `top` in the dashboard file, and
each other rule of [ADR 0046](0046-a-top-list-is-a-kind-of-panel-of-its-own.md)
holds. In the code, one struct `SheetPanel<'a, K>` draws both. `TablePanel` is
the name of `SheetPanel<'a, Recent>`, and `TopPanel` is the name of
`SheetPanel<'a, Ranked>`.

1. The public names, the signatures of `new`, and the builder methods do not
   change. Only `TopPanel` holds `sort_by`.
2. A private enum `Rule` holds the row rule. The marker type `K` chooses which
   `new` exists, and it chooses which panel holds `sort_by`. One `render` calls
   `collect` for `Rule::Recent` and `rank` for `Rule::Largest`.
3. `view.rs` writes the shared chain of builder calls one time, in the function
   `sheet`.
4. When rows are hidden and the note is not empty, the border of the top panel
   takes the note as `title_bottom(...right_aligned())` in the style
   `theme.muted`. The strip panel takes its note of the hidden charts in the
   same way.
5. No cell of any screen changes, so the change records no picture.

## Consequences

A later change to a builder method needs one edit. A later row rule needs a new
marker type and a new variant of `Rule`.

The cells of the note stay as before: the same place, the same style, and the
same corners and border. The five tests of the field Tests read each cell of the
bottom row, and they passed on `main` before the change.

## Measurements

Each rule was taken out of the code in turn, and `cargo test --no-fail-fast` ran.

| rule taken out | tests that fail |
|---|---|
| the bottom title of the top panel | six tests of `top.rs`, which include the three tests of the field Tests |
| the bottom title of the strip panel | five tests of `strip_tests.rs` and one test of `crates/thunderbox/tests/default_dashboard.rs` |
| the style `theme.muted` of the note, changed to `theme.text` | the three tests of `top.rs` and the two tests of `strip_tests.rs` that read the style |
| the row rule of the table panel, which calls the rule of the top panel | seven tests of `table.rs`, one test of `crates/thunderbox-dashboard/tests/panels.rs`, and three tests of `crates/thunderbox-dashboard/tests/number_gradient.rs` |

## Designs that the project rejected

**A sealed trait for the row rule.** `SheetPanel` would take a type parameter
that implements a trait with one method. The method returns types of the
module `table` that are not public. The lints `private_bounds` and
`private_interfaces` then fail, unless the project makes those types public.
The marker type with a private enum needs no new public item beyond the
struct `SheetPanel` and the two markers.

**An enum of row rules inside one struct, with no type parameter.** Each name
needs its own `new`, and `sort_by` would exist on the table panel. Two public
names need two types.

**Two thin structs around a common core.** Each builder method is then written
two times, which is the fault that this record removes.
