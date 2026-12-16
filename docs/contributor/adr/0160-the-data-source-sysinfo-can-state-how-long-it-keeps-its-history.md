# ADR 0160: The data source sysinfo can state how long it keeps its history

| field | value |
|---|---|
| Status | Accepted. [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md) replaces the rule for the distance between two samples, for a store that takes its samples on a clock. [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md) replaces the rule for the buffer of a series. |
| Recorded | 2026-12-07 |
| Source | The owner of the project wrote "add a history duration field to the sysinfo source" on 2026-12-07. |
| Code | `History`, `History::with_duration`, `History::push`, `DEFAULT_HISTORY_MS`, `MIN_HISTORY_MS`, and `MAX_HISTORY_MS` in `crates/thunderbox-source-sysinfo/src/history.rs`; `SysinfoSource::from_declaration`, `history_ms`, `HISTORY`, and `HISTORY_RANGE` in `crates/thunderbox-source-sysinfo/src/lib.rs`; the comment above `[source.machine]` in `crates/thunderbox/src/default.toml` |
| Tests | `a_new_store_keeps_one_hour_of_samples`, `a_stated_duration_keeps_each_younger_sample_and_drops_each_older_one`, `a_sample_after_a_gap_longer_than_the_history_drops_each_older_sample`, `a_sample_from_before_the_newest_sample_drops_each_later_sample`, `a_sample_at_the_moment_of_the_newest_sample_drops_no_sample`, `a_fast_sampler_meets_the_limit_of_count`, `a_sampler_at_the_shortest_gap_fills_the_limit_of_count_exactly`, `a_full_series_does_not_grow_its_buffer_past_the_limit_of_count`, and `a_series_allocates_nothing_before_its_first_sample` in `crates/thunderbox-source-sysinfo/src/history.rs`; `sample_does_not_panic_for_moments_at_the_limits_of_the_number` in `crates/thunderbox-source-sysinfo/src/sample.rs`; `a_declaration_with_no_option_keeps_one_hour_of_history`, `a_new_data_source_keeps_one_hour_of_history`, `a_declaration_gives_the_store_the_history_that_it_states`, `the_option_history_accepts_each_end_of_its_range`, `the_option_history_returns_an_error_for_a_duration_below_one_minute`, `the_option_history_returns_an_error_for_a_duration_above_24_hours`, `the_option_history_returns_an_error_for_a_text_that_is_not_a_duration`, `the_option_history_returns_an_error_for_a_value_that_is_not_a_text`, and `a_declaration_with_another_option_returns_an_error` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `build_gives_a_sysinfo_source_the_history_that_its_declaration_states` and `the_dashboard_inside_the_program_states_no_history` in `crates/thunderbox/src/sources.rs`. ADR 0187 renamed `a_full_series_does_not_grow_its_buffer_past_the_limit_of_count` to `a_full_series_does_not_grow_its_blocks_past_the_limit_of_count`, and it replaced `the_dashboard_inside_the_program_states_no_history` with `the_dashboard_inside_the_program_keeps_24_hours_of_history`. |
| Related | [ADR 0010](0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md), [ADR 0038](0038-a-sysinfo-sample-carries-the-moment-of-the-machine.md), [ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0137](0137-a-dashboard-can-show-its-clock-times-in-local-time.md) |

## Context

The owner of the project asked where the data source sysinfo keeps the history
of the machine, and whether an environment variable sets its size. The answer
was a constant. The owner then wrote these words: "add a history duration field
to the sysinfo source".

A reader measured these facts on `main` at `26f0004`:

1. `History` in `crates/thunderbox-source-sysinfo/src/history.rs` keeps one
   `VecDeque<(Timestamp, f64)>` for each series. The constant `CAPACITY = 4096`
   limited each series. A full series dropped its oldest sample for each new
   sample. No record of this folder stated that constant.
2. The data source takes a sample when a query asks for one. It takes no
   sample within 250 ms of the sample before (`MIN_SAMPLE_GAP` in `lib.rs`).
   The distance between two samples is therefore the field `refresh` of the
   dashboard, or 250 ms when the refresh is faster.
3. A count of samples therefore kept a different time at each refresh. The
   4096 samples held 17 minutes at a refresh of 250 ms, 68 minutes at a refresh
   of 1 second, and 11.4 hours at a refresh of 10 seconds.
4. `SysinfoSource::from_declaration` returned an error for the first option of
   a declaration. A dashboard file could not change the history.
