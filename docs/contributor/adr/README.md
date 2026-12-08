# Architecture decision records

An architecture decision record (ADR) states one decision of this project. It
states the context, the decision, and the consequences of that decision. A
person who changes the code reads the record before the change. A person who
takes a new decision writes a new record.

ADR 0001 states why this project keeps these records. It also states the rules
of this folder.

## Status of a record

| status | meaning |
|---|---|
| Accepted | The project took the decision. The code follows it, unless the record states otherwise. |
| Proposed | The project has not taken a decision. The record states the question, the work, and the designs that the project examined. |
| Superseded | A later record replaced this decision. The record names the later record. |
| Rejected | The project examined the design and did not take it. The record states the fault that a reader measured in it. |

## Form of a record

Copy [the template](0000-template.md) for a new record. Give it the next free
number, and give it a name of lowercase words, joined by hyphens. Add a row to
the table below.

A record never changes its decision. A new decision takes a new record, and the
new record supersedes the old one. A record can gain a correction of a fact, a
new measurement, or a link to a later record.

## Records

The column `source` names the place that held the decision before this folder
existed. Each such record holds the text of that place, in the form of a record.
That text then left the place.

The file `docs/ARCHITECTURE.md` no longer exists. The commit
`4d8c223a0e7ea3bd62b85e7819be8c4ee10cb451` holds its last form. This command
writes that form:

```
git show 4d8c223a0e7ea3bd62b85e7819be8c4ee10cb451:docs/ARCHITECTURE.md
```

