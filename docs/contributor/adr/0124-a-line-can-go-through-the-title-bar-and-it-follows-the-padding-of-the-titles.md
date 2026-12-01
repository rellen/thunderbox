# ADR 0124: A line can go through the title bar, and it follows the padding of the titles

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `TitleBarLine` and `Dashboard::title_bar_line_in_effect` in `crates/thunderbox-core/src/dashboard.rs`, `title_bar`, `plain_pieces`, `vertical_pieces`, `lined_pieces`, `TitleBar`, and `BarKind` in `crates/thunderbox/src/main.rs`, `crates/thunderbox/src/default.toml`, `CLAUDE.md` |
| Tests | `title_bar_line_takes_each_of_its_seven_values_and_the_file_writes_it_back`, `title_bar_line_returns_an_error_for_an_unknown_name_and_lists_the_names`, `title_bar_line_returns_an_error_for_a_table_with_a_bad_text_and_names_the_field`, `title_bar_line_returns_an_error_for_a_table_with_a_wrong_key`, `a_dashboard_with_no_title_bar_line_takes_the_form_of_its_title_padding`, `a_stated_title_bar_line_wins_over_the_title_padding`, `the_writer_leaves_out_a_title_bar_line_that_the_dashboard_does_not_state`, `the_side_texts_of_each_form_match_the_form`, `the_form_none_gives_the_title_bar_of_adr_0119_at_every_width_from_0_to_140`, `the_form_none_draws_the_same_cells_and_the_same_styles_as_adr_0119`, `each_form_draws_the_exact_row_at_116_cells`, `each_form_draws_the_exact_row_at_60_cells`, `each_form_fills_the_terminal_to_the_exact_cell_at_every_width_from_0_to_140`, `each_form_cuts_no_part_at_any_width`, `each_form_drops_the_parts_in_the_order_of_adr_0119`, `a_form_with_a_line_needs_more_cells_than_the_form_none_for_the_same_parts`, `a_row_with_a_line_holds_one_dash_or_more_between_the_last_part_and_the_time_now`, `a_row_with_a_line_and_no_part_is_a_run_of_dashes_then_the_time_now`, `a_row_with_a_line_and_no_room_for_a_part_holds_the_dashes_and_the_time_now`, `a_decorated_time_now_that_does_not_fit_gives_the_plain_time_now`, `a_width_that_the_plain_time_now_does_not_fill_gives_an_empty_row`, `an_empty_part_leaves_no_line_character_behind`, `the_form_vertical_holds_a_line_between_the_parts_and_before_the_time_now`, `the_cells_of_the_line_take_the_border_style_the_title_takes_the_title_style_and_the_rest_takes_none`, `the_spaces_of_the_form_space_and_the_texts_of_a_table_take_the_border_style`, `a_title_of_two_cell_characters_keeps_each_form_at_the_exact_width`, `the_built_in_dashboard_draws_the_title_bar_in_the_form_corners`, `the_title_padding_corners_draw_a_line_through_the_title_bar_and_the_field_none_takes_it_away` |
| Related | [ADR 0112](0112-the-title-of-a-panel-can-have-padding-on-each-side.md), [ADR 0116](0116-a-panel-title-can-stand-between-square-corners-and-the-built-in-dashboard-uses-round-corners.md), [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md), [ADR 0122](0122-the-title-bar-shows-the-load-average-and-the-usage-of-the-program-for-a-dashboard-that-reads-this-machine.md) |

## Context

The user wrote these words: `can we have a line (like the panel border) go
through the title bar to help demarcate each part`. The user then saw five
forms of such a line, and answered `I want all options available, defaulting to
title_padding, with a "none" option`.

ADR 0119 and ADR 0122 gave the title bar up to six parts at the left and the
time now at the right end. Two spaces alone stood between the parts, so the
parts did not look separate. A panel title stands between corners of the border
under ADR 0112 and ADR 0116. The bar had no such form.

## Decision

The dashboard file gets the field `title_bar_line` at the top level, beside
`title_padding`. The field takes one of seven values:

