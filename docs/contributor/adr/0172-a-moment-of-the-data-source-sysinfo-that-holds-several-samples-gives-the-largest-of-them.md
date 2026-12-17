# ADR 0172: A moment of the data source sysinfo that holds several samples gives the largest of them

| field | value |
|---|---|
| Status | Accepted. [ADR 0192](0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md) replaces the rule for a series of a stack group, which gives the first sample of the moment. |
| Recorded | 2026-12-08 |
| Source | The owner of the project ran the built-in dashboard and asked "where's all the data?" on 2026-12-08. The owner later wrote "it magically appeared after some time". |
| Code | `values_at` in `crates/thunderbox-source-sysinfo/src/lib.rs` |
| Tests | `two_samples_at_one_moment_keep_each_later_value_of_the_answer`, `a_moment_with_two_samples_gives_the_larger_sample`, `a_hole_at_a_moment_with_two_samples_never_wins_over_a_number`, `a_sample_at_a_moment_that_the_answer_does_not_hold_stops_no_later_value`, `a_signal_with_two_samples_at_its_first_moment_answers_each_later_sample`, and `a_number_that_is_not_a_number_becomes_a_hole_of_the_answer` in `crates/thunderbox-source-sysinfo/src/lib.rs` |
| Related | [ADR 0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md), [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md) |

## Context

The owner ran the built-in dashboard with a refresh of 1 second. Two pictures
of the terminal showed the fault.

The first picture showed the screen 40 seconds after the start of the program:

- The panels `user+system` and `network` drew each sample since the start.
- The panel `cpu` drew one dot, and it drew nothing after that dot.
- The charts `ram` and `swap` of the panel `memory` each drew one dot. The
  header of the chart `swap` still showed a value.
- The table `the most recent rows for each core` showed five rows, and each
  cell held `—`.
- Each chart of the load in the panel `core charts` drew one dot.
- The grid `cores` showed a value for each core.

The second picture showed the screen 137 seconds after the start. Each panel
drew the whole window. That window also held the part that the first picture
left empty. The store adds samples and never changes them, so the samples of
that part were in the store at the time of the first picture.

A reader measured the cause on the code of `main` at `598e76f`. The section
"Measurements" gives each measurement.

1. The built-in dashboard asks for `cpu`, `cpu.cores`, the memory, and
   `temperature.cores` in one set of queries. Each query of a set carries the
   same present moment. The first query that reaches the data source takes
   the sample of the set.
2. The first query of `temperature.cores` starts the reads of the sensors. It
   also takes a sample at once, so that its answer holds a point. That sample
   carries the moment of the sample of the set. Point 6 of the context of ADR
   0160 states this rule. Commit `d843def` brought it on 2026-11-30.
3. That second sample writes each series again. A series that needs time
   between two samples is the exception. The series `cpu`, each series of a
   core, the four parts of the memory, and `swap.bytes` then hold two samples
   at the first moment. The series `cpu.user`, `cpu.system`, the series of the
   network, and the series of the temperature hold one sample at that moment.
4. The store keeps both samples. ADR 0160 states that rule, and the test
   `a_sample_at_the_moment_of_the_newest_sample_drops_no_sample` holds it.
5. `values_at` builds each column of an answer. The function read the samples
   of a series one time, in the order of time, with `next_if`. This record
   calls that pass the walk. The walk took a sample only when the moment of
   that sample was equal to the moment of the row. The first row took the
   first of the two samples. The second of the two samples then stood at the
   head of the walk, and no later row had its moment. The walk stopped there,
   and each later row held a hole.
6. Commit `b7d410d` brought `values_at` on 2026-12-08, as a part of ADR 0169.
   Before that commit, the time column took each sample of the first series,
   so the first moment stood in two rows. Each panel drew each sample.
7. The panels drew the answers that they got. A chart drew the first value as
   one dot. A table wrote `—` for each hole. A grid and the header of a strip
   chart showed the newest number, and that number was the first sample.