5. The program reads its configuration from the dashboard file. It reads no
   part of that configuration from an environment variable. It reads `TZ` for
   the zone of the machine (ADR 0137). The client of the data source
   prometheus reads `SSL_CERT_FILE` for a file of CA certificates.
6. The first query of `temperature.cores` sets `last_sample` to `None`, so that
   query can take a sample within 250 ms of the sample before. A caller can
   also pass any moment in `QueryRequest::now`.

## Decision

1. A declaration of the kind `sysinfo` accepts the option `history`. The value
   is a duration in the form of the other durations of a dashboard file, for
   example `"30m"` or `"4h"`. `thunderbox_core::parse_duration_ms` reads it, as
   it reads the field `refresh` and the time range.
2. The default is `"1h"`. A declaration that states no `history` keeps one hour
   of samples.
3. `History` applies two rules to each series:
   - **The rule of time.** A series keeps each sample whose age is from 0 to
     the history, and it drops each other sample. The age of a sample is the
     moment of the newest sample less the moment of that sample. The newest
     sample is the sample that arrived last. A sample has an age below 0 when
     it is later than the newest sample. That case occurs after the clock of
     the machine moves to an earlier time. The limit does not depend on the
     refresh interval.
   - **The rule of count.** A series holds the history divided by
     `MIN_SAMPLE_GAP`, plus one, samples or fewer. A series that holds that
     count drops its oldest sample before it takes a new one. A history of
     1 hour holds 14,401 samples or fewer, and a history of 24 hours holds
     345,601 samples or fewer.
4. The accepted range is from `"1m"` to `"24h"`, and it holds both of its ends.
   Each of these values returns an error when the dashboard loads, in the
   order of the checks of the code:
   - a value that is not a text;
   - a text that is not a duration;
   - a duration outside the range.

   Each error names the option, the value, and the range, in the form of the
   other errors of an option:

   ```
   The dashboard is not correct. the option history of a sysinfo source holds "25h", and the value must be a duration from 1m to 24h
   ```

   A text that is not a duration adds the reason of `parse_duration_ms`, for
   example `The text does not start with a whole number.`
5. Any other option of a `sysinfo` declaration still returns an error. The text
   now lists the option that the data source takes:
   `a sysinfo source has no option "NAME"; it takes history`.
6. A series still starts at its first sample, with an empty buffer. The buffer
   doubles as it fills. `History::range` does not change, so the rule of
   ADR 0113 for the reduction of a range holds.
7. A time range that is wider than the history draws the part of the range that
   the store holds, as before. The program writes no error and no warning for
   such a range.
8. The built-in dashboard states no `history`, so it keeps the default. A
   comment line above its table `[source.machine]` names the option and its
   default.

### Details that this record decided

The request of the owner did not state these details, so this record decides
them:

1. **A sample whose age equals the history stays.** `History::range` holds both
   ends of a range. With this rule, a sampler at the gap of 250 ms keeps
   exactly `history / 250 ms + 1` samples, which is the limit of count. The
   limit of count therefore drops no sample that the rule of time keeps, for a
   sampler that keeps the gap. The test
   `a_sampler_at_the_shortest_gap_fills_the_limit_of_count_exactly` holds that
   agreement.
2. **The newest sample is the sample that arrives.** The store reads the age
   from the moment of the new sample. It first drops each sample at the back of
   the series that is later than the new sample. It then drops each sample at
   the front that is older than the history. Each series therefore stays in
   the order of time, and the front holds the oldest sample. A drop reads one
   sample, and not the whole series. The tests
   `a_sample_from_before_the_newest_sample_drops_each_later_sample` and
   `a_sample_after_a_gap_longer_than_the_history_drops_each_older_sample` hold
   the two drops.
3. **The store drops before it adds.** A series then never holds more than the
   limit of count, and its buffer never doubles past that limit. The test
   `a_full_series_does_not_grow_its_buffer_past_the_limit_of_count` holds that
   rule.
4. **The constants live in `history.rs`, and the check of the range lives in
   `lib.rs`.** The store owns the default and the limits. The reader of the
   declaration owns the errors, as the readers of prometheus and testdata do.
5. **The reader of `history` does not return the error `Error::Time` of the
   parser.** The reader of the data source prometheus returns
   `The time value "TEXT" is not correct.` for a duration of the wrong form.
   That text names neither the option nor the range. The reader of `history`
   therefore writes its own text, and it adds the reason of the parser.