| value | the row |
|---|---|
| `"none"` | `thunderbox  now-2m to now          14:03:22 UTC` |
| `"space"` | `─ thunderbox ─ now-2m to now ────── 14:03:22 UTC ─` |
| `"corners"` | `─╮thunderbox╭─╮now-2m to now╭──────╮14:03:22 UTC╭─` |
| `"square"` | `─┐thunderbox┌─┐now-2m to now┌──────┐14:03:22 UTC┌─` |
| `"tees"` | `─┤thunderbox├─┤now-2m to now├──────┤14:03:22 UTC├─` |
| `"vertical"` | `thunderbox │ now-2m to now          │ 14:03:22 UTC` |
| `{ left = "┤ ", right = " ├" }` | `─┤ thunderbox ├─┤ now-2m to now ├───┤ 14:03:22 UTC ├─` |

A dashboard that states no `title_bar_line` takes the form of its
`title_padding`. The value `none` gives `none`, `space` gives `space`,
`corners` gives `corners`, and `square` gives `square`. A table gives the same
two texts. A dashboard that states neither field keeps the row of ADR 0119.

`thunderbox-core` holds the type `TitleBarLine`, with the variants `None`,
`Space`, `Corners`, `Square`, `Tees`, `Vertical`, and `Text { left, right }`.
`Dashboard::title_bar_line` holds an `Option` of it, and
`Dashboard::title_bar_line_in_effect` returns the stated value or the value from
`title_padding`. `TitleBarLine` and `TitlePadding` share one reader, one writer,
one list of names, and one check of the two texts. `Dashboard::validate` returns
an error that names the field `title_bar_line`.

Call the text before a part `L`, and call the text after it `R`. The form
selects them:

- `space` makes each of them one space.
- `corners` makes them `╮` and `╭`.
- `square` makes them `┐` and `┌`.
- `tees` makes them `┤` and `├`.
- A table makes them its two stated texts.

A row of one of these forms follows these rules:

1. The row starts with one `─`.
2. Each part at the left stands as `L part R`, and one `─` stands between two
   parts.
3. A run of `─` fills the room between the last part at the left and the time
   now. The run holds one `─` or more.
4. The time now stands as `L time R`, and one `─` ends the row.
5. A row that holds no part at the left is a run of `─`, then `L time R`, then
   one `─`.
6. The row is exactly as wide as the terminal, in cells.

The form `vertical` follows these rules:

1. A space, `│`, and a space stand between two parts at the left.
2. Spaces fill the room, and one space or more stands after the last part.
3. `│` and one space stand before the time now, and the time now ends the row.
4. A row that holds no part at the left holds the time now at its right end and
   no line.

Every form keeps these rules:

1. The parts leave in the order of ADR 0119 and ADR 0122. The function tries
   the same list of choices, and it measures each choice in the form in effect.
2. The time now can fail to fit in the form in effect. If it fits alone with no
   line, the row holds the time now alone at its right end. If it does not fit
   so, the row is empty.
3. An empty part takes no room and no line character.
4. Each character of the line takes the style of a panel border. The title keeps
   the style of a panel title. Each other part keeps no style.
5. The form `none` draws exactly the row of ADR 0119, cell for cell and style
   for style.

`title_bar` takes the form as an argument, and it draws nothing. It returns a
`TitleBar` that holds the text and the kind of each run of characters: the
title, the line, or plain text. `TitleBar::line` gives each kind its style.

The built-in dashboard states no `title_bar_line`, so its bar takes the form
`corners` from its `title_padding`. `default.toml` holds a comment that says so.

## Consequences

A row with a line needs more cells than a row with none. Take a row of n parts
at the left and the time now. The forms `corners`, `square`, `tees`, and `space`
take one cell on each side of a part. Each of them needs n + 4 more cells than
the form `none`. The form `vertical` needs n more cells. A row of three parts
needs 63 cells for `corners` and 56 cells for `none`. A row of six parts needs
10 more cells. A table with longer side texts needs more cells again. A part
therefore leaves the row at a larger width, in the same order.

The built-in dashboard now draws the form `corners`. A dashboard that states
neither field does not change. A person who wants a plain bar above panels with
padded titles states `title_bar_line = "none"`.

