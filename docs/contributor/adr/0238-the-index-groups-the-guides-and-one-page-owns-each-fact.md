# ADR 0238: The index groups the guides, and one reference page owns each fact

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2027-01-01 |
| Source | A review of the structure of the documentation, on 2027-01-01. |
| Code | `docs/user/README.md`, the pages of `docs/user`, `CLAUDE.md` section 8.1 |
| Tests | No test checks these rules. A reader checks them. |
| Related | [ADR 0001](0001-record-architecture-decisions.md), [ADR 0002](0002-write-every-document-in-simplified-technical-english.md), [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md), [ADR 0229](0229-a-comment-states-the-rule-of-today-and-the-record-holds-the-history.md) |

## Context

The user documentation follows Diátaxis, which divides documentation by the need
of the reader. Section 8.1 of [`CLAUDE.md`](../../../CLAUDE.md) gives the four
kinds: tutorial, how-to guide, reference, and explanation. A review read every
page of `docs/user` with that method. It found that the four folders serve the
reader. It also found these faults:

- The index of the guides was one table of 34 rows. A reader had to read the
  whole table to find a task.
- Some facts stood on two or three pages, and the copies did not agree. The
  default steps of the keys `-` and `+`, and the kinds of panel that read a
  field, are two examples.
- A matrix in `docs/user/reference/panels/README.md` repeated which kind of panel
  reads each field. The column "the kinds that read it" of the dashboard file page
  and the page of each panel hold the same fact.
- The guide on the room of an axis held the steps of `max_percentile` too. A
  reader whose chart is flat after one spike did not find them by its title.
- The title of the guide on the field `align` named the cells of a chart, and not
  the goal of the reader.

Many records, `CLAUDE.md`, and some comments of the code name the pages by their
paths. A record never changes its decision, so a new path of a page leaves an old
path in each such record.

## Decision

The project keeps the four folders and the path of every page. These rules
govern the pages:

1. `docs/user/README.md` divides the guides into groups. Each group has a heading
   of the third level and a table with its own header row. A new guide takes a row
   in the group that fits.
2. One page owns each fact. Another page states only the part that its reader
   needs for the task, and it links to the owner.
3. The guide `repair-a-chart-that-one-spike-makes-flat.md` holds the steps of
   `max_percentile`. The old heading stays in the old guide with a link, so an old
   anchor still works.
4. The guide `start-each-chart-of-a-stack-at-the-same-cell.md` has the title "Show
   one moment at the same column of each chart". Its path stays.
5. `docs/user/reference/panels/README.md` holds no matrix of the fields.

This table gives the owner of each fact that had more than one place. Each path
starts at `docs/user/reference`:

| fact | owner |
|---|---|
| the default steps of the keys `-` and `+` | `time-ranges.md`, "Steps of the width" |
| the time zone of a local clock | `time-ranges.md`, "Time zone of a local clock" |
| the units, the round numbers, and the thresholds | `numbers-and-units.md` |
| the width of the labels of an axis | `panels/timeseries.md`, "The label column" |
| the text on the bar of a gauge | `panels/gauge.md`, "Bar" |
| the sort, the scroll, and the cells of a table panel and a top panel | `panels/table.md` |
| the title bar, the status row, and the keys | `command-line.md` |
| the rules and the types for a program that holds thunderbox | `crates.md` |
| the bars of a small chart, and the font of each marker | `dashboard-file.md`, "Field `marker`" |
| the kinds of panel that read a field | `dashboard-file.md`, "Table `[[panel]]`" |

## Consequences

- A change corrects a fact on one page. It then searches `docs/user` for each page
  that links to the owner.
- A reader of a guide follows a link for a limit or for a table of values.
- A heading that a link names keeps its text. No command of the project compares
  an anchor with the headings of a page, so a reader compares it.
- The sidebar of the site shows the guides in the order of the groups. It does
  not show the title of a group, because the command `cargo xtask site generate`
  reads only the headings of the second level.

## Designs that the project rejected

- **Divide each long reference page into several pages.** A reader searches one
  page for one fact. New pages need new paths, and the old paths stand in the
  records. Headings and a table of contents solve the same problem at a smaller
  cost.
- **Merge guides that share a field.** Each guide answers one task, and its title
  names that task. A merged guide hides one task under the title of another, as
  the steps of `max_percentile` show.
- **Keep the matrix of the fields, and complete it.** The matrix would stay a
  third copy of one fact, and a new field would need three corrections.
- **Show the groups in the sidebar.** The generator in `crates/xtask` would then
  read the headings of the third level. That design changes the code of the site
  and its tests, and the index already shows the groups.
