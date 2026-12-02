# ADR 0137: A dashboard can show its clock times in local time

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-widgets/src/clock.rs`, `crates/thunderbox-widgets/src/table.rs`, `crates/thunderbox-widgets/src/top.rs`, `crates/thunderbox-widgets/src/timeseries.rs`, `crates/thunderbox-widgets/src/value.rs`, `crates/thunderbox-dashboard/src/zone.rs`, `crates/thunderbox-dashboard/src/view.rs`, `crates/thunderbox/src/main.rs`, `Cargo.toml`, `CLAUDE.md` |
| Tests | `the_field_clock_takes_each_of_its_two_names_and_the_writer_keeps_the_local_clock`, `a_dashboard_that_states_no_clock_takes_utc_and_the_file_writes_no_clock`, `a_clock_that_is_not_in_the_list_returns_an_error_that_names_the_two_values`, `the_clock_of_utc_writes_each_text_as_the_functions_of_utc_do`, `a_local_clock_adds_the_offset_of_the_zone_to_the_time_of_day`, `a_local_clock_writes_the_local_date_for_a_span_of_one_day_or_more`, `a_local_clock_names_itself_by_its_offset_from_utc`, `an_offset_that_is_not_a_whole_number_of_minutes_writes_its_seconds`, `each_moment_takes_the_offset_of_its_own_date`, `the_ends_of_a_window_name_one_offset_one_time`, `the_ends_of_a_window_that_holds_a_change_of_the_offset_name_both_offsets`, `the_held_sentence_of_a_local_clock_names_the_offset`, `the_short_held_form_of_a_local_clock_names_the_offset`, `a_chart_on_a_local_clock_writes_each_label_in_local_time`, `one_chart_gives_each_label_the_offset_of_its_own_moment`, `a_table_on_a_local_clock_writes_each_time_in_local_time`, `a_table_gives_each_row_the_offset_of_its_own_moment`, `a_top_panel_writes_a_time_column_on_its_clock`, `a_text_with_two_offsets_gives_each_moment_the_offset_of_its_date`, `the_offset_changes_at_the_moment_that_the_rule_of_the_zone_states`, `the_variable_tz_wins_over_the_zone_file_of_the_machine`, `a_variable_tz_that_names_no_zone_takes_utc_and_not_the_zone_file`, `a_machine_with_no_variable_tz_takes_its_zone_file`, `a_dashboard_that_states_local_draws_each_time_of_day_in_the_zone_of_the_view`, `a_dashboard_with_no_clock_draws_utc_and_ignores_the_zone_of_the_view`, `one_local_dashboard_gives_each_moment_the_offset_of_its_own_date`, `the_view_gives_a_program_the_clock_that_it_gives_each_panel`, `the_time_now_of_a_local_clock_names_its_offset_from_utc`, `the_time_now_takes_a_new_offset_at_the_moment_of_the_change`, `a_held_range_of_a_local_clock_names_its_two_moments_and_the_offset`, `a_range_with_one_fixed_end_names_that_end_on_the_local_clock`, `the_title_bar_of_a_local_clock_keeps_each_width_rule_with_three_cells_less`, `the_status_row_takes_the_short_local_form_when_the_sentence_does_not_fit`, `the_status_row_keeps_the_short_local_form_beside_an_error_while_it_fits`, `a_local_dashboard_draws_each_time_of_day_in_the_zone_of_the_variable_tz`, `a_local_dashboard_gives_a_moment_of_another_season_its_own_offset`, `the_time_now_of_a_local_dashboard_names_the_offset_of_the_zone`, `a_dashboard_of_utc_draws_utc_in_every_zone`, `the_zone_of_the_machine_reads_its_rules_one_time_and_keeps_them`, `a_panel_that_holds_a_clock_stays_send_and_sync`, `the_view_and_the_zone_of_the_machine_stay_send_and_sync`, `a_chart_on_a_local_clock_writes_its_time_labels_in_the_line_in_local_time`, `a_local_dashboard_writes_the_time_labels_in_the_line_on_its_clock`, `the_full_screen_draws_its_panel_on_the_clock_of_the_dashboard`, `the_full_screen_of_a_local_dashboard_draws_each_time_of_day_in_the_zone_of_the_variable_tz`, `the_footprint_takes_the_room_that_the_local_sentence_of_a_held_window_leaves`, `the_status_row_of_a_local_held_window_keeps_its_text_beside_the_footprint_at_each_width`, `the_full_screen_row_names_the_local_held_window_before_the_key_esc`, `a_range_that_follows_the_clock_behind_names_the_same_ends_on_each_clock`, `the_key_f_takes_a_local_held_range_to_the_unit_of_its_width_and_back`, `a_dashboard_that_states_a_marker_and_a_local_clock_keeps_both_fields` |
| Related | [ADR 0004](0004-design-for-the-way-inside-another-program-first.md), [ADR 0036](0036-each-label-of-the-time-axis-states-its-distance-from-now.md), [ADR 0091](0091-a-held-window-labels-its-time-axis-with-clock-times.md), [ADR 0092](0092-the-status-row-names-a-held-window-by-its-clock-times.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md), [ADR 0095](0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md), [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md), [ADR 0124](0124-a-line-can-go-through-the-title-bar-and-it-follows-the-padding-of-the-titles.md), [ADR 0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md), [ADR 0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md), [ADR 0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md), [ADR 0147](0147-the-range-of-a-window-that-follows-the-clock-behind-reads-in-the-unit-of-its-width.md) |

## Context

The program writes a time of day in four places:

- the time now and the held range of the title bar (ADR 0119);
- the sentence of a held window in the status row (ADR 0092 and ADR 0093);
- the labels of a chart that shows a held range (ADR 0091);
- the time column of a table panel and of a top panel.

Each place wrote Coordinated Universal Time (UTC). ADR 0091 and ADR 0119 each
rejected the local time, because the project held no library for time zones. A
time zone is the set of rules that gives a place its local time.

A person who studies an event often knows its local time. The owner of the
project asked for the local time on 2026-12-03, with these words:

```
A field of the dashboard
```

Five forces act on the design:

- **The offset belongs to each moment.** The offset is the difference between a
  local time and UTC. Daylight saving time is a rule that moves the clock of a
  place forward for the summer. A place with that rule holds two offsets in one
  year. One number for the whole program writes a wrong time for a part of each
  year.
- **One screen holds one clock.** A title bar in local time above a table in
  UTC misleads a reader.
- **This project holds no `unsafe` code of its own, and the program starts no
  other program at each sample.** The owner stated both rules on 2026-12-03.
- **`thunderbox-widgets` reads no machine.** ADR 0004 keeps that crate free of
  every dependency that a panel does not need.
- **No test depends on the zone of the machine that runs it.** The workflow
  runs in UTC, and the machine of a contributor can hold another zone.

## Decision

The project gives the dashboard file a field `clock`. This record replaces one
rule of ADR 0091, of ADR 0093, and of ADR 0119: the rule that each time of day
is a time of UTC. That rule now holds for a dashboard that states no local
clock. Each other rule of those three records holds.

### Field

1. The top level of a dashboard file takes the field `clock`. The value
   `"utc"` is the default, and the value `"local"` selects the local time of
   the machine. `thunderbox_core::Clock` holds the two values.
2. Each other text returns the error of the TOML reader, which lists both
   values. The field `align` returns an error of the same form.
3. The TOML writer leaves the default value out of the document.
4. A dashboard that states `"utc"`, and a dashboard that states no field,
   draw every screen exactly as before this record. The program then reads no
   time zone.

### Clock of a panel

5. `thunderbox-widgets` holds the trait `Zone`. Its one method,
   `offset_seconds`, returns the offset from UTC at one moment, in seconds.
   `FixedZone` is a zone of one offset. A zone must be `Send` and `Sync`, so
   a panel that holds a clock keeps the traits `Send` and `Sync`.
6. `thunderbox-widgets` holds the value `ClockZone`. Its variant `Utc` is the
   default, and its variant `Local` borrows a `Zone`. Its methods write each
   text of a time of day: `time`, `label`, `name`, `named`, `ends`,
   `held_window`, and `held_window_short`.
7. `TimeSeriesPanel`, `TablePanel`, and `TopPanel` each hold a method `clock`
   that takes a `ClockZone`. The chart reads it for the labels of
   `TimeLabels::Clock` alone.
8. Each text takes the offset of its own moment. Two labels of one chart, and
   two rows of one table, can therefore hold two offsets.

### Texts

9. A local clock names itself by its offset from UTC, in the form `+11:00` or
   `-03:30`. An offset that is not a whole number of minutes also writes its
   seconds. A local clock with an offset of 0 writes `+00:00`, so a reader
   sees the difference from the clock of UTC.
10. This table states each place:

    | place | UTC | a local clock |
    |---|---|---|
    | the time now of the title bar | `14:03:22 UTC` | `01:03:22 +11:00` |
    | a held range of the title bar | `14:00:00 to 14:02:00 UTC` | `01:00:00 to 01:02:00 +11:00` |
    | a range with one fixed end | `14:00:00 UTC to now` | `01:00:00 +11:00 to now` |
    | the sentence of a held window | `The panels hold 14:00:00 to 14:02:00 UTC. Press f to follow the clock behind, or 0 to return.` | `The panels hold 01:00:00 to 01:02:00 +11:00. Press f to follow the clock behind, or 0 to return.` |
    | the short form of that sentence | `Held 14:00:00 to 14:02:00. f follows, 0 returns.` | `Held 01:00:00 to 01:02:00 +11:00. f follows, 0 returns.` |
    | a label of a held chart | `14:00:00` | `01:00:00` |
    | a cell of a time column | `14:00:00` | `01:00:00` |

11. The two ends of a window can hold two offsets. Each end then names its own
    offset, as in `02:30:00 +11:00 to 02:30:00 +10:00`. The title bar and both
    forms of the status row follow this rule.
12. The short form of UTC names no clock, as before. The short form of a local
    clock holds the offset. Each form of the row therefore shows a reader
    which clock it holds.
13. A label of a chart and a cell of a table hold the time alone. The title bar
    names the clock of the screen.
14. A window of one day or more writes the local date, in the form
    `MM-DD HH:MM`.
15. A text that holds no time of day does not change. The labels that state a
    distance from the present moment are such texts, and so is the sentence of
    a following window.

### Zone of the machine

16. `thunderbox-dashboard` holds `LocalZone`, which implements `Zone`. It reads
    the zone of the machine in this order: the environment variable `TZ`, the
    file `/etc/localtime`, and then the clock of UTC.
17. A variable `TZ` that names no zone gives the clock of UTC, and `LocalZone`
    then does not read the file. The C library follows the same rule.
18. `LocalZone` reads the zone one time, at the first moment that a panel asks
    for an offset. It keeps the rules of the zone, and it finds the offset of
    each moment in those rules. A change of the offset for daylight saving time
    therefore reaches the screen with no restart.
19. `LocalZone::from_tz` returns the zone that a text of the variable `TZ`
    names. A program can show the local time of another place with it.
20. `DashboardView` holds a zone, and its default is `LocalZone::new`.
    `DashboardView::with_zone` replaces the zone. `DashboardView::clock_zone`
    returns the clock of a dashboard: `ClockZone::Utc`, or the zone of the view
    for a dashboard that states `clock = "local"`.
21. `DashboardView::render` gives that clock to each chart, each table panel,
    and each top panel. The measurement of a stack of charts reads the same
    clock.
22. The program reads `DashboardView::clock_zone` for the title bar and for the
    status row. The panels and the rows of the program therefore read one
    clock.

### Library

23. The crate `tz-rs` reads the rules of a zone. It adds one package to
    `Cargo.lock`. It holds no dependency and no `unsafe` code, and it calls no
    function of the C library.
    [The research document](../research.md#time-zone-library-tz-rs) holds the
    evidence for this choice and for each crate that the project rejected.
24. `thunderbox-dashboard` alone depends on `tz-rs`. `thunderbox-widgets` and
    `thunderbox-core` gain no dependency.

### Data source testdata and the pictures

25. No dashboard of the repository states the field, and no scene of
    `scripts/record-demo.py` states it. Each picture of `docs/media` therefore
    shows UTC, and no picture changes. A picture must not show the zone of the
    machine that records it.

### Records that the project accepted before this code joined `main`

The code of this record joined `main` after ADR 0138 to ADR 0150. These rules
join this record to those records. Each rule of each record holds.

26. A chart can write its time labels in the line of the axis of time
    ([ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md)). Those labels take the clock of the panel, as the
    labels below the line do. A label holds the same count of cells on each
    clock, so each label stands in the same place on each clock.
27. The key `z` shows one panel on the whole area of the panels
    ([ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)). That panel takes the clock of the dashboard, as each
    panel does. The title bar and the status row keep that clock on the full
    screen.
28. The status row keeps each rule of [ADR 0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md),
    [ADR 0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md), and [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md). The sentence of a held window
    takes its form first. The hints of the keys and the footprint then take
    the room that stays. On a local clock, these widths follow:
    - the complete sentence and the whole footprint need 138 cells;
    - the complete sentence and the short form of the footprint need 116
      cells;
    - on the full screen, the complete sentence and the list of the keys need
      185 cells.
29. A range that follows the clock behind names each end in the unit of its
    width ([ADR 0147](0147-the-range-of-a-window-that-follows-the-clock-behind-reads-in-the-unit-of-its-width.md)). That text holds no time of day, so it is the
    same on each clock. The key `f` holds such a range again, and the held
    range then names its two moments on the clock of the dashboard.
30. The field `marker` of the top level ([ADR 0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md)) and the field
    `clock` are two separate fields. A file can state both, and the writer
    keeps both.

## Changes of the public API

A program that embeds a panel or a dashboard keeps each call that it holds.
Each change adds an item, with one exception.

| crate | change |
|---|---|
| `thunderbox-core` | The new enum `Clock`. |
| `thunderbox-core` | The new public field `Dashboard::clock`. This change is the exception. A program that builds a `Dashboard` with every field by name must add the field. A program that reads a file, or that ends the value with `..Default::default()`, needs no change. Each earlier field of the top level made the same change. |
| `thunderbox-widgets` | The new trait `Zone`, the new struct `FixedZone`, and the new enum `ClockZone`. |
| `thunderbox-widgets` | The new methods `TimeSeriesPanel::clock`, `TablePanel::clock`, and `TopPanel::clock`. Each one has the default `ClockZone::Utc`. |
| `thunderbox-widgets` | `TimeSeriesPanel`, `TablePanel`, and `TopPanel` keep the traits `Send` and `Sync`. |
| `thunderbox-widgets` | `format_time`, `format_clock`, `format_held_window`, and `format_held_window_short` keep their arguments, and each one still writes UTC. |
| `thunderbox-dashboard` | The new struct `LocalZone`, and the new methods `DashboardView::with_zone` and `DashboardView::clock_zone`. |
| `thunderbox-dashboard` | `DashboardView` keeps the traits `Debug`, `Clone`, `Default`, `Send`, and `Sync`. `DashboardView::render` keeps its arguments. |
| `thunderbox-dashboard` | The crate gains the dependency `tz-rs`. |

## Consequences

- The time now of a local clock holds 15 cells, and the time now of UTC holds
  12 cells. Each other text of the title bar therefore leaves at a width that
  is 3 cells larger. The row is empty under 15 cells. The order of the texts
  and each other rule of ADR 0119 and of ADR 0124 stay the same.
- The sentence of a held window holds 96 characters on a local clock, and 93 on
  the clock of UTC. Its short form holds 55 characters, and 48 on the clock of
  UTC. The rules of the width of the status row stay the same. Beside the
  sentence of one error, the short local form needs 82 cells, and the short
  form of UTC needs 75. A terminal of 80 columns that shows an error therefore
  drops the short local form.
- CLAUDE.md section 1.5 holds a row for the short local form, and its row of
  the title bar holds the text `01:03:22 +11:00`.
- The labels of a held chart keep their width, so no chart changes its size.
- A window that holds a change of the offset shows one time of day at two
  labels, or it shows no label for one hour. The chart draws no mark at the
  moment of the change.
- A panel alone names no clock. A program that draws a table panel with a local
  clock and no title bar must tell its reader which clock the panel shows.
- The first offset that a local dashboard asks for reads one variable and one
  small file. The title bar or `DashboardView::render` asks for that offset.
  Each later offset reads nothing.
- `LocalZone` reads the zone one time. A person who gives the machine another
  zone must start the program again.
- A machine that holds no zone shows the clock of UTC with the name `+00:00`.
- The tests of the program set the variable `TZ` for the program that they
  start. The text `AAA-10BBB,M10.1.0,M4.1.0/3` holds the rules themselves, so
  the tests need no zone file.
- A later change that writes a time of day in a new place must take a
  `ClockZone`. A place that calls `format_time` or `format_clock` directly
  writes UTC on a local dashboard, and no tool reports that fault.
- The count of the doctests rises from 55 to 59. `thunderbox-widgets` gains
  three, and `thunderbox-dashboard` gains one.
- The measurement of a stack of charts reads the clock of the dashboard. A
  label of each clock holds the same count of cells, so no test can find a
  difference there.
- `Cargo.lock` gains the package `tz-rs`, so `nix flake check` must run after
  this change.

## Measurements

The research document holds the measurements of each library. These
measurements belong to the code of this record, on top of the commit `8264a8c`
of `main`. A reader made each one on 2026-12-03.

| command | result |
|---|---|
| `cargo add -p thunderbox-dashboard tz-rs@0.7`, and a comparison of `Cargo.lock` | 1 new package, `tz-rs` 0.7.3. No other package changed. |
| `nix develop -c cargo test --no-fail-fast` | 2,807 tests passed, and 0 failed. The count holds the doctests. This record adds 76 tests and 4 doctests. |
| `nix shell --inputs-from . rust-overlay#rust_1_88_0 -c sh -c 'CARGO_TARGET_DIR=target/oldest cargo test --locked'` | 2,807 tests passed with release 1.88.0, which is the oldest release, and 0 failed. |
| `nix flake check` | The package and the shell built for `aarch64-darwin`. The check phase of the package ran 2,807 tests in the sandbox of Nix, and 0 failed. |

