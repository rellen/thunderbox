# ADR 0206: The scene built_in records the dashboard inside thunderbox on a terminal of 116 columns

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-21 |
| Source | A request of the owner of the project, on 2026-12-21: record the scene `built_in` on a wider terminal, so that its picture shows each hint of the status row. |
| Code | the scene `built_in` of `scripts/record-demo.py` |
| Tests | No test holds the size of a scene. The test `the_hint_of_the_sort_follows_the_hint_enter_fold` of `crates/thunderbox/src/sort_tests.rs` holds the widths of the status row that this record uses. |
| Related | [ADR 0204](0204-the-dashboard-inside-thunderbox-shows-each-kind-of-panel.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md), [ADR 0130](0130-a-picture-stays-under-250-kilobytes.md) |

## Context

[ADR 0204](0204-the-dashboard-inside-thunderbox-shows-each-kind-of-panel.md)
gave the dashboard inside thunderbox a row panel. The status row then adds the
hint `enter fold` after the list of the keys. The list and that hint take 91
columns.

The scene `built_in` of `scripts/record-demo.py` recorded the dashboard on a
terminal of 100 columns. On that terminal, two hints of the status row did not
fit:

- the hint `z full screen` needs 106 columns beside `enter fold`;
- the hint `,.i sort` needs 101 columns beside `enter fold`.

The picture `docs/media/built_in.gif` therefore showed neither hint. ADR 0204
named a scene of 116 columns as a design that it rejected. The request of that
day asked for a dashboard that stays readable at the size of the scene.

The owner of the project then asked for the wider scene, so that the picture
shows each hint.

## Decision

**The scene `built_in` holds 116 columns and 30 rows.** On that terminal, the
status row always holds the list of the keys, `enter fold`, and
`z full screen`. It also holds `,.i sort` before `z full screen` while the scene
selects the table panel or the top panel. The picture then shows each hint of
the status row at least once.

The scene keeps its steps. The key `Tab` already selects the table panel and
the top panel, so the scene needs no new key.

The rules of `with_row_key`, `with_sort_key`, and `with_full_screen_key` in
`crates/thunderbox/src/lib.rs` do not change.

## Consequences

ADR 0204 holds, except for one rule: the scene `built_in` keeps 100 columns
and 30 rows. This record replaces that rule. Each other rule of ADR 0204
holds, and the dashboard still stays readable on a terminal of 80 columns and
24 rows.

The picture `docs/media/built_in.gif` is wider, so it holds more bytes. It
stays under the limit of 250,000 bytes of ADR 0130. The section Measurements
states the size.

A later change that adds a hint to the status row of this dashboard checks the
width again. The list of the keys, `enter fold`, `,.i sort`, and
`z full screen` take exactly 116 columns, so a new hint does not fit beside
all three on this terminal.

## Measurements

Each measurement ran the scene `built_in` with the function `record` of
`scripts/record-demo.py`, the variable `THUNDERBOX_NO_STORE=1`, and the
option `--cols`. A short script replayed each cast file and read the last row
of the screen.

- On 115 columns, the status row read the list of the keys, `enter fold`, and
  `z full screen`, 106 cells. While the scene selected the table panel or the
  top panel, it read the list of the keys, `enter fold`, and `,.i sort`, 101
  cells, with no `z full screen`.
- On 116 columns, the status row read the list of the keys, `enter fold`, and
  `z full screen`, 106 cells. While the scene selected the table panel or the
  top panel, it read the list of the keys, `enter fold`, `,.i sort`, and
  `z full screen`, 116 cells.
- `agg` wrote the picture of 116 columns and 30 rows in 165,062 bytes and 28
  frames. The picture of 100 columns held 147,956 bytes.

## Designs that the project rejected

- **A scene of 100 columns.** The picture then shows neither `z full screen`
  nor `,.i sort`. A person who reads the picture does not learn the key `z` or
  the keys of the sort from it.
- **A change to the order in which the hints drop.** The status row could drop
  `enter fold` before `,.i sort`. That change alters the rules of the status
  row for each dashboard and each terminal, and not the picture alone. The
  owner of the project chose the wider scene.
- **A scene of 106 columns.** On that terminal, the picture shows each hint at
  some time. The row shows `z full screen` while the scene selects another
  panel, and `,.i sort` while it selects the table panel or the top panel. But
  the row then drops `z full screen`, so the picture never shows the whole row
  of a table panel or a top panel. The measurement on 115 columns shows the
  same drop. The owner of the project asked for 116 columns.