8. The window holds 2 minutes. About 2 minutes after the start, the first
   moment leaves the window. The walk then meets no moment with two samples,
   and each sample of the window appears at once. The owner saw this change.

The first hypothesis of this work named the jitter of a moment. Jitter is a
small distance between the moment of a sample and the planned moment of
its refresh. The hypothesis stated that a panel needs its points on its grid of
time. Measurement 1 refutes that hypothesis. The samples of
`cpu.user` and of the network carried moments that were not whole seconds, and
their panels drew each of them. The fault depends on the count of the samples
at one moment. It does not depend on the moment itself.

## Decision

`values_at` in `crates/thunderbox-source-sysinfo/src/lib.rs` builds each column
of an answer of the data source sysinfo. It applies these rules:

1. The answer holds one row for each moment. The function `moments_of` holds
   this rule of ADR 0169, and the rule stays.
2. A moment that holds several samples of a series gives the largest of them.
   A step of the grid of time keeps the largest of its samples (decision 4 of
   ADR 0113). A moment applies the same rule.
3. A hole never wins over a number. A moment that holds holes alone stays a
   hole.
4. The walk passes each sample at or before the moment of the row. No sample
   can stop the walk, so each later row keeps its value.
5. A sample at a moment that the time column does not hold gives no value. The
   time column holds each moment of each series, so this case does not occur
   today. Rule 4 still passes such a sample.

The store keeps both samples at one moment, as ADR 0160 states. The first query
of `temperature.cores` still takes a sample at once. Each other rule of ADR
0113, ADR 0160, and ADR 0169 holds.

## Consequences

- Each panel of the built-in dashboard draws each sample from the first set of
  queries.
- The first moment of a series with two samples shows the larger of the two.
  Both samples are reads of the machine at that moment of the clock.
- A data source that gives a panel two rows at one moment needs no new rule of
  the panel. The panels drew the answers of `43dc07c`, which held two rows at
  one moment, and they drew each sample (measurement 3).
- The walk reads each sample one time, as it did before.
- A later change that builds one answer from several series keeps rule 4. A
  walk that waits for an exact moment stops at the first sample that it does
  not expect. The test
  `a_sample_at_a_moment_that_the_answer_does_not_hold_stops_no_later_value`
  fails on such a walk.
- The test `a_signal_with_two_samples_at_its_first_moment_answers_each_later_sample`
  drives the store and the query of the data source with made-up samples. The
  store is private to the crate. A test of the runtime and of the view
  therefore cannot put made-up samples into the store. The runtime and the
  view had no fault.

## Measurements

Measurements 1 to 4 used two temporary tests that this change does not hold.
Those tests read this machine. This record therefore gives the structure of
each answer, and no value.

1. **The whole path at `598e76f`.** A test built the runtime over the built-in
   dashboard and a real data source sysinfo. It gave the panels an area of 147
   by 36 cells. It ran one set of queries each second for 15 seconds, and it
   drew the view into a buffer.
   - The answers of `cpu`, `cpu.cores`, `memory.apps`, `memory.wired`,
     `memory.compressed`, `memory.cache`, and `swap.bytes` each held 16 rows.
     Each column held a number in the first row and a hole in each of the 15
     later rows.
   - The answers of `cpu.user`, `cpu.system`, `network.rx`, `network.tx`,
     `network.rx.interfaces`, `network.tx.interfaces`, and
     `temperature.cores` held a number in each row.
   - The moments of the rows were not whole seconds.
   - Each panel of the buffer showed the fault of the first picture of the
     owner.
2. **The store at `598e76f`.** A test asked for `cpu` and then for
   `temperature.cores` at one moment. It then asked for the same pair at two
   later moments. Three runs gave the same structure:
   - `cpu`, `cpu.core.0`, `memory.apps`, and `swap.bytes` held two samples at
     the first moment and one sample at each later moment;
   - `cpu.user` and `temperature.core.0` held one sample at each moment.
