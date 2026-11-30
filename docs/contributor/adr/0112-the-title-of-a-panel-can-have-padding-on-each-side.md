# ADR 0112: The title of a panel can have padding on each side

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `TitlePadding` and the field `title_padding` of `Dashboard` in `crates/thunderbox-core/src/dashboard.rs`, `Theme` in `crates/thunderbox-widgets/src/theme.rs`, `panel_block`, `title_padding_texts`, and `top_border_text` in `crates/thunderbox-widgets/src/panel.rs`, `view_of` in `crates/thunderbox/src/main.rs`, `crates/thunderbox-dashboard/examples/full_embed.rs` |
| Tests | the tests that name `title_padding` in `crates/thunderbox-core/src/dashboard.rs`, the tests of `top_border_text` in `crates/thunderbox-widgets/src/panel.rs`, `crates/thunderbox-widgets/tests/title_padding.rs`, `the_field_title_padding_of_the_file_reaches_the_border_of_a_panel_on_the_screen` in `crates/thunderbox/src/main.rs` |
| Related | [ADR 0110](0110-the-title-of-a-panel-and-the-header-of-a-table-are-bold.md) |

## Context

The user wrote these words: `there should be optional padding on either side of
panel titles - space, or unicode box-drawing characters (e.g. top-left and
top-right`.

Before this record, the title stood in the cell after the top-left corner of
the border: `╭cpu─────╮`. The dashboard file held no field for the title of a
panel other than `title`.

## Decision

1. **Four forms.** The padding of a title is one of these:
   - `none`, the default: `╭cpu─────╮`;
   - `space`, one space on each side: `╭ cpu ────╮`;
   - `corners`, a corner of the border on each side, so the border steps round
     the title: `╭─╮cpu╭───╮`. The left character is the top-right corner of
     the border type, and the right character is the top-left corner. One cell
     of the border line stays between the corner of the panel and the left
     character;
   - a stated text for each side, for example `left = "┤ "` and
     `right = " ├"`: `╭─┤ cpu ├──╮`. A stated text follows the rule of the
     corners. One cell of the border line stays before it, unless the text
     starts with a space.
2. **The style.** A padding character that is not a space takes the style of the
   border, also the border of a panel that has the focus. A space takes the
   style of the title. The title keeps the style `Theme::title`.
3. **The field of the dashboard file.** The top level of the file gains
   `title_padding`. It takes a name, `"none"`, `"space"`, or `"corners"`, or a
   table with the keys `left` and `right`. It applies to every panel that has a
   border, and no panel states it for itself. An unknown name and an unknown
   key of the table are errors of the TOML reader, as the errors of the other
   fields. A stated text holds 1 to 4 characters and no control character, and
   `Dashboard::validate` returns an error for each other text. Both keys of the
   table are necessary.
4. **The widgets library.** `Theme` gains the field `title_padding`, with the
   default none. `panel_block` is the one place that draws the padding, and it
   takes the width of the area. The program and the example `full_embed` copy
   the field of the dashboard into the theme that they give to the view.
5. **A title that does not fit.** The panel measures the width in cells. When
   the title with its padding does not fit in the top border, the panel draws
   the title with no padding. A title that still does not fit is cut as before.
6. **An empty title** takes no padding.
7. **A row panel** has no border, so the padding does not reach it.
8. The built-in dashboard does not change. The default is none, so no screen of
   the program that stated no padding changes.

## Consequences

- A program that builds a `Theme` with a struct literal and no
  `..Theme::default()` must state the field `title_padding`, as ADR 0110 states
  for the field `header`.
- `panel_block` takes a fourth argument, the width of the panel. The function
  is private to the crate, so no program is affected.
- `Dashboard` gains a public field. A program that builds a `Dashboard` with a
  struct literal and no `..Dashboard::default()` must state the field
  `title_padding`.
- One scene, `title_padding`, records the field.

## Measurements

The author took each rule out of the code in turn, and ran
`nix develop -c cargo test --no-fail-fast`. Each row names one change and the
tests that failed.

| change | tests that failed |
|---|---|
| the corners swap their two characters | the tests of the form `corners` in the library, the test of the program |
| the form `space` writes no space | the test of the form `space`, the test of the program |
| a stated text keeps no cell of the border before it | `a_stated_text_keeps_one_cell_of_the_border_before_it`, the test of the program |
| a text that starts with a space keeps the cell | `a_stated_text_that_starts_with_a_space_keeps_no_cell_of_the_border` |
| every padding character takes the style of the title | 3 tests of `title_padding.rs` |
| every padding character takes the style of the border | `the_form_space_draws_a_space_in_the_style_of_the_title` |
| the border of the focus is ignored | `a_padding_character_takes_the_style_of_the_border_of_a_panel_that_has_the_focus` |
| `panel_block` ignores the padding | 10 tests |
| the test of the fit is removed | 3 library tests |
| the test of the fit counts characters, not cells | `the_width_of_the_title_counts_cells_and_not_characters` |
| an empty title takes the padding | `an_empty_title_takes_no_padding` and `an_empty_title_takes_no_padding_in_a_panel` |
| the program does not copy the field into the theme | the test of the program |
| the limit of a stated text is 5 characters | `title_padding_returns_an_error_for_a_text_of_a_wrong_length` |
| a control character is allowed | `title_padding_returns_an_error_for_a_control_character` |
| `Dashboard::validate` skips the check of the padding | the two tests of the length and of the control character |
| a row panel draws the padding | `a_row_panel_draws_the_same_cells_with_and_without_padding` |

## Designs that the project rejected

- **The field on each panel.** Nobody asked for two styles on one screen. A
  later record can add the field to a panel.
- **The padding as the default.** Each picture would change, and the user asked
  for an option.
- **Only the two named forms, with no stated text.** A person could not then
  choose the characters `┤` and `├`.
- **The padding inside the text of `title`.** The style of the border could not
  reach the padding, and each title would repeat it.
