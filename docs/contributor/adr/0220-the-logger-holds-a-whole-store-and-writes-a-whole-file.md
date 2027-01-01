# ADR 0220: The logger holds a whole store and writes a whole file

| field | value |
|---|---|
| Status | Superseded by [ADR 0234](0234-a-logger-holds-only-the-samples-that-no-write-saved.md) |
| Recorded | 2026-12-26 |
| Source | The design of the logger of [ADR 0219](0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md), on 2026-12-26. |
| Code | `Logger` in `crates/thunderbox-source-sysinfo/src/logger.rs` holds the present behaviour. No code holds a log. |
| Tests | No test holds this question. |
| Related | [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md), [ADR 0219](0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md) |

## Context

The logger of ADR 0219 uses the parts that a dashboard uses. It holds the
store of 24 hours in its memory, and each write of the store file holds that
whole store. Those parts existed, and each one has its tests. The format of
the store file did not change, so an older release reads the file of a
logger.

A dashboard runs while a person looks at it. A logger runs for the whole
day, so it pays two costs for the whole day:

- **The memory.** A full day of the series of one machine takes about 74 MiB
  in the store (ADR 0187). A logger holds that store only to write it. The
  read of the file takes about 150 MiB more for a short time, and the
  allocator of macOS then keeps that memory for the process. The measured
  footprint of a logger with a full day was 206 MiB to 238 MiB.
- **The bytes of the writes.** Each write is the whole file, to add the
  samples of one interval. The measured file of a full day held 4.3 MiB, so a
  write each 5 minutes is 1.2 GiB each day.
- **The wait at the start of a dashboard.** The logger writes the whole
  file before it lets the lock go. The first frame of floc came 0.7 to 1.0
  seconds later with a logger that held a full day.

The section "Measurements" of ADR 0219 holds each number.

A dashboard with a history of 24 hours pays the second cost too, at its
interval of 60 seconds. This record names that cost for the logger only.

## Decision

The project has not taken a decision. The logger holds a whole store and
writes a whole file, because that design needs no new format.

## Consequences

- The logger costs the memory and the bytes that the section "Measurements"
  of ADR 0219 states.
- A stop of the power loses the samples of one write interval.
- The store file has one format and one writer at a time, as ADR 0185
  decided.

## The designs that the project examined

**A log beside the store file.** The logger adds each sample, or the
samples of a few seconds, to a file `NAME.log`. It holds no store. A
dashboard reads the store file and then the log.

| point | a whole store and a whole file | a log |
|---|---|---|
| the memory of the logger | The store of a full day, and the program. | The program, and one block of samples. |
| the bytes of the writes for each day | The whole file at each interval. | Only the new samples, which is about the size of one file for each day. |
| the loss at a stop of the power | One write interval. | A few seconds. |
| the formats | One. | Two. The log needs a version, a checksum for each record, and a rule for a record that a stop cut. |
| the writers of the store file | One at a time. | Some program must fold the log into the store file and drop the samples that are older than 24 hours. That program is a second kind of writer. |
| an older release | It reads the file of a logger. | It does not read the log. It shows nothing that the logger saved, and its next write does not hold those samples. |
| the disk | One write at each interval. | One write each second, or each few seconds. |

ADR 0185 rejected a log for the store file of a dashboard, because of the
second format and the fold. Those two faults stand for a logger too. The
worth of a log is larger for a logger, because a logger pays its costs for
the whole day.

**The closed blocks go to a second file one time.** The store holds each
series as blocks of 1024 samples (ADR 0187), and a full block never changes. A
write could add the new full blocks to a second file, and write only the open
blocks again. The bytes for each day then fall to about the size of the log.
The memory stays, and the format still changes.

**A longer interval of the writes.** The interval of ADR 0219 is 5 minutes. An
interval of 30 minutes writes one sixth of the bytes, which is 0.2 GiB each
day. A stop of the power then loses 30 minutes. No format changes. The memory
stays.

**A read of the file that holds no second copy.** The function `decode` of
`file.rs` returns each series as a list, and `History::restore` then copies
each sample into the store. The bytes inside the gzip stream are a third
copy. A read that puts one series at a time into the store needs neither of
the two large copies. The footprint after the read then falls to about the
size of the store. No format changes. This design also lowers the memory of a
dashboard, and it is the smallest of the designs of this record.

**A longer interval of the samples.** A sample each 5 seconds makes the store
and the file about one fifth as large. A chart of a short range then shows one
point for each 5 seconds for the time with no dashboard. The interval of a
dashboard file would no longer be the interval of each sample of its store.

## The question that remains

Does the cost of the logger justify a second format of the store? The
answer needs these facts:

- how much memory and how many bytes each day a person accepts for a program
  that runs for the whole day;
- how often a person runs an older release beside a newer logger;
- whether a loss of 5 minutes at a stop of the power is too much.

A decision for a log is a change of the format. It therefore also needs the
rule for an older release, which the last consequence of ADR 0219 names.