6. **The error writes a text in quotes, and any other value in its TOML
   form.** The error writes the text `25h` as `"25h"`, and the number `60` as
   `60`.
7. **The crate gains no new public method.** `SysinfoSource::new()` keeps the
   default. A program that embeds the crate can pass a declaration to the
   public `SysinfoSource::from_declaration`.
8. **The crate `thunderbox-source-sysinfo` names `toml` as a dependency.** The
   function `history_ms` takes a `toml::Value`. The lock file already held
   `toml`, because `thunderbox-core` uses it, so the lock file holds no new
   package.

## Consequences

- The default keeps one hour at each refresh interval. At a refresh of 1 second
  a series held 4,096 samples before this change, which is 68 minutes. It now
  holds 3,601 samples, which is 60 minutes. Its buffer stays at 64 KiB.
- A dashboard that refreshes slower than about once each 0.88 seconds kept more
  than one hour before this change. At a refresh of 10 seconds it kept 11.4
  hours, and it now keeps one hour. Such a dashboard states `history` to keep
  more. Each dashboard of the project that reads sysinfo refreshes each second
  and shows a range of 5 minutes or less.
- A dashboard that refreshes each 250 ms kept 17 minutes before this change,
  and it now keeps one hour. Its buffer for one series grows from 64 KiB to
  256 KiB.
- After the clock of the machine moves to an earlier time, the next sample of
  a series drops each sample that is later than it. The samples that are later
  than the new time of the clock therefore leave the store. A chart then draws
  the samples of each series in the order of time.
- The age counts from the newest sample of the same series. A series that gets
  no new sample keeps its last samples until it gets a new sample, or until the
  program stops. The series `swap` and `swap.bytes` are an example. A sample
  writes them only while the machine has a swap area.
- The error for another option has a new text. Each page that quotes the error
  holds the new text.
- No picture changes. No scene of `scripts/record-demo.py` reads the data
  source sysinfo, because the function `machine_fault` of that script stops
  such a scene. The scene `app` reads `crates/thunderbox/src/default.toml`, and
  it replaces the two lines `[source.machine]` and `kind = "sysinfo"`. The new
  comment stands above those two lines, so the replacement still matches. The
  built-in dashboard shows a range of 2 minutes at a refresh of 1 second, so its
  screen does not change.

### Memory, and the reason for the upper limit

One sample takes 16 bytes. The buffer of a series doubles as it fills, so its
room is the smallest power of 2 that holds the count of samples.

The store holds one series for each signal that a sample writes. A sample
writes each signal except the temperature, and it writes the temperature of
each core after the first query of `temperature.cores`. The built-in dashboard
asks for the temperature. `Sampler::sample`, `record_memory`, `record_cpu`, and
`record_kernel` in `crates/thunderbox-source-sysinfo/src/sample.rs` write these
series:

| series | count on Linux | count on macOS |
|---|---|---|
| `cpu`, `cpu.user`, `cpu.system` | 3 | 3 |
| `cpu.core.N` | one for each core | one for each core |
| `temperature.core.N` | one for each core | one for each core |
| `memory.apps`, `memory.wired`, `memory.compressed` | 3 | 3 |
| `memory.bytes`, `memory.cache`, `memory.free`, `memory` | 4 | 4 |
| `swap.bytes`, `swap`, for a machine with a swap area | 2 | 2 |
| `memory.pressure` | 1 | 0 |
| `swap.in`, `swap.out` | 2 | 2 |
| `network.rx`, `network.tx` | 2 | 2 |
| the total | 17, and two for each core | 16, and two for each core |

On an invented machine with 8 cores and a swap area that runs Linux, the store
therefore holds 33 series. At one sample each second, 24 hours is 86,400
samples of 16 bytes for each series, and one more sample for the far end of
the history. That is 1,382,416 bytes of samples for each series, and
45,619,728 bytes for the 33 series. The buffers hold 2 MiB for each series, so
the store takes 66 MiB.

The same machine with the default of one hour takes 64 KiB for each series, and
about 2.1 MiB for the store. A refresh of 250 ms and a history of 24 hours
fill the limit of count. The store then takes 8 MiB for each series and
264 MiB in all. A history of one week would take 7 times that. The range
therefore stops at 24 hours, which covers one day of the machine.

## Measurements

A test measured the buffer of one series. It pushed one sample at each gap,
until the moment of twice the history. The change put this test at the end of
the module `tests` of `crates/thunderbox-source-sysinfo/src/history.rs`:

