# ADR 0138: The dashboard file can state the marker of a chart

| field | value |
|---|---|
| Status | Accepted. [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `marker`. [ADR 0210](0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md) replaces the rule for the marker of a stacked chart. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `Marker` in `crates/thunderbox-core/src/marker.rs`, `Dashboard::marker`, `Dashboard::marker_in_effect`, `Panel::marker`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`, `MarkerDraw` in `crates/thunderbox-widgets/src/marker.rs`, `DashboardRuntime::new`, `DashboardRuntime::set_marker`, `DashboardRuntime::marker_of`, `limits_for`, and `plot_dots_of` in `crates/thunderbox-dashboard/src/runtime.rs`, `DashboardView::time_series` in `crates/thunderbox-dashboard/src/view.rs`, `view_of` in `crates/thunderbox/src/main.rs`, `crates/thunderbox-dashboard/examples/full_embed.rs` |
| Tests | `the_top_level_reads_each_text_of_marker_and_writes_it_back`, `a_time_series_panel_reads_each_text_of_marker_and_writes_it_back`, `a_dashboard_that_states_no_marker_writes_no_field`, `marker_in_effect_returns_the_marker_of_the_top_level_or_braille`, `the_reader_rejects_a_text_of_marker_that_is_not_one_of_the_six`, `validate_returns_an_error_for_marker_on_a_panel_that_is_not_a_time_series`, `from_str_reads_the_text_half_block_of_the_file`, the tests of `crates/thunderbox-dashboard/tests/marker.rs`, `a_panel_that_states_a_line_marker_changes_no_column_but_the_edges`, `the_first_wake_of_a_program_that_starts_with_the_marker_of_the_file_starts_no_set_of_queries`, `the_view_starts_with_the_marker_that_the_top_level_of_the_file_states`, `the_key_m_goes_on_from_the_marker_that_the_file_states` |
| Related | [ADR 0009](0009-the-data-source-reduces-the-points.md), [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0032](0032-each-rule-of-the-path-of-an-area-holds-a-test.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0123](0123-a-chart-can-draw-its-line-with-box-drawing-characters.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md) |

## Context

Only the key `m` selected the marker of a chart before this record. A marker is
the set of characters that a chart draws its points with. A dashboard
therefore could not start with a line marker, and a person had to press the key
on each start. ADR 0123 states that the dashboard file holds no field for a
marker.

The owner of the project answered on 2026-12-03 with the words "Both levels".
A field at the top level of the file sets the marker of every chart when the
program starts. The same field on a time series panel wins for that panel. The
key `m` still changes the charts that state no marker of their own.

These facts held before this record:

- `DashboardView` held one marker for the whole dashboard, and the key `m`
  changed it.
- `DashboardRuntime` held one marker for the whole dashboard. The runtime
  reads it to count the points that a panel asks for. It also counts the
  columns of dots of the plot of a chart with a round step (ADR 0113). The
  program passed the marker of the view to the runtime on each wake.
- The stat panel and the grid panel draw small charts with the marker of the
  view. A small chart draws a line marker as the marker `Block` (ADR 0123).
- The type `Marker` lived in `thunderbox-widgets`. `thunderbox-core` holds the
  dashboard file, and it does not depend on that crate.

## Decision

The project adds the field `marker` to the top level of the dashboard file and
to a time series panel. The decision holds these rules.

### The field

1. The texts are `braille`, `octant`, `half block`, `block`, `line`, and
   `heavy line`. The text is exact. An unknown text returns an error that lists
   the six texts. The reader of TOML makes that error, from the names of the
   variants of the enum.
2. `Dashboard::validate` returns an error when a panel that is not a time
   series panel states `marker`. The error has the form of the error of the
   field `step`: `panel "NAME" states the field marker. Only a panel of the kind
   timeseries reads that field`.

### The marker of the dashboard and the marker of a panel

3. When the program starts, the marker of the dashboard is the marker that the
   top level states, else braille. `Dashboard::marker_in_effect` returns it.
   `DashboardRuntime::new` starts with it. The program passes it to
   `DashboardView::with_marker`.
4. A panel that states `marker` always draws with that marker. The key `m` does
   not change it, and the marker of the dashboard does not change it.
5. The key `m` changes the marker of the dashboard to the next marker of the
   order, as before. Each chart that states no marker of its own follows the
   marker of the dashboard. So do the small charts of the stat panel and of the
   grid panel. Those two kinds of panel cannot state a marker.

### The runtime

6. The runtime counts the columns of dots of each panel with the marker that the
   panel draws with. That marker is the marker of the panel, else the marker of
   the dashboard. `DashboardRuntime::marker_of` holds this rule. The point limit
   of a panel, and the count of the columns of dots of a plot with a round step,
   both read it. The renderer reads the same rule in `DashboardView`, so the
   renderer and the runtime agree about the marker of each panel.
7. `DashboardRuntime::set_marker` keeps its work. It changes the marker of the
   dashboard, and it starts a set of queries when the marker differs. The
   set can ask for the same points as before, when each panel states its own
   marker. It then returns the same answers. The project accepts that cost, and
   it adds no comparison of the point limits.

### Screens that do not change

8. A dashboard that states no `marker` draws exactly the screens of before, and
   it asks each data source for exactly the same points. The tests of before
   hold this rule, and no test of before changed.

## Consequences

**Changes of the public API.** Every crate holds the version 0.0.0, so the
project took these changes:

| change | who it reaches |
|---|---|
| `Marker` lives in `thunderbox_core`. `thunderbox_widgets::Marker` and `thunderbox_dashboard::widgets::Marker` name the same type. | No caller changes. A program that names `thunderbox_core::Marker` gets the same type. |
| `Marker` gains the traits `Serialize` and `Deserialize`. | A program that reads a dashboard gets the field. |
| `impl From<Marker> for ratatui_core::symbols::Marker` is gone. | A program that converted a `Marker` into a marker of ratatui must write the match itself. The rule of the project is a function of the module `crates/thunderbox-widgets/src/marker.rs`, and that function is private to the crate. Rust forbids that impl in the crate of the widgets, because the trait and both types belong to other crates. |
| `Marker::for_small_chart` was a method that only the widgets crate could call. It is now a method of a private trait of that crate. | No caller outside the crate. |
| `Dashboard` and `Panel` gain the public field `marker`. | A struct literal without `..` no longer compiles. No code of this repository builds either type that way. |
| `Dashboard::marker_in_effect` is new. | A program that embeds the dashboard calls it for the first marker of its view. |
| `DashboardRuntime::new` starts with the marker of the dashboard, and not with braille. | A program that never calls `set_marker` gets the counts of the file. |
| The doctest of `Marker::next` moved from `thunderbox-widgets` to `thunderbox-core`. | The count of the doctests holds at 54: `thunderbox-core` 29 and `thunderbox-widgets` 22. |

**The view and the runtime must start with the same marker.** `DashboardView::new`
still starts with braille, because the view holds no dashboard. A program that
embeds thunderbox calls `DashboardView::with_marker` with
`Dashboard::marker_in_effect`, as `view_of` of the program and the example
`full_embed.rs` do. A program that forgets the call draws the charts that state
no marker with braille. The runtime follows the view on the first wake, because
the program passes the marker of the view to `set_marker` on each wake. The
screen is then correct as the program draws it, and only the file loses its
effect.

**The first wake of a program that states a marker costs no extra set of
queries.** The view and the runtime both start with the marker of the file, so
`set_marker` finds an equal marker on the first wake. The test
`the_first_wake_of_a_program_that_starts_with_the_marker_of_the_file_starts_no_set_of_queries`
holds this rule.

**The key `m` on a dashboard that states a marker.** The key goes on from the
marker of the file to the next marker of the order. A file with `marker = "line"`
goes to `heavy line`, then to braille.

**A chart with a stated marker and the key `m`.** The key changes the other
charts and the small charts, and it changes no chart that states a marker. The
key also starts a set of queries when no panel changes its point limit. Rule 7
states that cost.

**The text of the error of `FromStr`.** `Marker::from_str` still reads the names
that it read before. It also reads `half block`, so the text of the file and
the text of `from_str` agree. Its error message did not change.

**The full screen.** ADR 0139 changes the area of a panel. The runtime counts
the columns of dots of the panel of the full screen with the marker of that
panel. A test holds this way: `the_full_screen_asks_with_the_marker_of_the_panel_that_fills_the_area`.

**Pictures.** A dashboard that states no marker draws the screens of today, so
no picture of `docs/media` changes. The scene `line_markers` selects its markers
with the key `m`, and it stays as it is. No scene states the new field.

## Measurements

**The path from the area to the data source holds the rule.** The test
`a_panel_with_a_marker_of_one_column_of_dots_asks_for_half_the_points_of_its_neighbour`
drives the runtime from `set_panel_area` to the request that a data source
receives. The dashboard of that test holds a braille panel and a panel with the
marker `block`. Each panel holds 50 cells. The data source received 100 points
for the first panel and 50 for the second. ADR 0032 asks for a test of that
whole path.

**Each rule held a test.** The writer took each rule out of the code in turn,
and ran `cargo test --no-fail-fast`:

| the rule that was taken out | the tests that failed |
|---|---|
| `validate` accepts `marker` on a panel of another kind | `validate_returns_an_error_for_marker_on_a_panel_that_is_not_a_time_series` |
| `marker_in_effect` returns braille always | `marker_in_effect_returns_the_marker_of_the_top_level_or_braille`, and 5 more tests of the dashboard crate and of the program |
| `limits_for` reads the marker of the dashboard for each panel | 5 of the tests of `tests/marker.rs` |
| `plot_dots_of` reads the marker of the dashboard | `a_round_step_counts_the_columns_of_dots_with_the_marker_of_the_panel` |
| the view draws each chart with the marker of the dashboard | `a_panel_that_states_a_marker_draws_it_whatever_the_view_holds`, `a_panel_that_states_a_line_marker_changes_no_column_but_the_edges` |
| `DashboardRuntime::new` starts with braille | `the_marker_of_the_top_level_is_the_marker_of_each_panel_that_states_none`, `the_first_wake_of_a_program_that_starts_with_the_marker_of_the_file_starts_no_set_of_queries` |
| `set_marker` starts a set of queries for an equal marker | `the_first_wake_of_a_program_that_starts_with_the_marker_of_the_file_starts_no_set_of_queries`, and the tests of the program and of the dashboard crate that count frames and sets of queries |
| `view_of` of the program starts with braille | `the_view_starts_with_the_marker_that_the_top_level_of_the_file_states`, `the_key_m_goes_on_from_the_marker_that_the_file_states` |
| the text `half block` becomes `halfblock` | 4 tests of the module `tests` of `dashboard.rs` |

## Designs that the project rejected

**The top level alone.** One field at the top level sets the marker of every
chart. Fault: one dashboard can want a line chart beside a filled chart, and a
single field cannot state that. The owner of the project asked for both levels.

**The key `m` changes every chart, also a chart that states a marker.** A
marker of a panel would then be a start value only. Fault: the file would not
hold for a panel that needs its marker. A line chart that a person put beside a
filled chart would turn into a filled chart on the first key press.

**A second type for the file.** The dashboard file could hold its own enum, and
the program could convert it into the `Marker` of the widgets. Fault: the two
enums would hold the same six names, and a change to one of them would not
reach the other. The project keeps one type, in `thunderbox-core`.

**A dependency of `thunderbox-core` on `thunderbox-widgets`.** The type could
stay where it was. Fault: `thunderbox-core` holds the types that every other
crate uses, and `thunderbox-widgets` depends on it. The reverse dependency
would be a cycle.