## Designs that the project rejected

- **The short name of the zone, as `AEDT`.** A short name is not unique. The
  name `CST` belongs to more than one zone, and so does `IST`. The rules in the
  variable `TZ` can also hold a name that a person invented. An offset states
  the one fact that a reader needs to convert a time.
- **One offset that the program reads when it starts.** Such a number writes a
  wrong time for each moment of the other season, and it needs a restart at
  each change of the offset.
- **The crate `time`, a call of the C library, the crate `jiff`, the crate
  `chrono`, a reader inside this project, and the program `date`.**
  [The research document](../research.md#time-zone-library-tz-rs) states the
  fault of each one.
- **A trait `Zone` with no bound of `Send` and `Sync`.** A panel borrows the
  zone, so each panel that holds a clock would lose the traits `Send` and
  `Sync`. A program that sends a panel to another thread would then not
  compile.
- **A clock inside `PanelOptions`.** That value states how a panel writes a
  number, and it implements `PartialEq` and `Copy`. A borrowed zone cannot be
  compared, so the field would take both traits from a public type.
- **A third variant of `TimeLabels` that holds a zone.** A new variant breaks
  each program that matches on that enum, and a borrowed zone gives the enum a
  lifetime.
- **The reader of the zone inside `thunderbox-widgets`.** ADR 0004 keeps that
  crate free of each dependency that a panel does not need. A program that
  draws one panel with its own data gives its own `Zone`.
- **The reader of the zone inside the program alone.** A program that embeds a
  dashboard would then draw UTC for a file that states `clock = "local"`, and
  nothing would report it.
- **A new read of the zone each few minutes.** It follows a person who gives
  the machine another zone, and it puts a read of a file into the path that
  draws. Nobody asked for it. A later record can add it.
- **The offset in each label and in each cell.** A label of 15 characters takes
  7 more cells from each chart, and a time column takes 7 more cells from each
  table.
- **The name of a zone in the dashboard file, as `clock = "Europe/Paris"`.**
  Nobody asked for it. The variable `TZ` gives one run another zone, and
  `DashboardView::with_zone` gives a program another zone. A later record can
  add a third value.