```rust
#[test]
fn measure_the_buffer_of_one_series() {
    let size = std::mem::size_of::<(Timestamp, f64)>();
    println!("one sample: {size} bytes");
    for (keep_ms, gap_ms) in [
        (3_600_000, 1_000),
        (3_600_000, 250),
        (86_400_000, 1_000),
        (86_400_000, 250),
    ] {
        let mut history = History::with_duration(keep_ms);
        let mut at = 0;
        while at <= 2 * keep_ms {
            history.push("cpu", at, 1.0);
            at += gap_ms;
        }
        let series = &history.series["cpu"];
        println!(
            "history {keep_ms} ms, gap {gap_ms} ms: {} samples, capacity {}, {} bytes",
            series.len(),
            series.capacity(),
            series.capacity() * size
        );
    }
}
```

This command ran the test from the root of the workspace:

```
nix develop -c cargo test -p thunderbox-source-sysinfo --lib measure_the_buffer_of_one_series -- --nocapture
```

The test wrote these lines:

```
one sample: 16 bytes
history 3600000 ms, gap 1000 ms: 3601 samples, capacity 4096, 65536 bytes
history 3600000 ms, gap 250 ms: 14401 samples, capacity 16384, 262144 bytes
history 86400000 ms, gap 1000 ms: 86401 samples, capacity 131072, 2097152 bytes
history 86400000 ms, gap 250 ms: 345601 samples, capacity 524288, 8388608 bytes
```

The change removed the test after the run. This table holds the same numbers:

| history | gap | samples | capacity | bytes |
|---|---|---|---|---|
| 1 hour | 1 second | 3,601 | 4,096 | 65,536 |
| 1 hour | 250 ms | 14,401 | 16,384 | 262,144 |
| 24 hours | 1 second | 86,401 | 131,072 | 2,097,152 |
| 24 hours | 250 ms | 345,601 | 524,288 | 8,388,608 |

The counts of series in the table of the section "Memory, and the reason for
the upper limit" come from the code of `sample.rs`. No reader counted them on a
machine.

## Designs that the project rejected

- **An environment variable.** The project states its configuration in the
  dashboard file. Each environment variable that the program reads states a
  fact of the machine and not of a dashboard. `TZ` and `SSL_CERT_FILE` are
  examples. A variable would give each sysinfo data source of each dashboard
  the same history. A dashboard file could then not state the history that its
  time range needs.
- **A count of samples.** A count means a different time at each refresh
  interval. The 4096 samples of `CAPACITY` held 17 minutes at 250 ms and 11.4
  hours at 10 seconds. A person who writes a time range states a time, and not
  a count of samples.
- **A duration that the data source converts into a count with the refresh
  interval.** The declaration of a data source does not hold the field
  `refresh`, so the data source cannot read it. The key `r` also runs the
  queries between two refreshes, and two dashboards can read one data source
  in a program that embeds the crate. The distance between two samples is
  therefore not the refresh interval in each case.
- **The rule of time alone.** A caller passes the moment of each sample in
  `QueryRequest::now`. A caller that passes the same moment for each query
  gives each sample an age of 0. A store with the rule of time alone then grows
  without end.
  The test `a_fast_sampler_meets_the_limit_of_count` pushes 1,000 samples
  1 millisecond apart into a history of one minute. The rule of time drops
  none of them, and the rule of count stops the series at 241 samples.
- **A rule of time that reads the front of a series alone.** A store of this
  design drops samples from the front of a series alone. After the clock of the
  machine moves to an earlier time, the front holds a sample with an age below
  0, and the drops stop there. The series then keeps samples that are older
  than the history, up to the limit of count. A window can also hold two
  samples for one moment, out of the order of time. ADR 0038 removed a fault
  of the same kind, which had another cause. The test
  `a_sample_from_before_the_newest_sample_drops_each_later_sample` fails on
  this design. Its series holds the 61 samples from 540 s to 600 s, and then
  the sample of 480 s.
- **A pass over the whole series after the clock moves.** A pass that drops
  each sample whose age is more than the history keeps each sample with an age
  below 0. A pass that also drops those samples reads the whole series. The
  drop from the back reads the later samples alone.

## The question that remains

The store lives in memory alone, so a restart of the program empties it. A
store on disk that survives a restart is a separate decision. It would let a
chart of the last day show the time before the program started. It would also
make thunderbox a place that stores measurements. `architecture.md` states that
thunderbox is not such a place.

The question for the owner: must the data source sysinfo keep its history on
disk, so that the history survives a restart of the program?
