# ADR 0110: The title of a panel and the header of a table are bold

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `Theme` in `crates/thunderbox-widgets/src/theme.rs`, `panel_block` in `crates/thunderbox-widgets/src/panel.rs`, the header row in `crates/thunderbox-widgets/src/table.rs`, `RowPanel` in `crates/thunderbox-widgets/src/row.rs` |
| Tests | `the_default_theme_gives_a_bold_title_and_a_bold_header`, `each_kind_of_panel_draws_a_bold_title`, `a_panel_that_shows_a_message_draws_a_bold_title`, `a_panel_that_holds_the_focus_draws_a_bold_title`, `a_row_panel_draws_a_bold_title_open_and_collapsed`, `the_header_of_a_table_is_bold_and_the_body_is_not`, `the_header_of_a_top_panel_is_bold_and_the_body_is_not`, `the_header_of_the_column_that_gives_the_order_is_bold_and_underlined`, `a_theme_with_a_plain_title_gives_a_plain_title_and_a_plain_header`, `the_labels_of_an_axis_and_of_a_legend_are_not_bold` in `crates/thunderbox-widgets/tests/bold.rs` |
| Related | none |

## Context

The user wrote these words: `panel and table headings should be bold`.

Before this record, three parts read the style `Theme::title`. These parts
were the title of a panel, the header row of a table, and the title of a row
panel. That style held a grey
colour and no modifier. A heading then looked like the text around it.

## Decision

1. The title of a panel is bold. This rule holds for every kind of panel, with
   the focus and without the focus. It also holds for a panel that shows a
   message: `loading…`, `no data`, or an error.
2. The title of a row panel is bold, open and collapsed.
3. The header row of the table panel and of the top panel is bold. The line
   under the header of the column that gives the order stays.
4. The default theme holds the rule. `Theme::default()` gives `title` the bold
   modifier. The theme also gains a field `header`, which styles the header row
   of a table, and the default theme gives it the bold modifier. A panel adds
   no modifier of its own. A program that embeds a panel with a theme of its
   own keeps its own styles.
5. Nothing else changes. The colours stay. These parts are not headings, and
   they stay as they are:
   - the labels of an axis, and the legend;
   - the status row, and the row of the variables;
   - a number, and the note of a panel;
   - the name of a series on a stat tile, and the label of a bar.
6. No field of the dashboard file changes.

## Consequences

- A terminal that draws bold as a brighter colour shows a brighter title and a
  brighter header.
- Each picture that shows a title or a table header changes, so the pictures of
  those scenes were recorded again.
- `Theme` gains a public field. A program that builds a `Theme` with a struct
  literal and no `..Theme::default()` must state the field `header`.

## Measurements

The author took each rule out of the code in turn, and ran
`nix develop -c cargo test --no-fail-fast -p thunderbox-widgets`. Each row
names one change and the count of the tests that failed.

| change | tests that failed |
|---|---|
| the default `title` loses the bold modifier | 5 |
| the default `header` loses the bold modifier | 4 |
| `panel_block` ignores `theme.title` | 6 |
| `RowPanel` ignores `theme.title` | 1 |
| the table ignores `theme.header` | 3 |

## Designs that the project rejected

- **The bold modifier in each panel.** A program that embeds a panel with a
  theme of its own could then not turn the bold off.
- **A field of the dashboard file.** Nobody asked for it.
- **A bold legend and bold labels of an axis.** They are not headings.
