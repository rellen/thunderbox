# ADR 0201: A row panel and a chart accept fields that they ignore

| field | value |
|---|---|
| Status | Superseded by [ADR 0205](0205-the-program-rejects-a-field-of-a-number-on-a-row-panel-and-the-field-reduce-on-a-panel-that-reduces-no-column.md) |
| Recorded | 2026-12-18 |
| Source | [ADR 0200](0200-the-program-rejects-a-threshold-on-a-time-series-panel-a-strip-panel-or-a-row-panel.md) |
| Code | `crates/thunderbox-core/src/dashboard.rs` (`Dashboard::validate`), `crates/thunderbox-widgets/src/timeseries.rs`, `crates/thunderbox-widgets/src/strip.rs`, `crates/thunderbox-widgets/src/row.rs` |
| Tests | No test holds the rule, because the project has not taken a decision. |
| Related | [ADR 0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) |

## Context

ADR 0200 makes `Dashboard::validate` return an error for a threshold on a time
series panel, a strip panel, or a row panel. Those kinds accept other fields
that they ignore too. A person who writes such a field sees no change on the
screen, and no message says why.

A probe loaded a dashboard of one panel with each field below, at commit
`c21f4d5` on 2026-12-18. Each dashboard loaded with no error:

| kind | field that loads | what the panel does with it |
|---|---|---|
| `row` | `unit` | ignores it |
| `row` | `decimals` | ignores it |
| `row` | `min` | ignores it. `validate` still checks that `min` is smaller than `max`. |
| `row` | `max` | ignores it |
| `row` | `reduce` | ignores it |
| `timeseries` | `reduce` | ignores it |
| `strip` | `reduce` | ignores it. `StripChart::from_chart` passes the field to each chart, and a chart reads no `reduce`. |

The page of each panel states that the panel ignores the field.
`unit_color = true` on a row panel already returns an error (ADR 0129).

No reader measured a dashboard file of a person outside the repository. The
count of such files that state one of these fields is not known.

## Decision

The project has not taken a decision.

## Consequences

Each field of the table stays accepted with no effect until a later record
decides.

## The question that remains

The work is one check for each field of the table, in the form of the check
of ADR 0200. Each check takes its tests, its mutants, and its documents. The
work is small.
Its worth is a message in place of a field that does nothing. Its cost is a
file that loads today and stops the program after the change.

The next design must answer these questions:

1. Does each field of the table take an error, as the threshold does? A row
   panel shows no data, so each of its five fields means nothing there. A
   `reduce` on a chart can mean a later feature, such as a value in a legend.
2. Does the field `reduce` of a strip stay, because a later chart can read it?
3. Does a `min` or a `max` on a row panel keep the check of their order, or
   does the new error come first?
