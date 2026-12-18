# ADR 0120: The process list shows the user of each process

| field | value |
|---|---|
| Status | Accepted. [ADR 0197](0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md) states that the column takes the effective user on each system. [ADR 0135](0135-the-process-list-asks-the-operating-system-for-the-name-of-a-system-user.md) replaces the rule for the reads of the list of the users. [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md) replaces the rule for the order of a top panel by a column of text. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `FieldConfig::flex` in `crates/thunderbox-core/src/frame.rs`, `plan_weighted` and `weight_of` in `crates/thunderbox-widgets/src/table.rs`, `user_text`, `read_users`, `UserNames`, `ProcessSampler::with_users`, and `ProcessSampler::frame` in `crates/thunderbox-source-sysinfo/src/process.rs`, `PROCESS_TABLE` and `TestData::processes` in `crates/thunderbox-source-testdata/src/lib.rs`, the comment before the panel `processes` in `crates/thunderbox/src/default.toml` |
| Tests | `a_known_identifier_gives_the_name_of_its_user`, `an_unknown_identifier_gives_the_identifier_as_a_number`, `a_process_with_no_identifier_gives_an_empty_text`, `the_list_of_the_users_is_read_one_time_for_many_samples`, `the_list_of_the_users_is_read_again_for_an_identifier_that_it_does_not_know`, `a_read_that_names_a_new_user_gives_the_name_at_once`, `an_identifier_that_a_read_did_not_name_causes_no_read_at_the_next_samples`, `a_sampler_reads_the_list_of_the_users_one_time_for_many_samples`, `the_frame_holds_the_five_columns_in_order_with_their_widths`, `the_column_user_is_text_and_no_identifier_rule_reaches_it`, and `the_column_user_holds_the_text_that_the_rule_gives_for_each_process` in `crates/thunderbox-source-sysinfo/src/process.rs`, `processes_returns_the_columns_of_the_sysinfo_list` and `processes_gives_each_row_a_user_from_its_fixed_list` in `crates/thunderbox-source-testdata/src/lib.rs`, `the_weights_of_two_columns_give_three_to_one_in_a_room_that_divides_evenly`, `the_weights_of_two_columns_give_the_nearest_whole_cells_in_a_room_that_does_not_divide`, `a_fixed_column_ignores_its_weight`, `a_column_with_no_weight_gives_the_widths_of_a_table_that_states_no_weight`, and `a_weight_of_0_counts_as_the_weight_1` in `crates/thunderbox-widgets/src/table.rs`, `the_panel_shares_the_free_room_among_the_columns_in_the_ratio_of_their_weights` in `crates/thunderbox-widgets/src/top.rs`, `the_panel_of_the_processes_gives_name_about_three_times_the_width_of_user` in `crates/thunderbox/tests/default_dashboard.rs`, `the_panel_draws_the_column_user_in_8_cells_and_cuts_a_longer_name` and `the_panel_returns_an_error_for_a_sort_column_that_holds_text` in `crates/thunderbox-widgets/src/top.rs`, which ADR 0188 replaced with `a_sort_column_that_holds_text_puts_the_text_from_a_to_z`, `a_top_panel_gives_the_columns_of_the_process_list_the_widths_that_the_data_source_states` in `crates/thunderbox-dashboard/tests/panels.rs`, and `the_panel_of_the_processes_shows_its_five_columns_on_a_terminal_of_110_by_32_cells` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0083](0083-a-column-can-hold-identifiers.md), [ADR 0087](0087-a-column-can-take-a-fixed-width-and-the-other-columns-share-the-rest.md) |

## Context

The user wrote these words: `the processes table should also show user`.

The first order of the columns put `user` before `name`. The user then asked
for a change: `can we put the user after the name - and give name most of the
flex`. The project changed the order at that request, so `name` now comes
before `user`.

The user then wrote one more sentence: `yeah user should still flex, just not
as much as name`. The first design gave `user` a fixed width of 8 cells. The
user asked for a column that flexes, so the project rejected that design.

The query `processes` of the data sources sysinfo and testdata returned the
columns `pid`, `name`, `cpu`, and `MemB`. A person who reads the list could not
see which user owns a process.

The crate `sysinfo` in version 0.38.4 holds the type `Users`, and a process
gives the number of its user with `Process::user_id`. The refresh of the
processes reads that number only when the code asks for it with
`ProcessRefreshKind::with_user`. The function that reads the list of the users
is `get_users` in `src/unix/users.rs`. It walks the user database of the
machine. It leaves out an account whose shell ends with `/false` or `/uucico`.
It also leaves out an account whose number is 65536 or more. macOS and Linux
share that function.

## Decision

The project makes these rules:

1. The frame of the query `processes` holds a new column `user` after `name` and
   before `cpu`. The columns are `pid`, `name`, `user`, `cpu`, and `MemB`. The
   column `user` holds text, and it holds the name of the user who owns the
   process. It is not an identifier, and it is not a series.