3. **The whole path at `43dc07c`, the commit before `b7d410d`.** The test of
   measurement 1 ran for 6 seconds, which gave 7 sets of queries. The answer
   of `cpu` held 8 rows, because the first moment stood in two rows. The
   answer of `temperature.cores` held 7 rows. Each column held a number in each
   row, and each panel drew each sample.
4. **The whole path after this change.** The test of measurement 1 ran for 8
   seconds, which gave 9 sets of queries. Each answer held 9 rows, one for each
   moment, and each column held a number in each row.
5. **The new tests on the code of `598e76f`.** Five of the six tests of the
   field "Tests" failed. The test of the hole for a number that is not a number
   passed, because it holds an older rule.
   - `two_samples_at_one_moment_keep_each_later_value_of_the_answer` got
     `[Some(5.0), None, None]`.
   - `a_signal_with_two_samples_at_its_first_moment_answers_each_later_sample`
     got `[[Some(40.0), None, None, None, None]]` for `cpu`.
   - `a_moment_with_two_samples_gives_the_larger_sample` got `[Some(5.0)]`.
   - `a_hole_at_a_moment_with_two_samples_never_wins_over_a_number` got
     `[None]`.
   - `a_sample_at_a_moment_that_the_answer_does_not_hold_stops_no_later_value`
     got `[None, None]`.

The check of section 4.3 of `CLAUDE.md` took each rule out of `values_at` in
turn. Each run was `cargo test --no-fail-fast` over the whole workspace.

| change to the code | tests that failed |
|---|---|
| The walk passes only the samples at the moment of the row (rule 4). | `a_sample_at_a_moment_that_the_answer_does_not_hold_stops_no_later_value` |
| A moment takes its last sample (rule 2). | `a_moment_with_two_samples_gives_the_larger_sample` |
| A moment takes its first sample (rule 2). | `a_moment_with_two_samples_gives_the_larger_sample` |
| A hole takes part in the largest (rule 3). | `a_hole_at_a_moment_with_two_samples_never_wins_over_a_number` and `a_number_that_is_not_a_number_becomes_a_hole_of_the_answer` |
| The walk of `598e76f` returns. | the five tests of measurement 5 |

## Designs that the project rejected

- **Each sample of an answer on the grid of time.** The first hypothesis of this
  work led to this design. It assumed that a panel needs its points on its
  grid of time. Measurement 1 refutes that assumption. The design would also
  change no row of the faulty answers, because the fault came from two samples
  at one moment.
- **One sample for each moment in the store.** `History::push` would replace
  the newest sample when a new sample carries the same moment. ADR 0160 keeps
  both samples, and the test
  `a_sample_at_the_moment_of_the_newest_sample_drops_no_sample` fails on this
  design. A walk that waits for an exact moment would also stay in
  `values_at`.
- **No second sample for the first query of `temperature.cores`.** The query
  would read the sensors alone at the moment of the last sample. This design
  removes one cause of two samples at one moment, and it leaves the walk as it
  was. A program that embeds the crate can pass one moment to two queries that
  stand more than 250 milliseconds apart, and ADR 0160 permits that. The walk
  would then stop again. The design is also not necessary after this record.
- **One row for each sample, as before `b7d410d`.** The time column took the
  moments of the first series. An interface that starts after the first
  interface then holds moments that the first series does not hold. Decision
  12 of ADR 0169 needs each moment of each interface, so ADR 0169 replaced
  this form. A table would also show two rows with the same time.
- **The first sample, or the last sample, of a moment.** Either rule stops the
  fault. The largest sample is the rule that a step of the grid already
  applies. A moment of an answer that holds each sample and a step of an
  answer that the data source reduces therefore apply one rule.
- **A rule in each panel for two rows at one moment.** No panel had a fault.
  The panels drew the answers of `43dc07c`, which held two rows at one moment
  (measurement 3).