A later change to the parts of the bar must keep the form `none` equal to the row
of ADR 0119. The change can alter the order or a text. The test
`the_form_none_gives_the_title_bar_of_adr_0119_at_every_width_from_0_to_140`
holds a copy of the old function. It compares every width from 0 to 140.

## Measurements

The command `nix develop -c cargo test --no-fail-fast` ran with each rule taken
out of the code in turn. Each run named the tests that failed. After each run,
the project put the rule back into the code.

| the rule that the run took out | the tests that failed |
|---|---|
| rule 1, the row starts with one `─` | 8 tests, among them `each_form_draws_the_exact_row_at_116_cells` |
| rule 2, `R` stands after each part | 7 tests, among them `each_form_draws_the_exact_row_at_116_cells` |
| rule 2, one `─` stands between two parts | 6 tests, among them `each_form_draws_the_exact_row_at_60_cells` |
| rule 3, the run holds one `─` or more | `a_row_with_a_line_holds_one_dash_or_more_between_the_last_part_and_the_time_now` and 2 more |
| rule 4, one `─` ends the row | 8 tests, among them `the_title_padding_corners_draw_a_line_through_the_title_bar_and_the_field_none_takes_it_away` |
| rule 5, the row with no part starts the run | `a_decorated_time_now_that_does_not_fit_gives_the_plain_time_now` |
| rule 6, the row is as wide as the terminal in cells | `each_form_fills_the_terminal_to_the_exact_cell_at_every_width_from_0_to_140` and 1 more |
| vertical rule 1 | `each_form_draws_the_exact_row_at_116_cells` and 2 more |
| vertical rule 2 | `a_form_with_a_line_needs_more_cells_than_the_form_none_for_the_same_parts` |
| vertical rule 3 | 4 tests, among them `the_form_vertical_holds_a_line_between_the_parts_and_before_the_time_now` |
| vertical rule 4 | `the_form_vertical_holds_a_line_between_the_parts_and_before_the_time_now` |
| every form, rule 1, the order of the parts | 10 tests, among them `each_form_drops_the_parts_in_the_order_of_adr_0119` |
| every form, rule 2, the plain time now | `a_decorated_time_now_that_does_not_fit_gives_the_plain_time_now` and 2 more |
| every form, rule 3, an empty part | 5 tests, among them `an_empty_part_leaves_no_line_character_behind` |
| every form, rule 4, the styles | 2 to 5 tests for each of the three styles |
| every form, rule 5, the form `none` | 15 tests, among them `the_form_none_gives_the_title_bar_of_adr_0119_at_every_width_from_0_to_140` |
| the program passes the form to the row | `the_title_padding_corners_draw_a_line_through_the_title_bar_and_the_field_none_takes_it_away` |
| the default takes the form of `title_padding` | 3 tests, among them `the_built_in_dashboard_draws_the_title_bar_in_the_form_corners` |
| a stated value wins over `title_padding` | `a_stated_title_bar_line_wins_over_the_title_padding` and 1 more |
| `validate` checks the two texts | `title_bar_line_returns_an_error_for_a_table_with_a_bad_text_and_names_the_field` |

One run failed no test. The run removed the attribute `skip_serializing_if`
of the field `title_bar_line`. The TOML writer leaves out a field that holds
`None` with or without that attribute, so no test can fail. The attribute
follows the field `refresh`, and it states the intent.

One test passed when it should have failed. It checks the error for a table with
a wrong key. A run changed the name of the field in the reader, and the test
passed. The error text quotes the line of the file, and that line holds the
name. The test now compares the whole sentence.

The picture `docs/media/demo.gif` holds 197,845 bytes, and the picture
`docs/media/title_padding.gif` holds 17,562 bytes. The limit is 200,000 bytes.
The recorder wrote a `demo.gif` of 203,094 bytes, 201,178 bytes, and 200,335
bytes in earlier runs, so the size varies by about 5,000 bytes.

## Designs that the project rejected

- **The bar always follows `title_padding`, with no field.** A person cannot keep
  a plain bar above panels with padded titles.
- **A field of true and false.** The field cannot select a form, and the user
  asked for all the forms.
- **A second row that holds a line under the bar.** The row takes one row from
  every panel, and the renderer then drops a panel sooner on a short terminal.
