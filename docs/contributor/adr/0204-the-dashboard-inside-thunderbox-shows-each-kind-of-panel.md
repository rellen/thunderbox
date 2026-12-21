# ADR 0204: The dashboard inside thunderbox shows each kind of panel

| field | value |
|---|---|
| Status | Accepted. [ADR 0206](0206-the-scene-built-in-records-the-dashboard-inside-thunderbox-on-a-terminal-of-116-columns.md) replaces the rule for the width of the scene `built_in`. |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18: "The thunderbox tour shows only 6 panel types. Add a table panel and a strip panel, so that it shows every type." |
| Code | `crates/thunderbox/src/thunderbox.toml`, `THUNDERBOX_ABOUT` in `crates/thunderbox/src/lib.rs`, the scene `built_in` of `scripts/record-demo.py` |
| Tests | `docs/contributor/mutants/0204-each-kind-of-panel.toml`, `the_dashboard_inside_thunderbox_shows_each_kind_of_panel`, `the_list_of_the_kinds_of_panel_holds_each_kind_at_its_place`, `the_dashboard_inside_thunderbox_reads_test_data_alone`, and the self test of `scripts/record-demo.py` |
| Related | [ADR 0203](0203-the-program-floc-shows-this-machine-and-thunderbox-with-no-file-shows-test-data.md), [ADR 0050](0050-a-row-panel-holds-panels-by-their-place.md), [ADR 0051](0051-a-row-panel-takes-one-line.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md) |

## Context

[ADR 0203](0203-the-program-floc-shows-this-machine-and-thunderbox-with-no-file-shows-test-data.md)
gave the program `thunderbox` a dashboard of its own for a person who names no
file. That dashboard held seven panels of six types: two time series panels, a
stat panel, a gauge, a bar gauge, a top panel, and a grid panel. It held no
table panel, no strip panel, and no row panel. The enum `PanelKind` of
`crates/thunderbox-core/src/dashboard.rs` holds nine kinds.

The owner of the project asked for a table panel and a strip panel, so that
the dashboard shows every type. The request left one question open: does a row
panel also belong in the dashboard?

The scene `built_in` of `scripts/record-demo.py` records the dashboard on a
terminal of 100 columns and 30 rows. The dashboard must also stay readable on
a terminal of 80 columns and 24 rows.

## Decision

**The dashboard holds a panel of each kind.** `thunderbox.toml` holds ten
panels of nine kinds over the data source `testdata` alone:

| band of the grid | panels, from the left |
|---|---|
| rows 0 to 7 | a time series panel of `random_walk`, a time series panel of `sine` and `ramp`, and a strip panel of two charts |
| rows 8 to 12 | a stat panel, a gauge, a bar gauge, and a table panel |
| row 13 | a row panel |
| rows 14 to 21 | a top panel, and a grid panel |

- The strip panel holds the chart `cpu`, which stacks `cpu.user` and
  `cpu.system`, and the chart `heat` of `temperature.cores`.
- The table panel reads the query `sine` of a new data source `two`, which
  gives two series. The panel then holds three columns: the time, `S0`, and
  `S1`.
- The bar gauge names each series `S0` to `S3`, as the grid panel does. Its
  earlier names `series 0` to `series 3` do not fit a bar gauge of 7 columns
  of the grid on a terminal of 80 columns.

**The dashboard holds a row panel.** The row panel holds the top panel and the
grid panel. Its title is `row`, the kind alone, because a row panel holds no
target and therefore no query. The reasons:

1. The request of the owner is that the dashboard shows every type. The row
   panel is a kind of `PanelKind`, and a dashboard file can hold it.
2. A person cannot learn the key `Enter` of a row panel from a dashboard that
   holds none. The hint `enter fold` of the status row appears only on a
   dashboard that holds a row panel.
3. The test of the kinds then holds no exception. Each kind must be in the
   dashboard, and a new kind needs a panel.

