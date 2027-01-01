# ADR 0239: The panels, the parser, and the time take property tests, and extreme numbers have limits

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2027-01-02 |
| Source | A request of the owner of the project, on 2027-01-01. |
| Code | `crates/thunderbox-widgets/src/panel_properties.rs`, `crates/thunderbox-core/src/dashboard_cases.rs`, `crates/thunderbox-core/src/dashboard_properties.rs`, `crates/thunderbox-core/src/time_properties.rs`, `crates/thunderbox-core/src/timegrid_properties.rs`, `LARGEST_END` of `axis.rs`, `RowPlace` of `scroll.rs`, `check_range` of `dashboard.rs`, and `MAX_SERIES` of the crate `thunderbox-source-testdata` |
| Tests | The properties of these files and of `crates/thunderbox-dashboard/tests/dashboard_properties.rs`. The four files `docs/contributor/mutants/0239-*.toml` take out of the code the rules that only these tests hold. |
| Related | [ADR 0069](0069-a-chart-cuts-its-line-at-each-hole.md), [ADR 0073](0073-a-duration-that-does-not-fit-returns-an-error.md), [ADR 0074](0074-validate-checks-the-time-range.md), [ADR 0076](0076-a-key-that-would-pass-the-limit-leaves-the-range-as-it-was.md), [ADR 0077](0077-the-text-form-of-an-offset-keeps-a-unit-that-a-person-can-read.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md), [ADR 0167](0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md), [ADR 0194](0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md), [ADR 0230](0230-the-property-tests-of-the-store-file-and-of-the-layout-use-proptest-with-a-fixed-seed.md) |

## Context

[ADR 0230](0230-the-property-tests-of-the-store-file-and-of-the-layout-use-proptest-with-a-fixed-seed.md) gave property tests to the store file and to the layout, and they
found one fault. Four more parts of the library take inputs of many shapes: the
panels, the parser of a dashboard file, the time range, and the grid of time. Their
tests used fixed examples.

## Decision

### The tests

The rules of ADR 0230 apply to each property of this record: the fixed seed, no file
after a failure, and a named test for each fault.

| part | properties | what the inputs are |
|---|---|---|
| the panels | 21 | each kind of panel in areas of any size, with holes, infinite values, and very large numbers |
| the parser | 16 | dashboard files that follow the page of the dashboard file, and the same files with faults |
| the time range and the text of a duration | 15 | ranges at the limits of the number, and sequences of keys |
| the grid of time | 14 | grids of any width and any count, and points in any order with holes |

Two of the properties of the parser are in `thunderbox-dashboard`. They draw each
file that the parser accepts. Both crates read the same inputs from
`dashboard_cases.rs`. The test of `thunderbox-dashboard` names the path of that file,
because a public module for the tests would change the interface of the core.

### The rules that the faults led to

1. **The ends of an axis stay inside 1e300.** ratatui multiplies the height of an axis
   by the count of the rows of dots. An infinite product gave a line of 2 to the
   power 64 dots, and the draw did not end. A time series panel and a strip panel
   limit the two ends. A value outside them leaves the plot. A small chart divides
   its numbers, so its shape stays.
2. **Each `min` and each `max` of a dashboard file is a finite number.** A panel, a
   part, and a chart return an error for an infinite end and for `nan`.
3. **The option `series` of `testdata` is 1,000 or less.** With no limit, a large count
   used more and more memory, and the query did not end.
4. **The place of a held table names one row among the rows of one time.** ADR 0194
   started the view at the first row of the held time or later. A move down inside the
   rows of one time then went back to the first of them. A table whose times fall did not
   leave its first row. `RowPlace::Held` now also holds `same_time`, which is the
   count of the rows of that time above the view. The view starts at the row with that
   count. When fewer rows hold the time, it starts at the last of them. When no row
   holds the time, the rule of ADR 0194 applies.

## Consequences

- The properties also found these faults, and each repair has a named test:
  - a part of a grid cell near the width 65535 stopped a debug build;
  - a gauge drew an empty bar for the largest value of the widest range;
  - a very large count of bits had the text `infPibit`;
  - the search for a round number of an axis had no end for the largest numbers;
  - a number next to 0 and the planned width of a very large number stopped a debug
    build.
- `TimeGrid::steps_of_window` gave one step for a window that ends before it starts
  inside one step. Its comment states an empty range, and the method now returns one.
- A program that builds `RowPlace::Held` must state the new field.
- When the data loses only some rows of the held time, the view moves by that count of
  rows.
- A threshold can still hold `nan`, so the comparison of decision 10 of ADR 0167 stays.
- `proptest` is now also a dev-dependency of `thunderbox-core` and of
  `thunderbox-widgets`. `Cargo.lock` gains no package.

## Measurements

A person wrote the mutants for the conditions and the sums of each part.

| part | mutants | caught by a property | caught by a property alone | caught by no test |
|---|---|---|---|---|
| the panels | 52 | 33 | 8 | 9 |
| the parser | 33 | 29 | 4 | 0 |
| the time range | 35 | 34 | 9 | 0 |
| the grid of time | 35 | 35 | 5 | 0 |

Three of the 9 mutants of the panels now have a named test. The other 6 change no
result that a person can see. For example, a later line of the code repeats the check.

In a debug build, the slowest property of the panels takes about 1.1 seconds. Each
property of the other parts takes less than 0.8 seconds in the usual run, except the two
that draw. Those take less than 3 seconds for 400 dashboards each.

## Designs that the project rejected

- **A limit for the values, and not for the axis.** A panel of numbers writes a value
  near 1e306 correctly. Only the draw of a line needs the limit.
- **A correction in ratatui.** This project repairs such a fault in its own code.
- **The position of the row alone as the place of a held table.** The oldest rows leave the
  data, so the same position then names another row. ADR 0194 gives the reason.