| number | title | status | source |
|---|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record each architecture decision | Accepted | new |
| [0002](0002-write-every-document-in-simplified-technical-english.md) | Write every document in Simplified Technical English | Accepted | `CLAUDE.md` section 1 |
| [0003](0003-agree-on-the-answer-and-not-on-the-question.md) | Agree on the form of the answer, and not on the form of the question | Accepted | `docs/ARCHITECTURE.md` section 2 |
| [0004](0004-design-for-the-way-inside-another-program-first.md) | Design for the way inside another program first | Accepted | `docs/ARCHITECTURE.md` section 1 |
| [0005](0005-one-trait-is-the-seam-of-every-data-source.md) | One trait is the seam of every data source | Accepted | `docs/ARCHITECTURE.md` section 3 |
| [0006](0006-use-ratatui-crossterm-and-tokio.md) | Use ratatui, crossterm, and tokio, and no other library of that kind | Accepted | `docs/ARCHITECTURE.md` section 4 |
| [0007](0007-the-settings-of-a-panel-win-over-the-column.md) | The settings of a panel win over the configuration of a column | Accepted | `docs/ARCHITECTURE.md` section 5 |
| [0008](0008-draw-each-chart-through-a-wrapper-of-the-project.md) | Draw each chart through a wrapper of the project | Accepted, not built | `docs/ARCHITECTURE.md` section 5, and section 13 item 3 |
| [0009](0009-the-data-source-reduces-the-points.md) | The data source reduces the points | Accepted | `docs/ARCHITECTURE.md` section 6 |
| [0010](0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md) | The program that runs alone is a dashboard over sysinfo | Accepted | `docs/ARCHITECTURE.md` section 7 |
| [0011](0011-add-a-data-source-as-code-behind-a-feature.md) | Add a data source as code behind a feature | Accepted | `docs/ARCHITECTURE.md` section 10 |
| [0012](0012-the-five-duties-of-a-data-source.md) | The five duties of a data source | Accepted | `docs/ARCHITECTURE.md` section 10 |
| [0013](0013-one-connection-carries-both-ways-over-ssh.md) | One connection carries both ways over SSH | Proposed | `docs/ARCHITECTURE.md` section 11 |
| [0014](0014-the-file-format-of-a-dashboard-is-toml.md) | The file format of a dashboard is TOML | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0015](0015-both-ways-into-another-program-are-in-scope.md) | Both ways into another program are in scope | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0016](0016-a-program-that-holds-a-dashboard-holds-four-rules.md) | A program that holds a dashboard holds four rules | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0017](0017-the-dashboard-applies-the-pattern-of-a-legend.md) | The dashboard applies the pattern of a legend | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0018](0018-a-refresh-keeps-the-answer-of-each-panel.md) | A refresh keeps the answer of each panel | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0019](0019-the-runtime-holds-one-query-to-a-limit.md) | The runtime holds one query to a limit | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0020](0020-a-task-that-ends-with-no-answer-gives-an-error.md) | A task that ends with no answer gives an error | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0021](0021-a-new-area-waits.md) | A new area waits, and the next set of queries carries it | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0022](0022-an-area-that-changes-no-point-limit-starts-no-set.md) | An area that changes no point limit starts no set of queries | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0023](0023-each-panel-asks-for-the-points-of-its-own-width.md) | Each panel asks for the points of its own width | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0024](0024-a-panel-that-the-renderer-drops-asks-for-nothing.md) | A panel that the renderer drops asks for nothing | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0025](0025-the-rows-of-the-grid-belong-to-the-dashboard.md) | The rows of the grid belong to the dashboard | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0026](0026-panel-state-gains-no-fourth-variant.md) | `PanelState` gains no fourth variant | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0027](0027-a-dropped-panel-keeps-its-answer.md) | A panel that the renderer drops keeps its answer | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0028](0028-the-caller-reports-one-area-as-a-size.md) | The caller reports one area as a size | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0029](0029-the-runtime-asks-about-every-panel-until-an-area-arrives.md) | The runtime asks about every panel until an area arrives | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0030](0030-a-set-of-queries-holds-one-job-for-each-panel.md) | A set of queries holds one job for each panel | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0031](0031-a-snapshot-waits-in-a-third-case.md) | `Snapshot::is_loading` gains a third case | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0032](0032-each-rule-of-the-path-of-an-area-holds-a-test.md) | Each rule of the path of an area holds a test | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0033](0033-no-text-writes-the-password-of-an-address.md) | No text writes the password of an address | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0034](0034-a-dashboard-reads-more-than-one-data-source.md) | A dashboard reads more than one data source | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0035](0035-the-program-binds-each-key-of-the-time-range.md) | The program binds each key of the time range | Superseded by [0093](0093-a-person-can-follow-the-clock-behind-the-present.md) | `docs/ARCHITECTURE.md` section 12 |
| [0036](0036-each-label-of-the-time-axis-states-its-distance-from-now.md) | Each label of the axis of time states its distance from the present moment | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0037](0037-the-refresh-continues-while-the-window-stands-still.md) | The refresh continues while the window stands still | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0038](0038-a-sysinfo-sample-carries-the-moment-of-the-machine.md) | A sample of sysinfo carries the moment of the machine | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0039](0039-a-stack-of-charts-can-share-one-width.md) | A stack of charts can share one width | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0040](0040-a-reference-to-a-variable-reaches-the-query-alone.md) | A reference to a variable reaches the query alone | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0041](0041-validate-reports-the-fault-of-a-variable.md) | `Dashboard::validate` reports the fault of a variable | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0042](0042-the-runtime-asks-for-the-choices-of-a-variable-once.md) | The runtime asks for the choices of a variable one time | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0043](0043-the-program-binds-each-key-of-a-variable.md) | The program binds each key of a variable | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0044](0044-the-row-of-variables-holds-short-labels.md) | The row of the variables holds short labels | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0045](0045-the-panels-of-one-set-of-queries-run-at-the-same-time.md) | The panels of one set of queries run at the same time | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0046](0046-a-top-list-is-a-kind-of-panel-of-its-own.md) | A list in the form of `top` is a kind of panel of its own | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0047](0047-the-process-list-of-sysinfo-keeps-no-past.md) | The list of processes of sysinfo keeps no past | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0048](0048-the-process-list-reads-the-machine-through-its-own-system.md) | The list of processes reads the machine through a `System` of its own | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0049](0049-the-number-of-a-process-is-text.md) | The number of a process is text | Superseded by [0083](0083-a-column-can-hold-identifiers.md) | `docs/ARCHITECTURE.md` section 12 |
| [0050](0050-a-row-panel-holds-panels-by-their-place.md) | A row panel holds panels by their place on the grid | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0051](0051-a-row-panel-takes-one-line.md) | A row panel takes one line, and a collapse gives its rows to the other panels | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0052](0052-the-runtime-owns-the-collapse.md) | The runtime owns the collapse, and each snapshot carries it | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0053](0053-a-panel-that-appears-costs-a-set-of-queries.md) | A panel that appears costs a set of queries | Accepted | `docs/ARCHITECTURE.md` section 12 |
| [0054](0054-the-program-binds-enter-and-space.md) | The program binds `Enter` and `Space` | Accepted. [0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md) replaces the rule for the key `Enter` on a panel that states `group_by`. | `docs/ARCHITECTURE.md` section 12 |
| [0055](0055-build-the-package-with-a-nix-flake.md) | Build the package with a Nix flake | Accepted | `CLAUDE.md` section 4.4 |
| [0056](0056-the-check-phase-of-the-package-reads-a-ca-file.md) | The check phase of the package reads a CA file | Accepted | `CLAUDE.md` section 4.4 |
| [0057](0057-license-under-mit-or-apache.md) | License the project under MIT or Apache 2.0 | Accepted | `docs/ARCHITECTURE.md` section 13 item 5 |
| [0058](0058-the-public-interface-holds-ratatui-core.md) | The public interface holds `ratatui-core` | Proposed | `docs/ARCHITECTURE.md` section 13 item 1 |
| [0059](0059-version-1-may-need-no-server.md) | Version 1 may need no server | Proposed | `docs/ARCHITECTURE.md` section 13 item 2 |
| [0060](0060-a-height-that-uncovers-a-panel-asks-every-panel.md) | A height that uncovers a panel asks every panel | Proposed | `docs/ARCHITECTURE.md` section 13 item 4 |
| [0061](0061-a-duration-that-does-not-fit-ends-the-program.md) | A duration that does not fit ends the program | Superseded by [0073](0073-a-duration-that-does-not-fit-returns-an-error.md) | `docs/ARCHITECTURE.md` section 13 item 6 |
| [0062](0062-downsamples-promises-a-step-that-no-code-takes.md) | `SourceDescriptor::downsamples` promises a step that no code takes | Proposed | `docs/ARCHITECTURE.md` section 13 item 7 |
| [0063](0063-a-narrow-top-panel-drops-the-sort-column.md) | A narrow top panel drops the column that gives the order | Proposed | `docs/ARCHITECTURE.md` section 13 item 8 |
| [0064](0064-plain-http-needs-no-ca-file.md) | An address of plain HTTP needs no CA file | Proposed | `docs/ARCHITECTURE.md` section 13 item 9 |
| [0065](0065-no-panel-cuts-a-number.md) | No panel cuts a number | Accepted | new |
| [0066](0066-the-documentation-is-one-mdbook-site.md) | The documentation is one mdBook site, and the workflow `checks` publishes it | Accepted | new |
| [0067](0067-five-other-designs-for-the-site-failed.md) | Five other designs for the documentation site failed | Rejected | new |
| [0068](0068-the-site-shows-one-version.md) | The site shows one version | Proposed | new |
| [0069](0069-a-chart-cuts-its-line-at-each-hole.md) | A chart cuts its line at each hole | Accepted | new |
| [0070](0070-each-panel-draws-inside-the-intersection-of-its-area-and-the-buffer.md) | Each panel draws inside the intersection of its area and the buffer | Accepted | `docs/contributor/open-findings.md` item 2.6 |
| [0071](0071-the-program-draws-only-on-a-terminal.md) | The program draws only on a terminal | Accepted | `docs/contributor/open-findings.md` items 4.7 and 7.2 |
| [0072](0072-the-program-reads-its-command-line-from-left-to-right.md) | The program reads its command line from left to right | Accepted | `docs/contributor/open-findings.md` item 4.6 |
| [0073](0073-a-duration-that-does-not-fit-returns-an-error.md) | A duration that does not fit returns an error | Accepted | [ADR 0061](0061-a-duration-that-does-not-fit-ends-the-program.md), and `docs/contributor/open-findings.md` items 4.1 and 4.3 |
| [0074](0074-validate-checks-the-time-range.md) | `Dashboard::validate` checks the time range | Accepted | `docs/contributor/open-findings.md` item 4.3 |
| [0075](0075-no-path-of-the-library-panics-on-a-time-value.md) | No path of the library panics on a time value | Accepted | `docs/contributor/open-findings.md` items 4.1 and 4.3 |
| [0076](0076-a-key-that-would-pass-the-limit-leaves-the-range-as-it-was.md) | A key that would pass the limit leaves the range as it was | Accepted | `docs/contributor/open-findings.md` item 4.3 |
| [0077](0077-the-text-form-of-an-offset-keeps-a-unit-that-a-person-can-read.md) | The text form of an offset keeps a unit that a person can read | Accepted | new |
| [0078](0078-a-duration-that-saturates-hides-the-mistake.md) | A duration that saturates hides the mistake | Rejected | [ADR 0061](0061-a-duration-that-does-not-fit-ends-the-program.md) |
| [0079](0079-a-key-that-clamps-an-end-changes-the-width.md) | A key that clamps an end changes the width | Rejected | new |
| [0080](0080-a-dashboard-states-a-refresh-above-0-and-a-known-unit.md) | A dashboard states a refresh above 0 and a known unit | Accepted | `docs/contributor/open-findings.md` items 4.4 and 5.3 |
| [0081](0081-the-runtime-returns-an-error-for-a-frame-of-two-lengths.md) | The runtime returns an error for a frame of two lengths | Accepted | `docs/contributor/open-findings.md` item 3.3 |
| [0082](0082-a-filled-chart-draws-each-line-over-every-fill.md) | A filled chart draws each line over every fill | Superseded by [0090](0090-a-filled-chart-draws-no-line-over-the-fill-of-its-last-series.md) | GitHub issue #15 (code review finding 48) |
| [0083](0083-a-column-can-hold-identifiers.md) | A column can hold identifiers | Accepted | [ADR 0049](0049-the-number-of-a-process-is-text.md) |
| [0084](0084-each-column-of-a-table-takes-an-equal-share-of-the-panel.md) | Each column of a table takes an equal share of the panel | Superseded by [0087](0087-a-column-can-take-a-fixed-width-and-the-other-columns-share-the-rest.md) | new |
| [0085](0085-a-panel-can-keep-a-column-of-numbers-at-the-left.md) | A panel can keep a column of numbers at the left | Accepted | new |
| [0086](0086-a-table-rounds-a-number-to-fit-its-column.md) | A table rounds a number to fit its column | Accepted | new |
| [0087](0087-a-column-can-take-a-fixed-width-and-the-other-columns-share-the-rest.md) | A column can take a fixed width, and the other columns share the rest | Accepted | new |
| [0088](0088-the-process-list-names-its-memory-column-memb-and-states-no-unit.md) | The process list names its memory column MemB and states no unit | Superseded by [0097](0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md) | new |
| [0089](0089-the-labels-of-the-axis-of-values-stand-at-the-right.md) | The labels of the axis of values stand at the right | Accepted. [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `value_labels`. | new |
| [0090](0090-a-filled-chart-draws-no-line-over-the-fill-of-its-last-series.md) | A filled chart draws no line over the fill of its last series | Superseded by [0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md) | new |
| [0091](0091-a-held-window-labels-its-time-axis-with-clock-times.md) | A held window labels its time axis with clock times | Accepted. [0137](0137-a-dashboard-can-show-its-clock-times-in-local-time.md) replaces the rule for the clock of a dashboard that states `clock = "local"`. | new |
| [0092](0092-the-status-row-names-a-held-window-by-its-clock-times.md) | The status row names a held window by its clock times | Superseded by [0093](0093-a-person-can-follow-the-clock-behind-the-present.md) | new |
| [0093](0093-a-person-can-follow-the-clock-behind-the-present.md) | A person can follow the clock behind the present | Accepted. [0128](0128-the-key-equals-makes-the-time-range-half-as-wide-as-the-key-plus-does.md) replaces the rule for the key `=`. [0137](0137-a-dashboard-can-show-its-clock-times-in-local-time.md) replaces the rule for the clock of a dashboard that states `clock = "local"`. | new |
| [0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md) | The program draws a frame only when the screen can change | Accepted | new |
| [0095](0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md) | The checks run with the newest release and with the oldest release | Accepted | new |
| [0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md) | A filled chart of several series chooses one series for each cell | Accepted | new |
| [0097](0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md) | A count of bytes uses the IEC scale, and a panel can choose the scale and the short form | Accepted | [ADR 0088](0088-the-process-list-names-its-memory-column-memb-and-states-no-unit.md) |
| [0098](0098-a-target-can-state-an-input-unit.md) | A target can state an input unit | Accepted | new |
| [0099](0099-a-target-can-state-an-input-unit-of-bits.md) | A target can state an input unit of bits | Accepted | [ADR 0098](0098-a-target-can-state-an-input-unit.md) |
| [0100](0100-a-panel-can-show-a-count-of-bytes-in-bits.md) | A panel can show a count of bytes in bits | Accepted | [ADR 0099](0099-a-target-can-state-an-input-unit-of-bits.md) |
| [0101](0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md) | The program shows each frame at once with a synchronized update | Accepted | new |
| [0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) | A chart of one series can colour its cells by their height | Accepted | new |
| [0103](0103-a-temperature-has-the-unit-celsius-and-a-panel-writes-it-as-49c.md) | A temperature has the unit celsius, and a panel writes it as 49°C | Accepted | new |
| [0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md) | The temperature of a core is its own sensor, or the average of the processor sensors | Accepted | new |
| [0105](0105-a-target-can-state-a-name-and-the-runtime-writes-it-on-each-frame.md) | A target can state a name, and the runtime writes it on each frame | Accepted | new |
| [0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) | A grid panel draws one cell of small parts for each value of a label | Accepted. [0132](0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md) replaces the rule for the rows of a grid in column order. | new |
| [0107](0107-a-cell-of-a-grid-does-not-hold-a-whole-panel.md) | A cell of a grid does not hold a whole panel | Rejected | new |
| [0108](0108-a-gradient-can-colour-a-number-by-its-value.md) | A gradient can colour a number by its value | Accepted | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |
| [0109](0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md) | A short chart with a gradient keeps the hot colours | Accepted | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |
| [0110](0110-the-title-of-a-panel-and-the-header-of-a-table-are-bold.md) | The title of a panel and the header of a table are bold | Accepted | new |
| [0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md) | A chart can draw some series below a zero line | Accepted. [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `below`. [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the end of a side of a chart that states the field `max_percentile`. | new |
| [0112](0112-the-title-of-a-panel-can-have-padding-on-each-side.md) | The title of a panel can have padding on each side | Accepted | new |
| [0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md) | A chart puts each point on a grid of time that does not move with the window | Accepted. [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `step`. [0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md) replaces the rule for the small chart of a stat tile and of a grid part. [0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md) replaces the rule for the move of a plot of one row with a gradient. [0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the top of the axis of values of a chart that states the field `max_percentile`. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the width of the column of the value labels. [ADR 0170](0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md) replaces the rule for the grid of time of the charts of a strip panel. | new |
| [0114](0114-a-refresh-follows-a-fixed-clock.md) | A refresh follows a fixed clock | Accepted. [0136](0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md) replaces the rule for the phase of the clock of an interval that is a whole count of seconds. | new |
| [0115](0115-a-bar-gauge-can-draw-thin-bars-in-the-middle-of-its-row.md) | A bar gauge can draw thin bars in the middle of its row | Accepted | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md) |
| [0116](0116-a-panel-title-can-stand-between-square-corners-and-the-built-in-dashboard-uses-round-corners.md) | A panel title can stand between square corners, and the built-in dashboard uses round corners | Accepted | [ADR 0112](0112-the-title-of-a-panel-can-have-padding-on-each-side.md) |
| [0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md) | A chart of one row colours each character by its own value | Accepted | [ADR 0109](0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md) and [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) |
| [0118](0118-a-part-of-a-grid-can-state-its-smallest-width.md) | A part of a grid can state its smallest width | Accepted | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) |
| [0119](0119-the-program-draws-a-title-bar-in-the-first-row.md) | The program draws a title bar in the first row | Accepted. [0137](0137-a-dashboard-can-show-its-clock-times-in-local-time.md) replaces the rule for the clock of a dashboard that states `clock = "local"`. [0147](0147-the-range-of-a-window-that-follows-the-clock-behind-reads-in-the-unit-of-its-width.md) replaces the rule for the text of a range that follows the clock behind. | new |
| [0120](0120-the-process-list-shows-the-user-of-each-process.md) | The process list shows the user of each process | Accepted. [0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md) replaces the rule for the reads of the list of the users. | new |
| [0121](0121-a-part-of-a-grid-can-draw-a-bar-and-the-built-in-panel-cores-is-a-grid.md) | A part of a grid can draw a bar, and the built-in panel cores is a grid | Accepted | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) and [ADR 0115](0115-a-bar-gauge-can-draw-thin-bars-in-the-middle-of-its-row.md) |
| [0122](0122-the-title-bar-shows-the-load-average-and-the-usage-of-the-program-for-a-dashboard-that-reads-this-machine.md) | The title bar shows the load average and the usage of the program for a dashboard that reads this machine | Superseded by [0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md) for the place of the share of the processor and of the memory | [ADR 0119](0119-the-program-draws-a-title-bar-in-the-first-row.md) |
| [0123](0123-a-chart-can-draw-its-line-with-box-drawing-characters.md) | A chart can draw its line with box drawing characters | Accepted. [0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md) replaces the rule for the selection of a marker. [0140](0140-a-chart-can-stack-its-series.md) replaces the rule for the order of the lines of a stacked chart. | new |
| [0124](0124-a-line-can-go-through-the-title-bar-and-it-follows-the-padding-of-the-titles.md) | A line can go through the title bar, and it follows the padding of the titles | Accepted | new |
| [0125](0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md) | A grid panel can draw lines between its cells, a frame, and a box round each cell | Accepted. [0131](0131-a-line-between-two-columns-of-a-grid-stops-after-the-last-row-of-cells.md) replaces the rule for the rows of a line between two columns. | new |
| [0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md) | A chart can draw the ends of its range inside the plot, with no axis | Accepted. [0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md) replaces the rule for the row of the time labels. [0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) replaces rule 2 and the value `"inside with time"`. [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `axis`. [0168](0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md) replaces the rule for the row of the bottom label of a chart that does not diverge and draws the time axis inside the plot. | new |
| [0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md) | The status row shows the footprint of the program, and the title bar keeps the load average | Accepted. [0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md) replaces the rule for the short form. | new |
| [0128](0128-the-key-equals-makes-the-time-range-half-as-wide-as-the-key-plus-does.md) | The key `=` makes the time range half as wide, as the key `+` does | Accepted | new |
| [0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md) | The unit of a number takes the colour of plain text, and a panel can colour it | Accepted. [0134](0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md) replaces the rule for the unit of a gauge on the filled part of the bar. | new |
| [0130](0130-a-picture-stays-under-250-kilobytes.md) | A picture stays under 250 kilobytes | Accepted | `CLAUDE.md` section 6 |
| [0131](0131-a-line-between-two-columns-of-a-grid-stops-after-the-last-row-of-cells.md) | A line between two columns of a grid stops after the last row of cells | Accepted | [ADR 0125](0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md) |
| [0132](0132-a-grid-in-column-order-balances-its-columns-and-the-bars-of-the-built-in-panel-cores-can-leave.md) | A grid in column order balances its columns, and the bars of the built-in panel cores can leave | Accepted. [0146](0146-a-bar-of-a-grid-that-is-too-thin-leaves-the-cell.md) replaces the rule for the bar that shrinks to a thin bar. | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) and [ADR 0118](0118-a-part-of-a-grid-can-state-its-smallest-width.md) |
| [0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md) | The footprint of the program takes a short form on a narrow terminal | Accepted. [0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md) replaces the rule for the text before the footprint. | new |
| [0134](0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md) | The number of a gauge is dark where it stands on the filled part of the bar | Accepted. [0145](0145-the-text-on-a-gauge-bar-is-dark-or-light-by-the-colour-of-the-bar.md) replaces the rule for the colour of the number on the filled part of the bar. | new |
| [0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md) | The process list asks the operating system for the name of a system user | Accepted | new |
| [0136](0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md) | A refresh of a whole count of seconds starts on the whole second | Accepted | new |
| [0137](0137-a-dashboard-can-show-its-clock-times-in-local-time.md) | A dashboard can show its clock times in local time | Accepted | new |
| [0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md) | The dashboard file can state the marker of a chart | Accepted. [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `marker`. | new |
| [0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md) | A key shows the selected panel on the whole screen | Accepted. [0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md) replaces the rule for the keys that stop the program and the rule for the list of the keys of the full screen. | new |
| [0140](0140-a-chart-can-stack-its-series.md) | A chart can stack its series | Accepted. [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `stack_series`. [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the top of a stack that states the field `max_percentile`. | new |
| [0141](0141-testdata-gives-the-share-of-user-code-and-of-system-code-and-sysinfo-waits-for-a-decision.md) | Testdata gives the share of user code and of system code, and sysinfo waits for a decision | Superseded by [0150](0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md) | new |
| [0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md) | A chart can write its time labels in the line of the axis of time | Accepted. [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `time_labels`. [0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) replaces rules 1, 2, and 3. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the label column of a chart with the time labels in the line. | new |
| [0143](0143-a-short-plot-writes-the-ends-of-its-value-axis.md) | A short plot writes the ends of its value axis | Accepted. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the width of the column of labels. | new |
| [0144](0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md) | The data sources give the categories of the memory for each system | Accepted. [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md) replaces the rule for the cache of macOS and the rule for the swap traffic of macOS. | new |
| [0145](0145-the-text-on-a-gauge-bar-is-dark-or-light-by-the-colour-of-the-bar.md) | The text on a gauge bar is dark or light by the colour of the bar | Accepted | new |
| [0146](0146-a-bar-of-a-grid-that-is-too-thin-leaves-the-cell.md) | A bar of a grid that is too thin leaves the cell | Accepted | new |
| [0147](0147-the-range-of-a-window-that-follows-the-clock-behind-reads-in-the-unit-of-its-width.md) | The range of a window that follows the clock behind reads in the unit of its width | Accepted | new |
| [0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md) | A module of the data source sysinfo reads the memory statistics of macOS with unsafe code | Accepted. [ADR 0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md) replaces the rule that only macOS gives the three parts of the memory in use. | The owner of the project answered "Own module with unsafe" on 2026-12-03. |
| [0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) | A panel of the kind strip draws several charts in one border, with one column for each value axis | Accepted. [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md) replaces the rule for the short forms of the header. [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the fields of one chart. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the label column. [ADR 0170](0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md) replaces the rule for the grid of time of the charts. | new |
| [0150](0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md) | The data source sysinfo reads the user share and the system share of the processor | Accepted. [ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md) replaces the rule for the legend of the panel `user+system`. | The owner of the project answered "/proc/stat now, macOS as memory" and "Replace `cpu now`" on 2026-12-03. |
| [0151](0151-the-program-restores-the-terminal-when-a-signal-stops-it.md) | The program restores the terminal when a signal stops it | Accepted | new |
| [0152](0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md) | The built-in dashboard shows the memory in a strip panel | Accepted. [ADR 0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md) replaces the rule for the charts of the panel `memory`. | new |
| [0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md) | The built-in memory panel splits the memory in use, and it drops the swap traffic | Accepted | The owner of the project answered "Drop it, split ram on macOS" on 2026-12-03. |
| [0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md) | A header of a strip chart that drops its names shows the title and the total | Accepted. [ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md) replaces the rule for the forms with the names of the series. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the width of the total. | The owner of the project answered "Title and the total" on 2026-12-03. |
| [0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md) | A small chart draws the whole window across its width | Accepted. [ADR 0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md) replaces the rule for the move of the small chart. | new |
| [0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md) | A dialog asks the person to confirm before the program stops | Accepted | new |
| [0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) | The top of a value axis can follow a percentile of the data | Accepted. [ADR 0167](0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md) replaces the rule for the top of a chart with state. | new |
| [0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md) | A chart that colours each cell by its value moves by whole cells | Accepted | new |
| [0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md) | A chart can write its legend in the top border of its panel | Accepted. [ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md) replaces the rule for the forms of the legend and the fact of a terminal of 97 columns. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the width of a value. [ADR 0173](0173-a-panel-can-write-its-legend-values-as-whole-numbers-of-at-most-three-digits.md) replaces the rule for the format of a legend value in a panel that states `legend_decimals`. | The owner of the project wrote "these two need a legend" on 2026-12-07. |
| [0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md) | The data source sysinfo can state how long it keeps its history | Accepted | The owner of the project wrote "add a history duration field to the sysinfo source" on 2026-12-07. |
| [0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) | The label column of a chart takes a width that is planned ahead | Accepted. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the values of a legend and of a strip header in the list of the places that do not follow the principle yet. | The owner of the project wrote "I feel like we need to always plan ahead and specify a fixed width for numbers" and "yes, rework the label column with fixed widths" on 2026-12-08. |
| [0162](0162-the-panel-memory-of-the-built-in-dashboard-writes-its-time-labels-in-the-line.md) | The panel memory of the built-in dashboard writes its time labels in the line | Accepted | new |
| [0163](0163-the-time-column-of-the-table-of-the-built-in-dashboard-keeps-8-cells.md) | The time column of the table of the built-in dashboard keeps 8 cells | Accepted | new |
| [0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) | The field axis sets the value axis alone, and the field time_labels sets the time axis | Accepted. [0168](0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md) replaces the rule for the texts of the field `time_labels`. | new |
| [0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md) | A series can state shorter forms of its legend name | Accepted. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the width of a value in the choice of a form. | The owner of the project wrote "we can do abbreviations of the words (again this should be a generic feature)" on 2026-12-08. |
| [0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) | The values of a legend and of a strip header take a width that is planned ahead | Accepted | The owner of the project wrote "we need to fix widths of the numbers to avoid the jank" on 2026-12-08. |
| [0167](0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md) | The end of an axis that follows a percentile grows at once and shrinks late | Accepted | The owner of the project answered "5b for max_percentile only" on 2026-12-08. |
| [0168](0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md) | The time axis can stand inside the plot, on the zero line of a diverging chart | Accepted | The owner of the project wrote "network needs to have an x axis with labels in line with the axis - I want the labels to occlude the plot at that point (like inside y-axis labels) (this should be an opt-in option)" on 2026-12-08. |
| [0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md) | A chart can show one group of series at a time, and the person chooses it | Accepted | The owner of the project wrote "implement a generic feature where charts can show a list of series at one time" on 2026-12-08. |
| [0170](0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md) | The charts of a strip panel move on one grid of time | Accepted | The owner of the project wrote "ram and swap were not aligned, seems like they update at an offset" on 2026-12-08. |
| [0172](0172-a-moment-of-the-data-source-sysinfo-that-holds-several-samples-gives-the-largest-of-them.md) | A moment of the data source sysinfo that holds several samples gives the largest of them | Accepted | The owner of the project asked "where's all the data?" on 2026-12-08. |
| [0173](0173-a-panel-can-write-its-legend-values-as-whole-numbers-of-at-most-three-digits.md) | A panel can write its legend values as whole numbers of at most three digits | Accepted | The owner of the project wrote "round the network in and out to whole number, three sig figs, so the number is max 3 characters wide" on 2026-12-08. |
