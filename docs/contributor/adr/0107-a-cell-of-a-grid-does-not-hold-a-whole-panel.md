# ADR 0107: A cell of a grid does not hold a whole panel

| field | value |
|---|---|
| Status | Rejected |
| Recorded | 2026-11-30 |
| Source | new |
| Code | none |
| Tests | none |
| Related | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0030](0030-a-set-of-queries-holds-one-job-for-each-panel.md) |

## Context

A person asked for a grid in which each cell shows one core of a processor. The
person said that the grid can show widgets inside it, and that the project
should reuse the widgets of ratatui where it can. The person then chose the
form of a cell: a cell is one row of small parts. A part is a label, a chart
that is one cell tall, or a value. The dashboard file lists the parts. A whole
panel in a cell is not part of this work.

The investigation compared three designs for the grid. ADR 0106 records the
design that the project took. This record states the other two designs, and
the fault that the investigation found in each one.

## Decision

The project does not build a grid whose cell holds a whole panel. The project
does not build a table panel that draws a chart in a column either.

## Designs that the project rejected

- **A container whose cells hold whole panels.** The file would nest panels
  inside a panel. The example needs 5 panels for each core. The file cannot
  know the count of the cores. The design therefore also needs a rule that
  repeats a panel for each value of a label. Each nested panel is a job of the runtime
  (ADR 0030), asks for its own points (ADR 0023), and draws a border. The
  design therefore needs these changes: the runtime, the function `places` of
  the layout, the selection by the key Tab, and a form of a panel that draws no
  border. The design cannot draw the example in one row of text for each core.
  A panel has a border and a minimum size of 3 rows. The cost is large for this
  request. A later request can still ask for a panel in a cell. That
  request needs a new record that answers the questions above.
- **A table with a chart column, and a table that wraps its rows.** The design
  gives the table panel one row for each core. The columns are the name, a
  chart, a value, a chart, and a value. A new field wraps the rows into several
  columns. The design reuses `plan_widths`, the fixed widths, and the rule that
  rounds a number to fit (ADR 0086). The fault: `table.rs` holds 2,170 lines
  today, and it draws the rows of a list of numbers and of text. The join of
  several targets by a label is new there. The wrap is new there too. A cell of
  a table is text, so it holds no chart today. The result is the design of ADR
  0106, placed inside a file that already does two other tasks. The planner of
  `cells.rs` and the new panel keep the three tasks apart.

## The question that remains

A grid with a whole panel in each cell needs answers to three questions:

1. How does a file repeat one panel for each value of a label?
2. Does a nested panel hold its own job and its own point limit, or does it
   share the job of the grid?
3. How does the key Tab select a panel inside a grid?

No person asked for this work. A new record can take the design when a person
does.