**A test asks for each kind.** The unit tests of `crates/thunderbox/src/lib.rs`
hold the list `KINDS` and the function `place_of_kind`. The function holds a
`match` that names each kind and holds no arm `_`. A new kind of `PanelKind`
therefore stops the build of the tests until a person gives it a place. The
test `the_dashboard_inside_thunderbox_shows_each_kind_of_panel` then fails
until the dashboard holds a panel of the new kind. The test
`the_dashboard_inside_thunderbox_reads_test_data_alone` of ADR 0203 stays.

**The help text.** `THUNDERBOX_ABOUT` states that the dashboard inside the
program shows each type of panel. The help text keeps its count of lines.

**The scene.** The scene `built_in` selects each panel with the key `Tab`.
It presses `Enter` on the row panel, which hides the top panel and the grid
panel, and it presses `Enter` again, which shows them.

## Consequences

ADR 0203 holds, except for one rule: the dashboard inside thunderbox holds
seven panels of six types. This record replaces that rule. Each other rule of
ADR 0203 holds.

**The hints of the status row.** The status row adds `enter fold` after the
list of the keys while the dashboard holds a row panel. The list and that hint
take 91 columns. On the terminal of 100 columns of the scene `built_in`, two
hints therefore no longer fit:

- `z full screen` needs 106 columns beside `enter fold`;
- `,.i sort` needs 101 columns beside `enter fold`.

The rules of `with_row_key`, `with_sort_key`, and `with_full_screen_key` in
`crates/thunderbox/src/lib.rs` decide this, and this record changes none of
them. The help text holds the complete sentence of each key. A terminal of 106
columns or more shows `z full screen`. A terminal of 116 columns or more shows
all three hints while a person selects a table panel or a top panel.
[ADR 0206](0206-the-scene-built-in-records-the-dashboard-inside-thunderbox-on-a-terminal-of-116-columns.md) later made the scene `built_in` 116 columns wide, so that its
picture shows each hint.

**The space of each panel.** The grid holds 22 rows, and the row panel takes
one line of the terminal. The two time series panels are 8 columns of the grid
wide in place of 12. On 80 columns, the bar gauge shows two of its four bars
and writes `2 series do not fit.`, as it did before this change. The top panel
cuts the names of the processes on 80 columns, as it did before this change.

**The pictures.** The scene `built_in` and the scene `help` change.

A later change keeps these rules:

- `thunderbox.toml` holds a panel of each kind of `PanelKind`.
- `thunderbox.toml` declares no data source of the kind `sysinfo`.
- A new kind of panel takes a place in `place_of_kind` and a panel in
  `thunderbox.toml`.

## Measurements

Each measurement ran the program with a draft of the dashboard file, the option
`--no-store`, and the function `record` of `scripts/record-demo.py`. `agg`
then wrote each picture.

- The first draft gave the table panel the data source `four`, with four
  series. The panel was 8 columns of the grid wide, 33 cells on 100 columns.
  The panel cut the time column to `10:42.`, and it cut the last column. On 80
  columns the time column read `10:4.`.
- The second draft gave the table panel the data source `two`. The time column
  read `10:48:28` on both terminals, and each column of values was whole.
- The status row on 100 columns read `q/esc quit  tab next panel  m marker
  r refresh  arrows move  -+ width  0 range  enter fold`, with no hint
  `z full screen`.
- On 80 columns and 24 rows, each panel drew its title, and the renderer
  dropped no panel. The strip panel drew both charts with their headers.

## Designs that the project rejected

- **A dashboard with no row panel.** The `match` of the test would then need
  an arm that leaves `Row` out, and the dashboard would not show every type.
  The status row would keep `z full screen` and `,.i sort` on 100 columns. The
  project took the row panel, for the three reasons of the section Decision.
- **The table panel over the data source `four`.** The section Measurements
  states the cut columns.
- **A wider scene.** A scene of 116 columns would show each hint. The request
  asked for a dashboard that stays readable at the size of the scene, so the
  scene keeps 100 columns and 30 rows. A later request of the owner of the
  project asked for this design, and [ADR 0206](0206-the-scene-built-in-records-the-dashboard-inside-thunderbox-on-a-terminal-of-116-columns.md) records it.
