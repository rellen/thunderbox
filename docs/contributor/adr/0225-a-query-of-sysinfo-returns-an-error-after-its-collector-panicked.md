# ADR 0225: A query of sysinfo returns an error after its collector panicked

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-26 |
| Source | A code review of the data source sysinfo. The owner of the project asked for the repair on 2026-12-26. |
| Code | `Collector::fault` in `crates/thunderbox-source-sysinfo/src/collect.rs`; `Part` and `start_part` in `crates/thunderbox-source-sysinfo/src/lib.rs` |
| Tests | `each_query_of_a_signal_returns_an_error_after_the_thread_of_the_store_panicked` and `each_query_of_the_processes_returns_an_error_after_the_thread_of_the_list_panicked` in `crates/thunderbox-source-sysinfo/src/lib.rs`. The file `docs/contributor/mutants/0225-collector-end.toml` holds the mutants. |
| Related | [ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md) |

## Context

ADR 0171 records two threads for the mode of an interval. The thread
`thunderbox-sysinfo` takes the samples of the store, and the thread
`thunderbox-processes` takes the list of the processes. A query reads the last result of the thread, and it takes
no sample.

A panic is a stop of the code on a fault that the code did not expect. A panic
in one of the two threads ends that thread alone. These facts describe the code
before this record:

1. No code asked whether the thread still ran. The part of the data source kept
   the value `Part::Running`.
2. Each later query returned `Ok` with the samples that the store already held.
   Two tests with a panic in the read of a real thread measured this fact. The
   tests asked for 5 seconds, and no query returned an error.
3. A chart therefore stopped, and it then became empty with no text that named
   a fault. The list of the processes stayed until its moment left the window.
4. The read of the machine holds no lock, so a panic in that read poisons no
   lock. A lock is poisoned when a thread panics while it holds the lock. The
   lock then gives an error to the next thread that takes it.

No input is known that makes one of the two threads panic. The threads read the
kernel, files of the system, and the crate `sysinfo`. A later change of one of
these can bring such a fault.

## Decision

The data source sysinfo returns an error for each query of a part whose thread
ended after a panic. These rules apply:

1. **The check stands on the path of the query.** `start_part` runs at each
   query of a part in the mode of an interval. It calls `Collector::fault`,
   which reads `JoinHandle::is_finished`. A thread ends for two reasons only: a
   panic, and the drop of its `Collector`. No query can meet the second reason.
2. **The part keeps the error.** The part takes the value `Part::Failed`, as it
   does when the system does not start the thread. Each later query then
   returns the same text:

   ```
   The data source returned an error. The thread thunderbox-sysinfo stopped after a panic, and it takes no more samples. Start the program again.
   ```

   The text names the thread of the part. A panel writes one line, and it cuts
   a long text at both ends. The words that name the fault stand in the middle
   of the text, so a panel of 40 cells still shows
   `erbox-sysinfo stopped after a panic, and`.
3. **The thread does not start again.** The section "Designs that the project
   rejected" states the reasons.
4. **Each part fails by itself.** The other thread continues, and the queries of
   its part still answer.
5. **The check comes before the lock.** A panic while the thread holds the lock
   of the store or of the list poisons that lock. `start_part` runs before the
   query takes that lock, so the text of rule 2 hides the text about the lock. A
   query that arrives while the thread still ends can read the text about the
   lock. That text is an error too.

The mode `query` starts no thread, and it needs no new rule. A panic there
occurs inside the query, and it poisons the lock of the sampler. Each later
query of that part already returned an error for that lock.

Each rule of ADR 0171 holds.

## Consequences

- A person sees the error in each panel of the part, and the status row counts
  those panels.
- The panels no longer show the samples from before the panic. An error and old
  samples cannot stand in one answer. The store still holds the samples, and the
  store file still saves them (ADR 0185), so the next start of the program reads
  them again.
- The panic of a thread also runs the panic hook of the terminal, as before this
  record. `docs/contributor/open-findings.md` item 2.4 describes that fault.
  This change adds no panic, so the hook runs no more often than before.
- The error does not hold the message of the panic. The panic hook writes that
  message, with its place in the code, to the standard error.
- A program that a person builds with `panic = "abort"` stops at the first panic
  of any thread. No query then follows, so this record changes nothing for such
  a program. No profile of the project states `panic`.
- The thread that writes the store file is not a part of this record.

## Designs that the project rejected

**A new thread after the panic.** The sampler moved into the thread, and the
panic dropped it. A new thread would need a new sampler. That sampler has no
sample before it, so it gives no rate of the network and no share of the
processor for one interval. A fault that remains in the machine would also
panic again at each interval. Each such panic runs the panic hook, which writes
over the screen. The chart would then show holes, and no text would name the
fault.

**A `catch_unwind` around each read.** The thread would continue with a sampler
that a panic left in the middle of a change. The project cannot state which
numbers of that sampler are still correct. A thread that catches the panic, and
then only reports it, needs a shared field for the report. The handle of the
thread already holds that fact.
