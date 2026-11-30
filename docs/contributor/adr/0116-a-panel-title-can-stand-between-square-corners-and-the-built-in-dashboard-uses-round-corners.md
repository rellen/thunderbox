# ADR 0116: A panel title can stand between square corners, and the built-in dashboard uses round corners

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | [ADR 0112](0112-the-title-of-a-panel-can-have-padding-on-each-side.md) |
| Code | `TitlePadding::Square` and `TitlePadding::NAMES` in `crates/thunderbox-core/src/dashboard.rs`, `title_padding_texts` and `SQUARE` in `crates/thunderbox-widgets/src/panel.rs`, `crates/thunderbox/src/default.toml` |
| Tests | the tests of the form `square` in `crates/thunderbox-core/src/dashboard.rs`, in `crates/thunderbox-widgets/src/panel.rs`, and in `crates/thunderbox-widgets/tests/title_padding.rs`, `the_built_in_dashboard_states_the_form_corners` in `crates/thunderbox/tests/default_dashboard.rs`, `a_panel_of_the_built_in_dashboard_draws_a_round_corner_before_its_title_on_the_screen` in `crates/thunderbox/src/main.rs` |
| Related | [ADR 0110](0110-the-title-of-a-panel-and-the-header-of-a-table-are-bold.md) |

## Context

ADR 0112 gave a dashboard the field `title_padding`, with the forms `none`,
`space`, and `corners`, and a table with the keys `left` and `right`. The form
`corners` uses the corner characters of the border type of the panel. That type
is rounded, so the form draws `╭─╮cpu╭───╮`. ADR 0112 left the built-in
dashboard as it was.

The user answered the question about the built-in dashboard on 2026-12-01 with
these words: `we also need the hard version of corners as well, but lets use
the rounded corners of 2`. Option 2 of that question was `corners`.

## Decision

1. **A new name, `square`.** The value `title_padding = "square"` puts a square
   corner on each side of the title. The left character is `┐` (U+2510, the
   top-right corner of a plain border). The right character is `┌` (U+250C,
   the top-left corner). The top line is `╭─┐cpu┌───╮`. The form follows each
   rule of the form `corners`: the style of the border, one cell of the border
   line before the left character, the fit rule, an empty title, and a row
   panel.
2. **The form `corners` does not change.** It gives the corners of the border
   type of the panel, which are round today. The reference page states that
   `corners` gives round corners and `square` gives square corners.
3. **One list of the names.** `TitlePadding::NAMES` holds the four names. The
   text that describes the expected value and the text of the error for an
   unknown name both build their list from it. The reader of a name reads
   them through `TitlePadding::from_name`.
4. **The built-in dashboard uses `corners`.** `crates/thunderbox/src/default.toml`
   states `title_padding = "corners"`. `APP_DASHBOARD` of
   `scripts/record-demo.py` reads that file, so the scene `app` mirrors the
   change without an edit of the script. This point replaces point 8 of ADR
   0112.
5. No other dashboard file of the repository changes.

## Consequences

- Each title of the built-in dashboard gains two corners, so the picture
  `docs/media/demo.gif` of the scene `app` is no longer current. The
  next change records that scene one time, after the merge of
  the changes that also alter it.
- `TitlePadding` gains a variant. A program that matches on it with no wildcard
  must handle `Square`.
- The scene `title_padding` now states `title_padding = "square"`, so that the
  repository shows both forms: the scene `title_padding` shows square corners,
  and the scene `app` shows round corners.

## Designs that the project rejected

- **A field for the border type of a panel, so that `corners` gives square
  corners with a square border.** Nobody asked for a square border. The change
  would also alter the border of each panel.
- **The stated text `left = "┐"` and `right = "┌"` alone.** It works today, but
  the user asked for a name.