2. The function `user_text` holds the rule for the name. It reads nothing from
   the machine. It takes the number of the user of the process and a table from
   numbers to names:
   - It returns the name when the table holds the number.
   - It returns the number as text when the table does not hold it.
   - It returns an empty text when the process has no number.
3. The type `UserNames` holds the table, and it decides when to read the list of
   the users:
   - It reads the list at the first sample of the processes.
   - It reads the list again when a process holds a new number. A new number is
     a number that the table does not hold, and that no earlier read left
     without a name.
   - It never reads the list again for a number that an earlier read left
     without a name. The machine lists no name for some accounts, so such a
     process shows its number at each sample. A read at each sample would
     return no new name.
4. The columns `name` and `user` state no width, and they state a weight in the
   new field `FieldConfig::flex`. The column `name` has the weight 3, and the
   column `user` has the weight 1. The columns `pid`, `cpu`, and `MemB` keep
   their fixed widths. A table panel and a top panel give the free room to the
   flex columns in the ratio of their weights. The column `name` therefore
   takes three quarters, and the column `user` takes one quarter. A column that states no weight has the weight
   1, so a table with no weight draws as it did. A fixed column ignores its
   weight, and a weight of 0 counts as the weight 1. A top panel cuts a name
   that does not fit, as it cuts every text, and it ends the cut text with a
   full stop.
5. The data source testdata returns the same five columns. Each of the 12 rows
   holds an invented name from the fixed list `root`, `daemon`, `build`, `web`,
   and `guest`. A picture of the scene `app` therefore shows no name of a person
   or of the machine that recorded it.
6. A top panel never puts the rows in order by a column of text. A panel that
   states `sort = "user"` shows the text `No column of numbers shows the header
   "user".` in place of the rows. A panel that states no `sort` field takes the
   column `cpu`, as before.
7. The built-in dashboard needs no change. The panel `processes` holds 14 of 24
   columns of the grid. At 110 by 32 cells the panel draws all five columns,
   and the columns `cpu` and `MemB` stay at the right.

## Consequences

- The first sample of the processes costs one more read of the user database.
  A later sample costs no read, unless a process holds a new number that the
  database does not name.
- A process of an account that `sysinfo` leaves out shows a number in place of
  a name on macOS. The measurement below gives the share on one machine.
- A later change to the column `user` must keep `user_text` free of reads of the
  machine, so that a test calls it with plain values.
- A dashboard file needs no change. A panel names a column by its header, and
  no panel names a column by its position.
- The picture of the scene `app` changes. The commit of this record records no
  picture, because other changes in work alter the same scene. One later commit
  records it.

## Measurements

The command for each measurement is `cargo test --release -p
thunderbox-source-sysinfo bench_sample -- --ignored --nocapture`. The test is a
temporary test that the commit does not hold. It calls `sample_if_due` one time
for the first sample and 30 times for the others. The gap is 0. The machine ran
macOS with about 810 to 840 processes. The three runs of each build gave
these medians of the 30 later samples, and these times for the first sample:

| build | median of a later sample | first sample |
|---|---|---|
| before this record | 12.4 ms, 11.3 ms, 11.1 ms | 11.2 ms, 11.9 ms, 10.6 ms |
| after this record | 10.2 ms, 11.2 ms, 10.9 ms | 24.5 ms, 22.9 ms, 23.3 ms |

A later sample costs the same as before. The first sample costs about 12 ms
more, which is the one read of the list of the users.

The same test counted the rows whose `user` was a number or empty: 179 of 811,
180 of 813, and 179 of 811. About 22 of each 100 processes of that machine
belong to an account that `sysinfo` leaves out.

## Designs that the project rejected

- **The number of the user alone.** The frame would hold the number as the
  column `user`. A person reads names, and a number such as `501` says nothing
  to a reader.
- **A read of the users at each sample.** The code would call `read_users` in
  each call of `sample_if_due`. The read walks the user database of the
  machine, and the first sample above shows its cost of about 12 ms. The test
  `the_list_of_the_users_is_read_one_time_for_many_samples` holds the rule.
- **A fixed width of 8 cells for the column `user`.** The first form of the rule
  gave `user` this width, so that `name` was the one column that takes the rest.
  A panel then cut each name of more than 8 cells, even in a wide panel. The
  user asked for a column that flexes, so the project rejected this design. The
  width of a flex column depends on the width of the panel and on the weights,
  and never on the text of a cell. The columns `cpu` and `MemB` therefore keep
  their cells at each refresh, as ADR 0087 asks.
- **A read of the list at each sample for a number that the list leaves out.**
  The first form of the rule read the list again for each number that the
  table did not hold. On macOS about 22 of each 100 processes hold such a
  number, so that form read the list at each sample. The type `UserNames` now
  remembers the numbers that a read left without a name. The test
  `an_identifier_that_a_read_did_not_name_causes_no_read_at_the_next_samples`
  holds this rule.
