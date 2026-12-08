# ADR 0165: A series can state shorter forms of its legend name

| field | value |
|---|---|
| Status | Accepted. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the width of a value in the choice of a form. |
| Recorded | 2026-12-08 |
| Source | The owner of the project saw the legend in the top border of the panels `user+system` and `network`, and wrote: "we can do abbreviations of the words (again this should be a generic feature) - system -> sys -> s, user -> usr -> u, in/rx -> 🔽 , out/tx -> 🔼 (don;t use emoji, use ansi triangles)". |
| Code | `Target::legend`, `read_legend_names`, `write_legend_names`, `check_legend_names`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`; `apply_names` in `crates/thunderbox-core/src/legend.rs`; `FieldConfig::short_names` in `crates/thunderbox-core/src/frame.rs`; `run_panel` in `crates/thunderbox-dashboard/src/query.rs`; `Form`, `forms`, `entry_spans`, and `border_legend` in `crates/thunderbox-widgets/src/legend.rs`; `LegendEntry::shorter`, `LegendEntry::name_at`, `Series::shorter`, `collect`, and `TimeSeriesPanel::legend_entries` in `crates/thunderbox-widgets/src/timeseries.rs`; `header` in `crates/thunderbox-widgets/src/strip.rs`; the panels `user+system` and `network` of `crates/thunderbox/src/default.toml` |
| Tests | The tests of `crates/thunderbox-core/src/legend_names_tests.rs`; the tests `apply_names_*` of `crates/thunderbox-core/src/legend.rs`; the tests of `crates/thunderbox-widgets/src/legend.rs`; `a_header_takes_the_shorter_names_before_it_drops_the_names` and `the_header_of_a_strip_chart_draws_the_shorter_names_of_its_series` in `crates/thunderbox-widgets/src/strip_tests.rs`; `the_top_border_of_user_and_system_takes_each_level_of_names_at_each_width`, `the_top_border_of_network_takes_the_triangles_after_the_names_in_and_out`, `the_entries_of_a_chart_carry_the_shorter_names_of_each_series`, and `the_box_of_ratatui_keeps_the_longest_name` in `crates/thunderbox-widgets/src/timeseries_legend_tests.rs`; `a_file_that_states_shorter_legend_names_draws_each_level_in_a_narrower_border` and `a_file_that_states_the_triangles_draws_them_after_the_names_in_and_out` in `crates/thunderbox-dashboard/tests/border_legend.rs`; `each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal`, `the_built_in_dashboard_states_shorter_legend_names_for_user_and_system_and_network`, and `the_panels_user_and_system_and_network_write_their_legend_in_the_top_border` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0017](0017-the-dashboard-applies-the-pattern-of-a-legend.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md), [ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md) |

## Context

[ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md)
puts the legend of a chart in the top border of its panel. The legend takes
the first of two forms that fits: each entry with its value, and then each
entry with no value. When neither form fits, the whole legend leaves.

The panel `user+system` of the built-in dashboard takes 8 of the 24 columns of
the grid. Its title part `─╮user+system╭` takes 14 cells. A terminal of 80
columns gives the panel 27 cells, and a terminal of 96 columns gives it 32
cells. The form `■system ■user` needs 33 cells with its padding and the two
corners. A terminal of fewer than 97 columns therefore showed the title of
that panel and no legend.

The owner of the project asked for shorter forms of the names, as a generic
feature: `system`, then `sys`, then `s`; `user`, then `usr`, then `u`; a
triangle for `in` and for `out`, with no emoji.

## Decision

### The field

The field `legend` of a target holds one text or a list of texts. A list
states the name of the series and its shorter forms, from the longest to the
shortest:

```toml
legend = ["system", "sys", "s"]
```

- One text is a list of one name. `Dashboard::to_toml` writes a list of one
  name as one text.
- Each name of the list can be a pattern, as one text can be.
- No name is built into the program. The program holds no dictionary of
  words, and each short form comes from the file.

`Dashboard::validate` returns an error for each of these faults, in the form
of the other errors of a target:

| fault | text of the error |
|---|---|
| an empty list | `panel "NAME" states the field legend of a target as an empty list. The list needs one name or more` |
| an empty name, or a name of spaces alone | `panel "NAME" states an empty name in the field legend of a target` |
| a name that takes as many cells as the name before it, or more | `panel "NAME" states the legend names "LONGER" and "SHORTER" in this order. Each name of the list must take fewer cells than the name before it` |

The third check counts the cells of each text as the file writes it, with the
crate `unicode-width`. `Span::width` of `ratatui-core` calls the same crate, so
the check and the legend count with one rule. A pattern can build a name that
is not shorter than the name before it. The legend then never draws that
level, because the level before it fits wherever that level fits.

### From the target to the legend

1. `legend::apply_names` builds the display name from the first pattern, as
   `legend::apply` does. It builds one shorter name from each other pattern,
   and it writes the list into `FieldConfig::short_names`. A pattern that
   gives an empty text takes the name of the level before it. Each column of
   one target therefore holds the same count of names.
2. `run_panel` of the runtime calls `apply_names` for each target.
3. A time series panel copies the list into each `Series`, and then into each
   `LegendEntry`.

### The forms of a legend

The function `forms` of `legend.rs` holds the order of the forms. The legend
in the top border and the header row of a strip chart both call it:

1. each level of the names, from the longest to the shortest, with the values;
2. each level of the names in the same order, without the values;
3. no legend in the border. The header of a strip chart takes the forms of its
   total in their order of ADR 0154.

A level applies to each entry at once. Level 0 is the name of each series.
Level `k` is the `k`-th shorter name of each list, or the last name of a list
that is shorter. The count of levels is the length of the longest list. A
level that changes no name of the legend gives the form of the level before
it, so `forms` leaves it out. Example: the lists `["system", "sys", "s"]` and
`["in", "▼"]` in one legend give `system` and `in`, then `sys` and `▼`, then
`s` and `▼`.

The legend never draws a mark with no name, as ADR 0154 and ADR 0159 state.

**The values come before the long names.** The plot of the panel
`user+system` holds 5 rows, so one row stands for 20 percent. The value in the
legend is the one exact number of the panel. A short name beside its coloured
mark still names the series. The project therefore tries every level with the
values before it drops the values.

**One level for every entry.** The other design shortens one series at a time,
the longest name first. The next section states its fault.

### The places that read the list

- The legend in the top border of a time series panel.
- The header row of each chart of a strip panel.

The box of ratatui keeps the first name. ratatui decides whether the box
shows, and the program does not measure the box. Each other panel keeps the
first name too.

### The built-in dashboard

| panel | target | field `legend` |
|---|---|---|
| `user+system` | `cpu.user` | `["user", "usr", "u"]` |
| `user+system` | `cpu.system` | `["system", "sys", "s"]` |
| `network` | `network.rx` | `["in", "▼"]` |
| `network` | `network.tx` | `["out", "▲"]` |

The triangles are `▼` (U+25BC) and `▲` (U+25B2), and not emoji. Each takes one
cell by the rule of `unicode-width`, and Unifont holds both. The triangle names
the direction of the data, as the owner chose: the download comes in, so `▼`
points down, and the upload goes out, so `▲` points up. The chart draws `in`
above its zero line and `out` below it, so each triangle points away from the
side of its series. The comment of `default.toml` states this rule.

The panel `memory` states no shorter name. Two reasons decide it:

- The names `compressed` and `cache` start with the same letter. A form of one
  letter for each band gives a reader two bands of the name `c`.
- The header takes each shorter name before the total. A short form would
  push out `ram 11Gi of 16Gi`, which the owner chose in
  [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md).

This record replaces the rule of ADR 0159 for the forms of the legend, and its
fact of a terminal of 97 columns. Each other rule of ADR 0159 holds. This
record also replaces the rule of ADR 0154 for the forms with the names of the
series. Each other rule of ADR 0154 holds, and the forms of the total keep
their order.

## Consequences

- A terminal of 80 columns shows `■s ■u` in the border of the panel
  `user+system`, and `■in ■out` in the border of the panel `network`. A
  terminal of 66 columns gives the panel `network` 22 cells, and it shows
  `■▼ ■▲`. The test
  `each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal`
  holds these facts.
- A terminal of 110 columns gives the panel `user+system` 37 cells. Its legend
  holds 17 cells, and it shows `■sys 19% ■usr 28%` in place of `■system ■user`.
  The scene `app` therefore changes.
- The form `■system ■user` shows only when a value is wide. With the values
  `5%` and `12%`, the form `■s 5% ■u 12%` holds 12 cells and comes first.
- `thunderbox-core` takes the crate `unicode-width`. `docs/contributor/research.md`
  states the evidence.
- A program that builds a `Target` writes `legend: Some(vec!["user".into()])`.
  The type of the field changed from `Option<String>` to
  `Option<Vec<String>>`.
- `legend::apply` keeps its signature. A program that applies one pattern
  calls it as before.
- A change to `forms` changes the legend in the border and the header of a
  strip chart together.

**The limit of this record.** A value still takes the width of its text. The
value `5%` holds 2 cells, and the value `12%` holds 3 cells. A legend can
therefore change its form when a value changes its width, from one refresh to
the next. A later change, the planned widths of ADR 0161, fixes that. This
record does not.

## Measurements

**The red run.** The tests came first. A stub let them compile. The stub held
these parts:

- the type `Option<Vec<String>>` of `Target::legend`, a reader of a text or a
  list, and a writer that wrote each list as a list;
- no check of the list in `validate`;
- an `apply_names` that applied the first pattern alone;
- the fields `FieldConfig::short_names`, `Series::shorter`, and
  `LegendEntry::shorter`, which no code filled;
- a `forms` that returned the two forms of before, and a `name_at` that
  returned the first name.

On that stub, 27 of the 36 new tests and 1 changed test failed:

| target | new tests that failed |
|---|---|
| `thunderbox-core`, `legend_names_tests` | 7 of 11 |
| `thunderbox-core`, `legend::tests` | 5 of 7 |
| `thunderbox-widgets`, `legend::tests` | 6 of 8 |
| `thunderbox-widgets`, `strip::tests` | 2 of 2 |
| `thunderbox-widgets`, `timeseries::legend_tests` | 3 of 4 |
| `thunderbox-dashboard`, `tests/border_legend.rs` | 2 of 2 |
| `thunderbox`, `tests/default_dashboard.rs` | 2 of 2, and the changed test |

The changed test is
`the_panels_user_and_system_and_network_write_their_legend_in_the_top_border`.
It expected `system` and `user` on 110 columns, and the panel now shows `sys`
and `usr`. The test
`the_legend_of_the_panel_user_and_system_needs_a_terminal_of_97_columns` left,
because its fact is no longer true. The test
`each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal`
holds the new facts.

**The test check.** A reader took each rule out of the code in turn and ran
`cargo test --no-fail-fast` for the whole workspace. Each rule failed at least
one test:

| rule taken out | tests that failed |
|---|---|
| a single text reads as a list of one name | 85 |
| a list reads as a list of names | 64 |
| the writer writes a list of one name as one text | 2 |
| `validate` rejects an empty list | 1 |
| `validate` rejects an empty name | 1 |
| `validate` rejects a name of spaces alone | 1 |
| `validate` rejects a name that is not shorter | 2 |
| `validate` counts cells and not characters | 1 |
| `validate` rejects a name of the same width | 2 |
| `apply_names` writes the shorter names | 9 |
| a pattern that builds nothing takes the name of the level before it | 1 |
| a list of one pattern writes an empty list of shorter names | 1 |
| the runtime applies the whole list | 4 |
| a series takes the shorter names of its column | 8 |
| an entry takes the shorter names of its series | 8 |
| an entry whose list is shorter keeps its last name | 1 |
| every level with the values comes before the long names without the values | 14 |
| a level that changes no name gives no form | 1 |
| the count of levels is the length of the longest list | 3 |
| the legend in the border takes the shorter levels | 8 |
| the header takes the shorter levels | 2 |
| the header takes the shorter names before the total | 2 |
| the target `cpu.user` of the built-in dashboard states its list | 3 |
| the target `cpu.system` of the built-in dashboard states its list | 3 |
| the target `network.rx` of the built-in dashboard states its list | 2 |
| the target `network.tx` of the built-in dashboard states its list | 2 |

The counts hold the tests of each target that is not a doctest.

**The panels in their place.** The test
`each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal`
draws the built-in dashboard over the data source testdata, with the padding
`corners`. On 80 columns the top borders end with `╮■s ■u╭─╮` and
`╮■in ■out╭─╮`. On 66 columns the border of the panel `network` reads
`╭─╮network╭──╮■▼ ■▲╭─╮`.

**The pictures.** The scene `app` changes: the border of the panel
`user+system` reads `■sys 19% ■usr 28%` in one frame. The new
`docs/media/demo.gif` holds 222,120 bytes, and the old picture held 194,994
bytes. No other scene of before shows a shorter name, so the project added the
scene `short_names`. It draws five panels on 79 columns, and one frame shows
five forms: `■sys 15% ■usr 14%`, `■in 0/s ■out 50/s`, `■s ■u`, `■▼ ■▲`, and
`■▼ 0/s ■▲ 50/s`. Its picture `docs/media/short_names.gif` holds 19,581 bytes.
Both pictures are under the limit of 250,000 bytes of
[ADR 0130](0130-a-picture-stays-under-250-kilobytes.md), and Unifont draws
both triangles in them.

## Designs that the project rejected

- **A dictionary of abbreviations inside the program.** A table such as
  `system` to `sys` serves the built-in dashboard alone. The program cannot
  know the words of a user, or the words of another language.
- **An automatic cut of each name to its first letters.** `compressed` and
  `cache` both give `c`, and `core 1` and `core 10` give the same text. A cut
  can also leave a reader a fragment that is not a word. ADR 0159 rejected a
  legend that cuts a name for the same reason.
- **A mark with no name.** The owner rejected four coloured marks with no names
  in [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md).
  The shortest level of a list still holds a name.
- **A series that shortens on its own, the longest name first.** For `system`
  and `user`, that design gives 5 forms of the names: `system user`,
  `sys user`, `sys usr`, `s usr`, and `s u`. Three of them mix a word and an
  abbreviation in one legend. The level rule gives 3 forms, and each form
  holds one kind of name. The level rule can shorten a name that did not need
  it: `■sys ■usr` is one cell narrower than `■sys ■user`.
- **The long names without the values before the short names with the
  values.** That order drops the one exact number of the panel first. The
  plot of 5 rows cannot give that number.
- **A count of the characters in the check of the file.** It needs no
  library, but it rejects `["メモリ", "mem"]`: both names hold 3 characters,
  and the first name takes 6 cells.
