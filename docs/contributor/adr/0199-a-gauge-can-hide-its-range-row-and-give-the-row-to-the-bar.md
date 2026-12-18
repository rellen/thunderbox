# ADR 0199: A gauge can hide its range row and give the row to the bar

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18. |
| Code | `Panel::range_row`, `Panel::draws_range_row`, and the check of the field in `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`, and the arm `PanelKind::Gauge` of `DashboardView::render_panel` in `crates/thunderbox-dashboard/src/view.rs`. The widget method `GaugePanel::show_range` in `crates/thunderbox-widgets/src/gauge.rs` does not change. |
| Tests | The tests of `crates/thunderbox-core/src/range_row_tests.rs` and of `crates/thunderbox-dashboard/tests/range_row.rs`. `docs/contributor/mutants/0199-the-range-row-of-a-gauge.toml` takes each rule out of the code, and the section Measurements gives the result. |
| Related | [ADR 0115](0115-a-bar-gauge-can-draw-thin-bars-in-the-middle-of-its-row.md), [ADR 0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) |

## Context

A panel of the kind `gauge` draws one meter for each series. Below the bar, a
meter holds a range row. That row writes the smallest value of the range at
the left, and the largest value at the right.

The widget `GaugePanel` holds a switch for that row, which is the method
`GaugePanel::show_range`. Before this record, no field of a dashboard file
reached the switch. The arm `PanelKind::Gauge` of `DashboardView::render_panel`
called `options`, `focused`, and `render`, and nothing else. A gauge of a
dashboard therefore always gave one row to the range. A gauge with 2 rows
inside its border gave half of its height to that row.

The full screen draws a panel through the same arm, so it had the same fault.

The bar gauge panel, the stat panel, and the grid panel draw no range row. A
search for `show_range` and `range row` in `bargauge.rs`, `stat.rs`, and
`grid.rs` of `crates/thunderbox-widgets/src` finds nothing.

## Decision

1. A panel can state the field `range_row`, with the value `true` or `false`.
   The value `false` hides the range row of each meter of the gauge. The bar
   then takes the row that the range row held. The value `true`, and a panel
   that states no field, draw the range row as before.
2. Only a panel of the kind `gauge` reads the field. `Dashboard::validate`
   returns an error for the field on each other kind, for both values. The
   error names the panel and the field, in the form of the errors of the
   fields `bar` and `axis`:
   `panel "memory" states the field range_row. Only a panel of the kind gauge reads that field`.
3. `thunderbox-core` holds the field as `Option<bool>`, as the fields
   `collapsed` and `stack_series` do. `Panel::draws_range_row` returns `false`
   for `Some(false)` alone. `Dashboard::to_toml` writes the field only for a
   panel that states it.
4. The arm `PanelKind::Gauge` of `DashboardView::render_panel` gives the value
   of `Panel::draws_range_row` to `GaugePanel::show_range`. The full screen
   takes the same arm, so it follows the field too.
5. Each other rule of a meter holds. The name row follows its own rule: every
   meter shows its name when the panel draws two meters or more and the
   shortest meter holds 2 rows or more. A meter that becomes too short still
   drops its range row first.

## Consequences

- A gauge of 2 rows inside its border can draw a bar of 2 rows. A reader then
  cannot read the two ends of the range on the screen. The person who writes
  the dashboard file chooses that cost.
- The reader of a dashboard file lists one more name in the error for an
  unknown field of a panel.
- A later record can replace the field with a field of more values, for
  example a range inside the bar. The value `false` must then keep its effect,
  or the record must state the change.
- The built-in dashboard states no field, so its screen does not change. Each
  picture of a gauge of today stays correct.

## Measurements

The probe and the measurements ran on macOS arm64, with release 1.100.1,
inside `nix develop`, at commit `17a4a83`.

A probe drew a gauge of one series, with `unit = "percent"`, `min = 0.0`, and
`max = 100.0`, through `DashboardView::render`, in an area of 30 by 4 cells.
The bar took one row, and the range row took the other:

```text
╭mem─────────────────────────╮
│████████████42%░░░░░░░░░░░░░│
│0%                      100%│
╰────────────────────────────╯
```

The probe then drew the widget alone, with `show_range(false)`, in the same
area. The bar took both rows:

```text
╭mem─────────────────────────╮
│████████████░░░░░░░░░░░░░░░░│
│████████████42%░░░░░░░░░░░░░│
╰────────────────────────────╯
```

The tests of `crates/thunderbox-dashboard/tests/range_row.rs` failed before
the change. The reader returned the error ``unknown field `range_row` `` for
each of the 4 tests. The tests of `crates/thunderbox-core/src/range_row_tests.rs`
did not compile, because `Panel` held no field `range_row` and no method
`draws_range_row`.

`crates/thunderbox-dashboard/tests/allocations.rs` gave the same counts after
the change: 8,150 and 15,178 allocations for the frames of the scene `app`,
and 3,545 for the frame with a panel of each kind. The gauge of that frame
states no field, so the call of `GaugePanel::show_range` adds no allocation.

`python3 scripts/mutate.py docs/contributor/mutants/0199-the-range-row-of-a-gauge.toml --command 'cargo nextest run -p thunderbox-core -p thunderbox-dashboard'`
runs 6 mutants. The command runs the tests of two crates alone, because those
crates hold each test of the rules:

| mutant | rule | result | tests that failed |
|---|---|---|---|
| 1 | the view gives the field `range_row` to the gauge | caught | 3 tests of `range_row.rs` |
| 2 | `validate` rejects the field on a panel that is not a gauge | caught | `validate_returns_an_error_for_range_row_on_a_panel_that_is_not_a_gauge` |
| 3 | a gauge that states no field draws the range row | caught | `a_gauge_panel_that_states_no_range_row_draws_the_row_and_writes_no_field` and 3 tests of `range_row.rs` |
| 4 | the value `false` hides the range row | caught | `a_gauge_panel_reads_the_field_range_row_and_writes_it_back` and 3 tests of `range_row.rs` |
| 5 | `validate` accepts the field on a gauge | caught | 2 tests of `range_row_tests.rs` and 4 tests of `range_row.rs` |
| 6 | the writer leaves out a field that the panel does not state | missed, as expected | none |

Mutant 6 removes `skip_serializing_if` from the field. The writer of the crate
`toml` already leaves out a field of a struct whose value is `None`, so the
mutant changes no output. The file of mutants states that reason.

The scene `range_row` of `scripts/record-demo.py` wrote
`docs/media/range_row.gif`, which holds 9,263 bytes and 8 frames. The scenes
`title_padding`, `full_screen`, and `full_embed` draw a gauge that states no
field. The script recorded each of them again. Each new picture drew the same
screen as the picture in `docs/media`, with other values of the data, so each
old picture stays.

## Designs that the project rejected

- **A new value of the field `axis`.** The field `axis` sets the value axis of
  a chart, and its type `ChartAxis` holds `full`, `inside`, and
  `inside right`. A gauge that reads `axis` changes the error of the field on
  a gauge, and each reference row of `axis`. A new value such as `none` also
  reaches each chart, and it then needs an effect there or an error.
- **A field of the type `bool` with a positive name and `#[serde(default)]`.**
  Such a field takes `false` when a panel states nothing. A field that means
  "show the range" then hides the row of each gauge of today.
- **A field of the type `bool` with a negative name, such as `hide_range`.**
  The writer leaves out a value of `false`, so the reader cannot tell a panel
  that states `false` from a panel that states nothing. `Dashboard::validate`
  could then not reject `hide_range = false` on a chart.
- **An enum of places, in the form of `time_labels = "none"`.** A meter has no
  second place for the range today. Two values of one enum would be a
  boolean with longer names.
- **The field on the bar gauge, the stat panel, or the grid panel.** None of
  them draws a range row, so the field would change nothing there.
