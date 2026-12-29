//! A data source that reads this machine.
//!
//! The `sysinfo` crate reports the state of the machine at one moment. A panel
//! draws values against time, so this crate keeps its own store of samples.
//! The query `processes` is the one exception, and the section below states
//! it.
//!
//! # The collector
//!
//! A collector fills the store on its own clock, apart from the refresh of a
//! dashboard. The option `collect` of a declaration states when the store takes
//! its samples, as a [`Schedule`]. A duration from `250ms` to `1m` is the time
//! between two samples, and the default is `1s`. The text `"query"` takes a
//! sample when a panel asks, at most one each 250 ms, as this crate did before
//! ADR 0171. No thread runs for the store in that mode. These rules hold for a
//! duration:
//!
//! - A constructor takes the first sample, so the first query gets a point.
//! - The first query of a signal of the store starts a thread, which is the
//!   collector. A query of `processes` starts no thread, because that list
//!   reads no store. A data source that no panel asks starts no thread.
//! - The thread takes a sample at each interval, whether a query asks or not.
//!   The store therefore holds one sample for each interval, also while no
//!   panel draws the data source.
//! - A query reads the store, and it takes no sample. The thread reads the
//!   machine with no lock. It holds the lock of the store only while it moves
//!   the new samples into the store. A query therefore never waits for a read
//!   of the machine.
//! - The thread wakes 200 ms before each whole multiple of the interval on the
//!   wall clock. The sample carries that whole multiple as its moment, or the
//!   moment of the read when the read starts later. A refresh that starts on
//!   a whole second therefore finds the sample of that second.
//! - A drop of the data source stops the thread, and the drop waits until the
//!   thread ends.
//!
//! The thread starts no program. ADR 0171 in `docs/contributor/adr` records
//! the rules, and ADR 0135 states the rule about a program.
//!
//! The store holds nothing from before its oldest sample. A chart of the last
//! hour therefore draws only the part of that hour that the store holds. The
//! program saves the store to a file, so that part can come from an earlier
//! run. The section "The store file" below states the rules.
//!
//! # The history
//!
//! The option `history` of a declaration states how long the store keeps each
//! sample. The value is a duration from `1m` to `24h`, and the default is `1h`.
//! The store keeps each sample whose age is from 0 to the history, and it drops
//! each other sample. The age of a sample is the moment of the newest sample of
//! its series less the moment of that sample. An age below 0 occurs after the
//! clock of the machine moves to an earlier time. The store also applies a
//! limit of count, so that samples that arrive faster than `MIN_SAMPLE_GAP`
//! cannot grow it without end. ADR 0160 in `docs/contributor/adr` records the
//! rules.
//!
//! The default stays `1h`, so a program that embeds this crate keeps a small
//! store unless it asks for more. The built-in dashboard of the program
//! `thunderbox` states `24h`. A series keeps its samples in blocks of 1,024
//! samples, so a full day of one series at one sample each second takes about
//! 1.3 MiB. ADR 0187 in `docs/contributor/adr` records the decision.
//!
//! # The store file
//!
//! The store lives in memory. The program can also save it to a file, and it
//! reads that file at the next start. The module `file` holds the format, and
//! the module `keeper` holds the lock, the read, and the thread that writes
//! the file each 60 seconds. [`SysinfoSource::open_store_file`] opens the
//! file, and [`SysinfoSource::close_store_file`] writes it one last time.
//! The option `store = false` of a declaration turns the file off. ADR 0185 in
//! `docs/contributor/adr` records the rules.
//!
//! The thread holds the lock of the store only while it takes a snapshot,
//! which copies no sample. It encodes the snapshot and runs gzip with no lock,
//! so the collector and each query never wait for a write. ADR 0187 in
//! `docs/contributor/adr` records the rule.
//!
//! # The logger
//!
//! A [`Logger`] fills the store and keeps the store file with no dashboard
//! and no data source. It takes one sample each second, with the temperature
//! of each core and the series of each network interface, and it keeps 24
//! hours. It writes the store file each 5 minutes, and at its stop. The
//! program floc runs one for the option `--log`.
//!
//! A dashboard program takes the store file from a logger. Three lock
//! files beside the store file hold that rule, and the module `keeper` states
//! them. [`SysinfoSource::open_store_file`] asks a logger for the file, and
//! it waits up to 5 seconds. [`Logger::asked`] reads that request. ADR 0219
//! in `docs/contributor/adr` records the rules.
//!
//! # The labels of this data source
//!
//! The signal `cpu.cores` returns one series for each core that the machine
//! reports. Each of those series carries the label `core`. The value of that
//! label is the position of the core in the list that the machine returned. A
//! person writes `{{core}}` in the `legend` field of a target, and each series
//! then takes the name of its own core.
//!
//! The machine decides what that list holds. It reports one entry for each
//! stream of instructions that it can run. A machine that runs two streams on
//! one piece of hardware therefore reports two entries for that piece.
//!
//! The series come in the order of that position, and not in the order of the
//! text of their names.
//!
//! The signal `temperature.cores` returns one series for each core, with the
//! same label and the same values of that label. The unit is `celsius`. A core
//! that has no temperature gets a hole. The rule that gives a core its
//! temperature is in the module `temperature`, and ADR 0104 in
//! `docs/contributor/adr` records it. One read of the sensors costs 61 ms on the
//! machine that measured it. The collector therefore reads them only after a
//! query asked for a temperature. It then reads them one time each 5 seconds,
//! and each sample in between writes the last numbers again. The query takes
//! no sample, so the first answer of a temperature holds no point. The next
//! sample of the collector reads the sensors, and the next refresh shows them.
//!
//! Each series of `cpu.cores` and of `temperature.cores` also carries the label
//! `core_type`. Its value is one letter: `P` for a performance core, `E` for an
//! efficiency core, and `C` for a core whose type the system does not give. A
//! person writes `{{core_type}}{{core}}` in a pattern, and a core then takes a
//! name such as `P0`, `E1`, or `C2`. The data source reads the types one time,
//! when it starts. The store and its file do not hold them. The module
//! `core_types` holds the rules, and ADR 0213 in `docs/contributor/adr` records
//! them.
//!
//! The signals `network.rx.interfaces` and `network.tx.interfaces` return one
//! series for each network interface that has carried a byte since the machine
//! started. Each of those series carries the label `interface`, and its value
//! is the name of the interface. The series come in the order of those names,
//! and a run of digits counts as one number. The collector records them only
//! after a query asked for one, as it does for the sensors. An interface can
//! start or stop inside the window, so each series holds a hole at each moment
//! that its interface has no sample of. The signals `network.rx` and
//! `network.tx` keep the sum of every interface, and that sum also counts the
//! loopback interface and each tunnel. ADR 0169 and ADR 0224 in
//! `docs/contributor/adr` record the rules.
//! On macOS the data source reads the totals of each interface with its own
//! calls to the kernel. On every other system the crate `sysinfo` reads them.
//! ADR 0207 in `docs/contributor/adr` records the reader.
//!
//! # The layers of the memory
//!
//! The signals `memory.bytes`, `memory.cache`, and `memory.free` split the
//! memory into three layers that add up to the total memory. The answer of each
//! layer declares the total memory as the largest value of its column. The
//! signal `swap.bytes` gives the swap area in use, and its answer declares the
//! swap total. A machine with no swap area answers an empty series for
//! `swap.bytes`, and no error. The module `memory` holds the rule, and ADR 0144
//! in `docs/contributor/adr` records it.
//!
//! The signals `memory.apps`, `memory.wired`, and `memory.compressed` split the
//! memory in use into three parts that add up to `memory.bytes`. On macOS, one
//! module with `unsafe` code reads them, and ADR 0148 in `docs/contributor/adr`
//! records that module. On Linux, the sampler reads the file `/proc/meminfo`,
//! and ADR 0153 in the same folder records the rule.
//!
//! # The swap traffic and the pressure
//!
//! The signals `swap.in`, `swap.out`, and `memory.pressure` read the files
//! `/proc/vmstat` and `/proc/pressure/memory`. Only Linux gives the pressure.
//! Linux and macOS give the swap traffic. A system that does not give a signal
//! returns an empty series for it, and no error. The
//! module `kernel` holds the parsers and the rate rule. Nobody measured these
//! rules on a Linux machine, and ADR 0144 marks them as not measured.
//!
//! # The load average
//!
//! The signals `load.1m`, `load.5m`, and `load.15m` give the load average of
//! the machine for 1 minute, 5 minutes, and 15 minutes. Each sample reads the
//! three values one time. The values have no unit, so each answer states no
//! unit, the smallest value 0, and no largest value. A system that gives no
//! load average adds no sample, and a query then returns an empty series and
//! no error. Each series is a level in no stack group, so a reduced step keeps
//! its largest sample. The built-in dashboard draws no chart of them. ADR 0198
//! in `docs/contributor/adr` records the rules.
//!
//! Every other signal returns one series, so no property separates one series
//! of that signal from another. Those signals therefore carry no label.
//!
//! # The list of processes
//!
//! The query `processes` returns one frame, and that frame holds one row for
//! each process of the machine. The seven columns are these:
//!
//! - `pid`, the number of the process. This column holds numbers and is an
//!   identifier, so a panel writes every digit of 1234 and never writes
//!   `1.2K`. A top panel that states no `sort` field does not take this
//!   column for its order;
//! - `name`, the short name of the program that the process runs. The column
//!   holds text. It has the weight 3 for its share of the free room;
//! - `user`, the name of the effective user of the process. The effective
//!   user decides the rights of the process. A program with the bit `setuid`
//!   runs with the user of its file, and not with the user who started it. The
//!   column holds text, and it has the weight 1 for its share of the free room. A panel cuts a
//!   name that does not fit. The text is
//!   the number of the user when the machine gives no name, and it is empty
//!   when the machine gives no number. This crate reads the list of the users
//!   one time, and it reads the list again only for a number that no earlier
//!   read named. ADR 0120 in `docs/contributor/adr` records the rule;
//! - `cpu`, the share of the processor since the sample before. A value of 100
//!   is one whole core, as in the program `top`;
//! - `lazy`, the share of the processor over the life of the process. It is
//!   the CPU time of the process divided by its age, in percent. A value of
//!   100 is one whole core, as for `cpu`. A process that
//!   started in this second takes an age of one second. A process with no CPU
//!   time gives 0, as a process of another user does on macOS when the program
//!   does not run as root. The column takes 5 cells, and it names the column
//!   `cpu` in its field `lift_by`. A top panel in the order of `lazy` therefore
//!   moves each busy process up to the top, by the rule of the program btop.
//!   ADR 0195 in `docs/contributor/adr` records the rule;
//! - `cputime`, the CPU time that the process used since it started, summed
//!   over all cores. The column holds whole seconds with the unit `duration`
//!   and the width of 9 cells. A panel writes the form `H:MM:SS`, as in
//!   `0:03:07`, or the hours and the letter `h` from 1000 hours, as in
//!   `1234h`. The column drops the part of a second. ADR 0180 and ADR 0189 in
//!   `docs/contributor/adr` record the rule;
//! - `MemB`, the memory that the process holds in physical memory, in bytes. The
//!   column states the unit `bytes` and the short form, so a panel writes the
//!   letter of the scale alone, as in `855Mi`. The column leaves the scale to
//!   the panel, and the default scale is the IEC scale.
//!
//! The rows come in the order of the number of each process. A top panel puts
//! them in another order. The frame holds no time column, because a row
//! describes a process and not a moment.
//!
//! This crate keeps no list of processes from the past. A window that does not
//! hold the moment of the last sample therefore returns the seven columns and
//! no row. The first sample reports a share of 0 for each process, because a
//! share needs two samples.
//!
//! On macOS this crate reads the list with its own calls to the kernel: one
//! call for the list, and one call for the numbers of each process. Every other
//! system reads the list through the crate `sysinfo`. On macOS the column
//! `user` holds the user of each process, also of a process of another user.
//! The kernel gives no numbers of a process of another user when the program
//! runs with no root rights. Such a row holds 0 in the columns `cpu`, `lazy`,
//! `cputime`, and `MemB`. ADR 0197 in `docs/contributor/adr` records the reader.
//!
//! The option `processes` states when the list takes its samples, with the same
//! two modes. The default is `2s`. A thread then takes a list at each interval,
//! after the first query of `processes`, and a query reads the last list. One
//! list of about 1,000 processes took 13.6 ms through the crate `sysinfo` on
//! one machine, and no query waits for that read. The reader of macOS takes about
//! a tenth of that time. The share of a process covers one interval. The first
//! answer holds no row, because the thread has taken no list yet. In the mode
//! `query`, the query of `processes` takes the list, at most one each 250 ms.
//! The share then covers the time since the query before. ADR 0171 in
//! `docs/contributor/adr` records the rules.
//!
//! A variable of this data source takes the name of a signal, and not the value
//! of a label. [`DataSource::label_values`] returns the names of the signals for
//! every query. ADR 0042 in `docs/contributor/adr` states when the runtime asks for those
//! names.
//!
//! # The load average and the usage of the program
//!
//! The type [`UsageReader`] is not a data source. A program that embeds this
//! crate uses it to read the load average of the machine and the usage of its
//! own process. [`Usage`] holds the numbers of one read. Each read refreshes the
//! process of the caller alone, and it never lists the processes of the machine.
//! ADR 0122 in `docs/contributor/adr` records the rule.
//!
//! The reader and the sampler of the store take the load average from one
//! function. A system with no load average therefore gives `NaN` to the reader,
//! and it gives no sample to the store. ADR 0198 in `docs/contributor/adr` records the rule.

// ADR 0148 allows `unsafe` code in the module `macos_vm`, and ADR 0197 allows it
// in the module `macos_procs`. ADR 0207 allows it in the module `macos_net`, and
// ADR 0213 allows it in the module `macos_cores`. No other module of the product
// code holds it.
// Each block needs a `SAFETY` comment.
#![deny(clippy::undocumented_unsafe_blocks)]

mod collect;
mod core_types;
mod cpu_times;
mod file;
mod history;
mod keeper;
mod kernel;
#[cfg(target_os = "macos")]
mod macos_cores;
#[cfg(target_os = "macos")]
mod macos_net;
#[cfg(target_os = "macos")]
mod macos_procs;
#[cfg(target_os = "macos")]
mod macos_vm;
mod memory;
// Only macOS reads the network through the table in product code. The tests
// run its rules on every system.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod network_table;
mod process;
// Only macOS reads the processes through the table in product code. The tests
// run its rules on every system.
mod logger;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod process_table;
mod sample;
mod stack;
mod temperature;
mod usage;
// Only macOS builds the counts in product code. The tests build them everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod vm_counts;

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use thunderbox_core::{
    Error, Field, FieldConfig, Frame, QueryRequest, Result, SourceDecl, Timestamp, now_ms,
    parse_duration_ms,
};
use thunderbox_source::{DataSource, SourceDescriptor};

/// The type name that a dashboard writes in the `kind` field.
pub const KIND: &str = "sysinfo";

use crate::collect::{Collector, Plan, Shared};
use crate::core_types::CoreType;
pub use crate::file::Fault as StoreFileFault;
use crate::history::{DEFAULT_HISTORY_MS, History, MAX_HISTORY_MS, MIN_HISTORY_MS};
use crate::keeper::{Keeper, SAVE_INTERVAL, WriteFault};
pub use crate::keeper::{StoreFileState, file_name as store_file_name, machine_key};
pub use crate::logger::{LOGGER_SAVE_INTERVAL, Logger};
use crate::process::{PROCESSES, ProcessSampler};
use crate::sample::{Sampler, Signal, query_names};
pub use crate::usage::{Usage, UsageReader};

/// The shortest time between two samples.
///
/// The value is the floor of the options `collect` and `processes`. A
/// collector also keeps this time after its first sample, which lies off its
/// grid. The rule of count of the store reads it (ADR 0160 in
/// `docs/contributor/adr`). In the mode `query`, a query takes no sample within
/// this time of the sample before. The panels of one refresh then share one
/// sample.
const MIN_SAMPLE_GAP: Duration = Duration::from_millis(250);

/// The name of the option that states how long the store keeps each sample.
const HISTORY: &str = "history";

/// The values that the option `history` accepts, in the words of an error.
///
/// The text names [`MIN_HISTORY_MS`] and [`MAX_HISTORY_MS`] in the units of a
/// dashboard file.
const HISTORY_VALUES: &str = "a duration from 1m to 24h";

/// The name of the option that states when the store takes its samples.
const COLLECT: &str = "collect";

/// The name of the option that turns the store file off.
///
/// The value `false` turns the file off, and `true` is the default. ADR 0185
/// in `docs/contributor/adr` records the option.
const STORE: &str = "store";

/// The name of the option that states when the list of the processes takes
/// its samples. It is also the name of the query of that list.
const PROCESSES_OPTION: &str = PROCESSES;

/// The text that selects the mode `query` in the options `collect` and
/// `processes`.
const QUERY_MODE: &str = "query";

/// When the store takes its samples, for a declaration that states no option
/// `collect`: one sample each second.
const DEFAULT_COLLECT: Schedule = Schedule::Every(Duration::from_secs(1));

/// When the list of the processes takes its samples, for a declaration that
/// states no option `processes`: one list each 2 seconds.
///
/// The owner of the project chose this default on 2026-12-08. This constant is
/// the one place that holds it.
const DEFAULT_PROCESSES: Schedule = Schedule::Every(Duration::from_secs(2));

/// The shortest interval that the options `collect` and `processes` accept, in
/// milliseconds. The value is [`MIN_SAMPLE_GAP`].
const MIN_INTERVAL_MS: Timestamp = MIN_SAMPLE_GAP.as_millis() as Timestamp;

/// The longest interval that the options `collect` and `processes` accept, in
/// milliseconds. The value is one minute.
///
/// One minute is also the shortest history, [`MIN_HISTORY_MS`]. A store
/// therefore always holds at least two samples of a series: the newest
/// sample, and a sample whose age equals the history.
const MAX_INTERVAL_MS: Timestamp = 60_000;

/// The values that the options `collect` and `processes` accept, in the words
/// of an error.
///
/// The text names [`QUERY_MODE`], [`MIN_INTERVAL_MS`], and [`MAX_INTERVAL_MS`]
/// in the units of a dashboard file.
const SCHEDULE_VALUES: &str = "\"query\" or a duration from 250ms to 1m";

/// When a part of the data source takes its samples.
///
/// The option `collect` sets it for the store, and the option `processes` sets
/// it for the list of the processes. ADR 0171 in `docs/contributor/adr` records
/// the two modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schedule {
    /// A query takes a sample when a panel asks. It takes no sample within
    /// 250 ms of the sample before. No thread runs for the part.
    Query,
    /// A thread takes a sample at each interval, on the whole multiples of the
    /// interval on the wall clock. A query reads the last sample, and it takes
    /// none.
    Every(Duration),
}

/// Returns the duration that the value of an option states, in milliseconds.
///
/// `name` is the name of the option, and `values` is the text that names the
/// values that the option accepts. The duration must lie from `min` to `max`,
/// and both ends count.
///
/// # Errors
///
/// This function returns an error in each of these conditions:
///
/// - the value is not a text;
/// - the text is not a duration;
/// - the duration is outside the range.
///
/// Each error names the option, the value, and the values that the option
/// accepts.
fn duration_option(
    name: &str,
    values: &str,
    (min, max): (Timestamp, Timestamp),
    value: &toml::Value,
) -> Result<Timestamp> {
    // The error writes a text in quotes, as the other errors of an option do.
    // It writes any other value in its TOML form.
    let shown = value
        .as_str()
        .map_or_else(|| value.to_string(), |text| format!("{text:?}"));
    let wrong = |reason: &str| {
        Error::Dashboard(format!(
            "the option {name} of a sysinfo source holds {shown}, and the value \
             must be {values}{reason}"
        ))
    };
    let text = value.as_str().ok_or_else(|| wrong(""))?;
    let ms = parse_duration_ms(text).map_err(|error| match error {
        Error::Time { reason, .. } => wrong(&format!(". {reason}")),
        other => other,
    })?;
    if (min..=max).contains(&ms) {
        Ok(ms)
    } else {
        Err(wrong(""))
    }
}

/// Returns the schedule that the value of the option `collect` or `processes`
/// states.
///
/// The text `"query"` gives [`Schedule::Query`]. A duration gives
/// [`Schedule::Every`].
///
/// # Errors
///
/// This function returns the errors of [`duration_option`] for each other
/// value.
fn schedule_option(name: &str, value: &toml::Value) -> Result<Schedule> {
    if value.as_str() == Some(QUERY_MODE) {
        return Ok(Schedule::Query);
    }
    let ms = duration_option(
        name,
        SCHEDULE_VALUES,
        (MIN_INTERVAL_MS, MAX_INTERVAL_MS),
        value,
    )?;
    Ok(Schedule::Every(Duration::from_millis(ms.unsigned_abs())))
}

/// Returns the grid of an interval.
fn plan_of(interval: Duration) -> Plan {
    Plan::new(Timestamp::try_from(interval.as_millis()).unwrap_or(MAX_INTERVAL_MS))
}

/// A data source that reads the processor, the memory, the network, and the
/// processes of this machine.
///
/// The option `collect` states when the store takes its samples, and the option
/// `processes` states when the list of the processes takes its samples. The
/// module comment states the rules.
pub struct SysinfoSource {
    /// The store, the list of the processes, and the flags that a query sets.
    shared: Arc<Shared>,
    /// When the store takes its samples.
    collect: Schedule,
    /// When the list of the processes takes its samples.
    processes: Schedule,
    /// The sampler of the store, or the thread that owns it.
    store: Mutex<Part<StoreSampler>>,
    /// The sampler of the list of the processes, or the thread that owns it.
    list: Mutex<Part<ProcessSampler>>,
    /// The type of each core, in the order of the cores. The constructor reads
    /// it one time.
    core_types: Vec<Option<CoreType>>,
    /// `false` when the declaration states `store = false`.
    store_file: bool,
    /// The thread that writes the store file, while the data source keeps one.
    keeper: Mutex<Option<Keeper>>,
    /// The text of the fault of the last write of the store file.
    write_fault: WriteFault,
}

/// The sampler of the store, and the facts of its last sample.
struct StoreSampler {
    /// The reader of the machine.
    sampler: Sampler,
    /// The store that the reader fills before the lock of the shared store.
    staging: History,
    /// The moment of the last sample, on the clock that measures a gap. It is
    /// `None` before the first sample.
    last: Option<Instant>,
    /// The moment of the last sample on the wall clock. A collector starts its
    /// grid from it.
    last_at: Option<Timestamp>,
    /// The shortest time between two samples in the mode `query`. The value is
    /// [`MIN_SAMPLE_GAP`], and a test can state a longer one.
    gap: Duration,
}

impl StoreSampler {
    /// Returns a sampler that has taken no sample.
    fn new() -> Self {
        Self {
            sampler: Sampler::new(),
            staging: History::new(),
            last: None,
            last_at: None,
            gap: MIN_SAMPLE_GAP,
        }
    }

    /// Takes one sample at the moment `at`, and moves it into the store.
    fn sample(&mut self, shared: &Shared, at: Timestamp) {
        self.last = Some(Instant::now());
        self.last_at = Some(at);
        shared.record(&mut self.sampler, &mut self.staging, at);
    }
}

/// A sampler of the data source, or the thread that owns it.
enum Part<S> {
    /// No thread owns the sampler. In the mode `query`, a query takes its
    /// samples with it. In the mode of an interval, the first query that needs
    /// it moves it into a thread.
    Idle(Box<S>),
    /// A thread owns the sampler. The drop of the value stops the thread.
    Running(Collector),
    /// The system did not start the thread, or the thread ended after a panic.
    /// The text names the cause, and each query returns it as an error. No
    /// thread starts again.
    Failed(String),
    /// A test takes the samples itself, so no thread starts and no query takes
    /// a sample.
    #[cfg(test)]
    Never,
}

/// Starts the thread of a part, when no thread owns its sampler yet.
///
/// `spawn` starts the thread with the sampler. A part that a thread already
/// owns stays as it is while that thread runs. ADR 0225 in
/// `docs/contributor/adr` records the rule for a thread that ended.
///
/// # Errors
///
/// This function returns an error in each of these conditions:
///
/// - the system did not start the thread, now or at an earlier query;
/// - the thread ended after a panic.
fn start_part<S>(
    part: &Mutex<Part<S>>,
    spawn: impl FnOnce(S) -> std::io::Result<Collector>,
) -> Result<()> {
    let mut part = part
        .lock()
        .map_err(|_| Error::Query("A sampler of the data source is not usable.".into()))?;
    let state = std::mem::replace(&mut *part, Part::Failed(String::new()));
    *part = match state {
        Part::Idle(sampler) => match spawn(*sampler) {
            Ok(collector) => Part::Running(collector),
            Err(error) => Part::Failed(format!(
                "The data source cannot start the thread that takes the samples. {error}"
            )),
        },
        Part::Running(collector) => match collector.fault() {
            Some(text) => Part::Failed(text),
            None => Part::Running(collector),
        },
        other => other,
    };
    match &*part {
        Part::Failed(text) => Err(Error::Query(text.clone())),
        _ => Ok(()),
    }
}

impl Default for SysinfoSource {
    fn default() -> Self {
        Self::new()
    }
}

impl SysinfoSource {
    /// Returns a data source with the default of each option.
    ///
    /// The store keeps one hour of history, and it takes a sample each second.
    /// The list of the processes takes a sample each 2 seconds. The constructor
    /// takes the first sample of the store, so the first query gets a point.
    /// The processor needs two samples before it can report a share of use, so
    /// the first chart of the processor holds one point at zero. ADR 0160 and
    /// ADR 0171 in `docs/contributor/adr` state those defaults.
    pub fn new() -> Self {
        Self::with_options(History::new(), DEFAULT_COLLECT, DEFAULT_PROCESSES)
    }

    /// Returns a data source that fills `history` by the two schedules.
    ///
    /// In the mode of an interval, the constructor takes the first sample of
    /// the store. In the mode `query`, the first query takes it, as before
    /// ADR 0171.
    fn with_options(history: History, collect: Schedule, processes: Schedule) -> Self {
        let shared = Arc::new(Shared::new(history));
        let mut store = StoreSampler::new();
        if matches!(collect, Schedule::Every(_)) {
            store.sample(&shared, now_ms());
        }
        let core_types = core_types::read(&store.sampler.core_numbers());
        Self {
            shared,
            collect,
            processes,
            core_types,
            store: Mutex::new(Part::Idle(Box::new(store))),
            list: Mutex::new(Part::Idle(Box::new(ProcessSampler::new()))),
            store_file: true,
            keeper: Mutex::new(None),
            write_fault: WriteFault::default(),
        }
    }

    /// Returns a data source that holds no sample, and whose store takes no
    /// sample. A test fills its store.
    ///
    /// In the mode `query`, a query of `processes` still takes a list. In the
    /// mode of an interval, no thread starts, and the list stays empty until a
    /// test gives one.
    #[cfg(test)]
    fn idle(history: History, processes: Schedule) -> Self {
        let list = match processes {
            Schedule::Query => Part::Idle(Box::new(ProcessSampler::new())),
            Schedule::Every(_) => Part::Never,
        };
        Self {
            shared: Arc::new(Shared::new(history)),
            collect: DEFAULT_COLLECT,
            processes,
            core_types: Vec::new(),
            store: Mutex::new(Part::Never),
            list: Mutex::new(list),
            store_file: true,
            keeper: Mutex::new(None),
            write_fault: WriteFault::default(),
        }
    }

    /// Returns when the store takes its samples, which the option `collect`
    /// states.
    ///
    /// ADR 0171 in `docs/contributor/adr` records the option.
    pub fn collect_schedule(&self) -> Schedule {
        self.collect
    }

    /// Returns when the list of the processes takes its samples, which the
    /// option `processes` states.
    ///
    /// ADR 0171 in `docs/contributor/adr` records the option.
    pub fn processes_schedule(&self) -> Schedule {
        self.processes
    }

    /// Returns a data source from the declaration in a dashboard.
    ///
    /// This data source reads the machine that the program runs on, so it takes
    /// no address. It reads three options:
    ///
    /// - `history`, a duration from `1m` to `24h`. The store keeps each sample
    ///   for that time. The default is `1h`. ADR 0160 in `docs/contributor/adr`
    ///   records the option.
    /// - `collect`, the text `"query"` or a duration from `250ms` to `1m`. It
    ///   states when the store takes its samples. The default is `1s`.
    /// - `processes`, the same values. It states when the list of the processes
    ///   takes its samples. The default is `2s`.
    ///
    /// ADR 0171 in `docs/contributor/adr` records the options `collect` and
    /// `processes`. The function takes the first sample of the store, as
    /// [`SysinfoSource::new`] does, unless `collect` states `"query"`.
    ///
    /// # Errors
    ///
    /// This function returns an error in each of these conditions:
    ///
    /// - the declaration holds an option that is not in the list above;
    /// - the value of an option is not a text;
    /// - the text of an option is not a duration, and not `"query"` where the
    ///   option accepts it;
    /// - the duration of an option is outside its range.
    pub fn from_declaration(declaration: &SourceDecl) -> Result<Self> {
        let mut keep_ms = DEFAULT_HISTORY_MS;
        let mut collect = DEFAULT_COLLECT;
        let mut processes = DEFAULT_PROCESSES;
        let mut store_file = true;
        for (key, value) in &declaration.options {
            match key.as_str() {
                HISTORY => {
                    keep_ms = duration_option(
                        HISTORY,
                        HISTORY_VALUES,
                        (MIN_HISTORY_MS, MAX_HISTORY_MS),
                        value,
                    )?;
                }
                COLLECT => collect = schedule_option(COLLECT, value)?,
                PROCESSES_OPTION => processes = schedule_option(PROCESSES_OPTION, value)?,
                STORE => {
                    store_file = value.as_bool().ok_or_else(|| {
                        Error::Dashboard(format!(
                            "the option {STORE} of a sysinfo source holds {value}, and the \
                             value must be true or false"
                        ))
                    })?;
                }
                other => {
                    return Err(Error::Dashboard(format!(
                        "a sysinfo source has no option {other:?}; it takes \
                         {HISTORY}, {COLLECT}, {PROCESSES_OPTION}, and {STORE}"
                    )));
                }
            }
        }
        Ok(Self {
            store_file,
            ..Self::with_options(History::with_duration(keep_ms), collect, processes)
        })
    }

    /// Returns `false` when the declaration states `store = false`.
    ///
    /// The program opens no store file for such a data source. ADR 0185 in
    /// `docs/contributor/adr` records the option.
    pub fn keeps_store_file(&self) -> bool {
        self.store_file
    }

    /// Opens the store file at `path`, reads it into the store, and starts
    /// the thread that writes it each minute.
    ///
    /// `key` is the key of this machine, which [`machine_key`] returns. When a
    /// [`Logger`] holds the file, the method asks for it, and it waits up
    /// to 5 seconds until the logger lets the file go. The
    /// method holds the lock of the file until [`SysinfoSource::close_store_file`]
    /// or the drop of the data source. A data source that already keeps a
    /// file keeps it, and the method then returns the state of a second open
    /// of the same file. The method reads no option, so the caller asks
    /// [`SysinfoSource::keeps_store_file`] first.
    ///
    /// ADR 0185 in `docs/contributor/adr` records the rules, and ADR 0219
    /// records the rules of a logger.
    pub fn open_store_file(&self, path: &Path, key: &str) -> StoreFileState {
        let mut kept = self.keeper.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.is_some() {
            return StoreFileState::Locked;
        }
        let (state, keeper) = keeper::open(
            &self.shared,
            path,
            key,
            SAVE_INTERVAL,
            Arc::clone(&self.write_fault),
        );
        *kept = keeper;
        state
    }

    /// Writes the store file one last time, lets the lock go, and stops the
    /// thread that writes the file.
    ///
    /// The method does nothing for a data source that keeps no file. The drop
    /// of the data source does the same work.
    pub fn close_store_file(&self) {
        let keeper = self
            .keeper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        // The drop of the keeper writes the file and waits for the thread.
        drop(keeper);
    }

    /// Returns the text of the fault of the last write of the store file, or
    /// `None` when the last write worked or no write ran.
    pub fn store_file_fault(&self) -> Option<String> {
        self.write_fault
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Makes the store ready for a query of a signal.
    ///
    /// In the mode of an interval, the first such query starts the thread of
    /// the store. In the mode `query`, the method takes a sample at the moment
    /// `now`. It takes that sample when the gap has passed since the sample
    /// before, or when `force` is `true`.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of these conditions:
    ///
    /// - the system did not start the thread;
    /// - the thread ended after a panic;
    /// - a panic left the sampler of the store unusable.
    fn ready_store(&self, now: Timestamp, force: bool) -> Result<()> {
        match self.collect {
            Schedule::Every(interval) => {
                let shared = Arc::clone(&self.shared);
                start_part(&self.store, move |store| {
                    let first = store.last_at.unwrap_or_else(now_ms);
                    Collector::store(shared, store.sampler, plan_of(interval), first)
                })
            }
            Schedule::Query => {
                let mut part = self
                    .store
                    .lock()
                    .map_err(|_| Error::Query("The sampler of the store is not usable.".into()))?;
                if let Part::Idle(store) = &mut *part {
                    let due = force || store.last.is_none_or(|at| at.elapsed() >= store.gap);
                    if due {
                        store.sample(&self.shared, now);
                    }
                }
                Ok(())
            }
        }
    }

    /// Makes the list of the processes ready for a query.
    ///
    /// In the mode of an interval, the first query starts the thread of the
    /// list, and no query takes a list. In the mode `query`, the method takes a
    /// list at the moment `now` when the gap has passed since the list before.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of these conditions:
    ///
    /// - the system did not start the thread;
    /// - the thread ended after a panic;
    /// - a panic left the sampler of the list unusable.
    fn ready_list(&self, now: Timestamp) -> Result<()> {
        match self.processes {
            Schedule::Every(interval) => {
                let shared = Arc::clone(&self.shared);
                start_part(&self.list, move |sampler| {
                    Collector::processes(shared, sampler, plan_of(interval), now_ms())
                })
            }
            Schedule::Query => {
                let mut part = self.list.lock().map_err(|_| {
                    Error::Query("The sampler of the processes is not usable.".into())
                })?;
                if let Part::Idle(sampler) = &mut *part
                    && sampler.sample_if_due(now, MIN_SAMPLE_GAP)
                {
                    self.shared.publish(sampler.take_list());
                }
                Ok(())
            }
        }
    }
}

/// Returns each moment of the series, in order and one time each.
///
/// Each series of a core holds a sample at the same moments, so the moments
/// of the answer are the moments of each series. An interface can start or
/// leave inside the window, so the answer holds every moment of every series.
fn moments_of<'a>(series: impl Iterator<Item = &'a [(Timestamp, f64)]>) -> Vec<Timestamp> {
    let moments: std::collections::BTreeSet<Timestamp> = series
        .flat_map(|points| points.iter().map(|(at, _)| *at))
        .collect();
    moments.into_iter().collect()
}

/// Returns the value of the points at each moment of `times`.
///
/// The result holds a hole at each moment that the points do not hold. It also
/// holds a hole for each number that is not a number.
///
/// The store holds a core that has no temperature as `f64::NAN`. Both lists
/// are in the order of time.
///
/// A series can hold several samples at one moment. The first query of
/// `temperature.cores` gives such a moment, because it takes a sample at
/// once. The moment then takes the largest of its samples, as a step of the
/// grid of time does (ADR 0113 in `docs/contributor/adr`). A hole never wins
/// over a number.
///
/// The function reads the samples in the order of time. For each moment, it
/// reads each sample at or before that moment, so no sample can make it stop
/// early. A sample at a moment that `times` does not hold gives no value.
/// ADR 0172 in `docs/contributor/adr` records the rule.
fn values_at(times: &[Timestamp], points: &[(Timestamp, f64)]) -> Vec<Option<f64>> {
    let mut points = points.iter().peekable();
    times
        .iter()
        .map(|at| {
            let mut largest: Option<f64> = None;
            while let Some(&(moment, value)) = points.next_if(|(moment, _)| moment <= at) {
                if moment == *at && !value.is_nan() {
                    largest = Some(largest.map_or(value, |kept| kept.max(value)));
                }
            }
            largest
        })
        .collect()
}

#[async_trait]
impl DataSource for SysinfoSource {
    fn descriptor(&self) -> SourceDescriptor {
        // The store returns the number of points that the caller asks for, so
        // the caller does not reduce them again.
        SourceDescriptor::new("sysinfo", "This machine")
            .downsampling()
            .with_label_values()
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        // The list of processes reads no store, so its query starts no
        // collector of the store. A sample of the processes costs more than a
        // sample of the other signals. A dashboard that shows no list of
        // processes therefore takes no such sample.
        if req.query.expr.trim() == PROCESSES {
            self.ready_list(req.now)?;
            let list = self
                .shared
                .list
                .lock()
                .map_err(|_| Error::Query("The list of the processes is not usable.".into()))?;
            return Ok(vec![list.frame(req.from, req.to)]);
        }
        let signal = Signal::parse(&req.query.expr)?;
        // The sensors cost more than the other signals, so the store reads
        // them only after a query asked for a temperature. In the mode of an
        // interval the query takes no sample, so its first answer holds no
        // temperature. The next sample of the collector reads the sensors.
        // In the mode `query`, the first such query takes a sample at once, so
        // that its answer holds a point, as before ADR 0171.
        let first_temperature = matches!(signal, Signal::TemperatureCores)
            && !self.shared.sensors.swap(true, Ordering::Relaxed);
        // The series of each interface cost memory in the store, so the store
        // records them only after a query asked for them. One total gives no
        // rate, so the first answer holds no interface.
        let interfaces = matches!(
            signal,
            Signal::NetworkRxInterfaces | Signal::NetworkTxInterfaces
        );
        if interfaces {
            self.shared.interfaces.store(true, Ordering::Relaxed);
        }
        self.ready_store(req.now, first_temperature)?;

        let mut store = self
            .shared
            .store
            .lock()
            .map_err(|_| Error::Query("The store of samples is not usable.".into()))?;

        let names = signal.series_names(&store.history);
        let totals = store.totals;
        // Each series of a stack group reads the samples that the first query
        // of the group at this moment read (`Store::end_of_group`). The grid
        // of the range keeps the width of the window.
        let mut last = req.to;
        for name in &names {
            if let Some(group) = stack::group_of(name)
                && let Some(end) = store.end_of_group(group, req.now)
            {
                last = last.min(end);
            }
        }
        let mut series: Vec<(&String, Vec<(Timestamp, f64)>)> = names
            .iter()
            .map(|name| {
                let points =
                    store
                        .history
                        .range_until(name, req.from, req.to, req.max_data_points, last);
                (name, points)
            })
            .collect();
        // An interface that has no sample inside the window leaves the
        // answer, so a panel of groups stops to list it.
        if interfaces {
            series.retain(|(_, points)| !points.is_empty());
        }
        let times = moments_of(series.iter().map(|(_, points)| points.as_slice()));
        let mut fields = Vec::with_capacity(series.len() + 1);

        for (name, points) in &series {
            // A core takes a sample at each moment of the signal. An interface
            // can start or leave inside the window, so each series holds a hole
            // at each moment that it has no sample of.
            let values = values_at(&times, points);
            let mut column = Field::f64(signal.field_name(name), values).with_config(FieldConfig {
                unit: signal.unit().map(str::to_string),
                min: signal.min(),
                max: signal.declared_max(totals),
                ..Default::default()
            });
            let labels = signal.series_labels(name, &self.core_types);
            if !labels.is_empty() {
                // `Field::display_name` writes the labels of a column beside
                // the name of that column, when the configuration holds no
                // name. This data source therefore states the name that a
                // panel draws. A target that holds no pattern then shows the
                // same short name as before.
                column.config.display_name = Some(column.name.clone());
            }
            for (key, value) in labels {
                column = column.with_label(key, value);
            }
            // The points hold the largest sample of each step, so a panel that
            // shows one number takes it from the samples.
            column.reduced = req.reduce.and_then(|step| {
                let until = req.to.min(last);
                let number = store.history.reduce(name, req.from, until, step)?;
                Some((step, number))
            });
            fields.push(column);
        }

        let mut all = vec![Field::time("time", times)];
        all.append(&mut fields);
        Ok(vec![Frame::named(req.query.expr.clone(), all)])
    }

    /// Returns the name of every signal, whatever the query asks for.
    ///
    /// A variable of this data source takes the name of a signal. It does not
    /// take the value of a label, so this method reads no query. The module
    /// comment states that limit.
    ///
    /// The list ends with the query `processes`. A variable can select that
    /// query for a top panel.
    async fn label_values(&self, _query: &str) -> Result<Vec<String>> {
        Ok(query_names().iter().map(|s| (*s).to_string()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::MemoryNumbers;
    use std::time::Instant;
    use thunderbox_core::{Query, Reduce, RelativeTime, TimeRange};

    fn request(expr: &str, now: Timestamp) -> QueryRequest {
        QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: expr.into(),
            },
            &TimeRange {
                from: RelativeTime::Offset(-300_000),
                to: RelativeTime::Now,
            },
            now,
            200,
        )
    }

    fn ask(source: &SysinfoSource, expr: &str, now: Timestamp) -> Result<Vec<Frame>> {
        block_on(source.query(request(expr, now)))
    }

    /// A data source with no collector, and the sampler that fills its store.
    ///
    /// A test takes each sample at a moment of its own, through the same path
    /// as the thread of the collector. The test therefore states every moment,
    /// and no test waits for a clock.
    struct Bench {
        source: SysinfoSource,
        sampler: Sampler,
        staging: History,
    }

    impl Bench {
        fn new() -> Self {
            Self {
                source: SysinfoSource::idle(History::new(), Schedule::Query),
                sampler: Sampler::new(),
                staging: History::new(),
            }
        }

        /// Takes one sample of the machine at the moment `at`.
        fn sample(&mut self, at: Timestamp) {
            self.source
                .shared
                .record(&mut self.sampler, &mut self.staging, at);
        }

        /// Runs one query at the moment `now`.
        fn ask(&self, expr: &str, now: Timestamp) -> Result<Vec<Frame>> {
            ask(&self.source, expr, now)
        }
    }

    /// Returns the time of every sample of one series.
    fn stamps_of(source: &SysinfoSource, name: &str) -> Vec<Timestamp> {
        source
            .shared
            .store
            .lock()
            .unwrap()
            .history
            .range(name, Timestamp::MIN, Timestamp::MAX, u32::MAX)
            .iter()
            .map(|(at, _)| *at)
            .collect()
    }

    /// Returns a data source from the text of a declaration.
    fn declared(text: &str) -> Result<SysinfoSource> {
        let declaration: SourceDecl =
            toml::from_str(text).expect("The test must hold a correct declaration.");
        SysinfoSource::from_declaration(&declaration)
    }

    /// Returns the text of the error that a declaration gives.
    fn error_of(text: &str) -> String {
        declared(text)
            .err()
            .expect("The declaration must give an error.")
            .to_string()
    }

    /// Returns `true` when the store of a data source keeps a sample that is
    /// `age` milliseconds older than the newest sample.
    ///
    /// Each call writes a series of its own, so two calls do not meet.
    fn keeps(source: &SysinfoSource, age: Timestamp) -> bool {
        let name = format!("test.{age}");
        let mut store = source.shared.store.lock().unwrap();
        store.history.push(&name, 0, 1.0);
        store.history.push(&name, age, 2.0);
        store
            .history
            .range(&name, Timestamp::MIN, Timestamp::MAX, u32::MAX)
            .len()
            == 2
    }

    /// Returns `true` while a thread owns the sampler of the store.
    fn store_runs(source: &SysinfoSource) -> bool {
        matches!(*source.store.lock().unwrap(), Part::Running(_))
    }

    /// Returns `true` while a thread owns the sampler of the list of the
    /// processes.
    fn list_runs(source: &SysinfoSource) -> bool {
        matches!(*source.list.lock().unwrap(), Part::Running(_))
    }

    /// The text of each error of the options `collect` and `processes`, for a
    /// value in its TOML form.
    fn schedule_error(option: &str, shown: &str, reason: &str) -> String {
        format!(
            "The dashboard is not correct. the option {option} of a sysinfo source holds \
             {shown}, and the value must be \"query\" or a duration from 250ms to 1m{reason}"
        )
    }

    #[test]
    fn a_declaration_keeps_the_store_file_unless_it_states_store_false() {
        assert!(declared("kind = \"sysinfo\"").unwrap().keeps_store_file());
        assert!(
            declared("kind = \"sysinfo\"\nstore = true")
                .unwrap()
                .keeps_store_file()
        );
        assert!(
            !declared("kind = \"sysinfo\"\nstore = false")
                .unwrap()
                .keeps_store_file(),
            "The field store = false must turn the store file off."
        );
        assert!(SysinfoSource::new().keeps_store_file());
    }

    #[test]
    fn the_option_store_returns_an_error_for_a_value_that_is_not_true_or_false() {
        assert_eq!(
            error_of("kind = \"sysinfo\"\nstore = \"no\""),
            "The dashboard is not correct. the option store of a sysinfo source holds \
             \"no\", and the value must be true or false"
        );
    }

    /// A folder for one test under the temporary folder of the system. The
    /// folder leaves when the value drops.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("thunderbox-sysinfo-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The key of the machine in the tests of the store file.
    const TEST_KEY: &str = "test-machine";

    /// Adds one sample of `cpu` each second from `from` to `to`, with one
    /// value.
    fn fill(source: &SysinfoSource, from: Timestamp, to: Timestamp, value: f64) {
        let mut store = source.shared.store.lock().unwrap();
        for second in from / 1000..=to / 1000 {
            store.history.push("cpu", second * 1000, value);
        }
    }

    /// Returns the values of the column `cpu` of an answer of one hour, with
    /// a budget of `budget` points.
    fn cpu_hour(source: &SysinfoSource, now: Timestamp, budget: u32) -> Vec<Option<f64>> {
        let request = QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: "cpu".into(),
            },
            &TimeRange {
                from: RelativeTime::Offset(-3_600_000),
                to: RelativeTime::Now,
            },
            now,
            budget,
        );
        let frames = block_on(source.query(request)).expect("The query must answer.");
        frames[0].fields[1]
            .values
            .as_f64()
            .expect("The column cpu must hold numbers.")
            .to_vec()
    }

    #[test]
    fn a_chart_draws_a_hole_for_the_time_while_the_program_did_not_run() {
        let scratch = Scratch::new("hole");
        let path = scratch.0.join(store_file_name(TEST_KEY));
        let now = now_ms() / 1000 * 1000;
        // The first program ran from 30 minutes ago to 20 minutes ago.
        let first = SysinfoSource::idle(History::new(), Schedule::Query);
        fill(&first, now - 1_800_000, now - 1_200_000, 50.0);
        assert!(matches!(
            first.open_store_file(&path, TEST_KEY),
            StoreFileState::Kept {
                restored: 0,
                moved: None
            }
        ));
        first.close_store_file();
        // The second program started 5 seconds ago.
        let second = SysinfoSource::idle(History::new(), Schedule::Query);
        fill(&second, now - 5_000, now, 60.0);
        assert_eq!(
            second.open_store_file(&path, TEST_KEY),
            StoreFileState::Kept {
                restored: 601,
                moved: None
            },
            "The second program must read each sample of the first."
        );
        // A budget of 10,000 returns each sample, and a budget of 200 reduces
        // them on a grid.
        for budget in [10_000, 200] {
            let values = cpu_hour(&second, now, budget);
            let last_old = values
                .iter()
                .rposition(|value| *value == Some(50.0))
                .expect("The answer must hold the samples of the first program.");
            let first_new = values
                .iter()
                .position(|value| *value == Some(60.0))
                .expect("The answer must hold the samples of the second program.");
            assert!(
                values[last_old + 1..first_new].contains(&None),
                "A budget of {budget} must hold a hole between the two programs, so the \
                 chart draws no line across the time while no program ran."
            );
        }
        second.close_store_file();
    }

    /// The three signals of the load average.
    const LOADS: [&str; 3] = ["load.1m", "load.5m", "load.15m"];

    /// Writes a store file of version 1 that holds these series.
    fn write_file(path: &Path, series: &[(&str, Vec<(Timestamp, f64)>)]) {
        let samples: Vec<(&str, crate::history::Samples)> = series
            .iter()
            .map(|(name, list)| (*name, list.iter().copied().collect()))
            .collect();
        let refs: Vec<(&str, &crate::history::Samples)> =
            samples.iter().map(|(name, list)| (*name, list)).collect();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        crate::file::write(TEST_KEY, &refs, std::fs::File::create(path).unwrap()).unwrap();
    }

    /// Reads the store file, and returns each series that it holds.
    fn read_file(path: &Path) -> Vec<crate::file::Series> {
        let bytes = std::fs::read(path).unwrap();
        crate::file::decode(&crate::file::decompress(&bytes).unwrap(), TEST_KEY).unwrap()
    }

    /// Returns each sample of one series of the store.
    fn samples_of(source: &SysinfoSource, name: &str) -> Vec<(Timestamp, f64)> {
        source.shared.store.lock().unwrap().history.range(
            name,
            Timestamp::MIN,
            Timestamp::MAX,
            u32::MAX,
        )
    }

    /// A program before ADR 0198 wrote a store file with no series of the load.
    /// The program of the owner of the project runs with such a file.
    #[test]
    fn a_store_file_from_before_the_load_keeps_its_samples_and_the_load_starts_at_the_next_sample()
    {
        let scratch = Scratch::new("before-load");
        let path = scratch.0.join(store_file_name(TEST_KEY));
        let now = now_ms() / 1000 * 1000;
        let old: Vec<(Timestamp, f64)> = (0..600)
            .map(|second| (now - 900_000 + second * 1000, 40.0))
            .collect();
        write_file(&path, &[("cpu", old.clone()), ("memory", old.clone())]);

        let mut bench = Bench::new();
        bench.sampler.load_override = Some(Some([2.5, 2.0, 1.5]));
        assert_eq!(
            bench.source.open_store_file(&path, TEST_KEY),
            StoreFileState::Kept {
                restored: 1_200,
                moved: None
            },
            "The new program must read each sample of the old file."
        );
        bench.sample(now);
        assert_eq!(
            samples_of(&bench.source, "cpu")[..600],
            old[..],
            "The store must keep each sample of the old file."
        );
        for (name, value) in LOADS.into_iter().zip([2.5, 2.0, 1.5]) {
            assert_eq!(
                samples_of(&bench.source, name),
                vec![(now, value)],
                "The series {name} must start at the first sample of the new program, \
                 with no hole and no older sample."
            );
        }
        bench.source.close_store_file();
        let names: Vec<String> = read_file(&path).into_iter().map(|(name, _)| name).collect();
        for name in LOADS {
            assert!(
                names.contains(&name.to_string()),
                "The next store file must hold {name}. {names:?}"
            );
        }
    }

    /// A program before ADR 0198 reads a store file that a newer program
    /// wrote. Such a file holds the series of the load, and the old program
    /// has no signal of that name. This test reads a series that no signal of
    /// this program names, through the same code.
    #[test]
    fn a_store_file_with_a_series_that_no_signal_names_keeps_that_series_and_writes_it_again() {
        let scratch = Scratch::new("unknown-series");
        let path = scratch.0.join(store_file_name(TEST_KEY));
        let now = now_ms() / 1000 * 1000;
        let saved: Vec<(Timestamp, f64)> = (0..60)
            .map(|second| (now - 120_000 + second * 1000, 1.25))
            .collect();
        write_file(
            &path,
            &[("cpu", saved.clone()), ("later.signal", saved.clone())],
        );

        let source = SysinfoSource::idle(History::new(), Schedule::Query);
        assert_eq!(
            source.open_store_file(&path, TEST_KEY),
            StoreFileState::Kept {
                restored: 120,
                moved: None
            },
            "A series with a name that no signal holds must not stop the read."
        );
        assert!(
            ask(&source, "later.signal", now).is_err(),
            "No signal answers that name."
        );
        source.close_store_file();
        let written = read_file(&path);
        let later = written
            .iter()
            .find(|(name, _)| name == "later.signal")
            .expect("The next store file must hold the series again.");
        assert_eq!(
            later.1[..60],
            saved[..],
            "The series must keep each sample."
        );
    }

    #[test]
    fn the_three_signals_of_the_load_answer_the_load_average_of_each_sample() {
        let mut bench = Bench::new();
        bench.sampler.load_override = Some(Some([3.25, 2.5, 1.75]));
        bench.sample(1_000_000);
        bench.sampler.load_override = Some(Some([4.0, 2.75, 1.8]));
        bench.sample(1_001_000);
        for (expr, expected) in LOADS
            .into_iter()
            .zip([[3.25, 4.0], [2.5, 2.75], [1.75, 1.8]])
        {
            let frames = bench
                .ask(expr, 1_001_000)
                .unwrap_or_else(|error| panic!("{expr} must answer. {error}"));
            let (values, config) = only_series(&frames);
            assert_eq!(values, expected.map(Some).to_vec(), "{expr}");
            assert_eq!(
                config.unit, None,
                "The load average is a plain number with no unit. {expr}"
            );
            assert_eq!((config.min, config.max), (Some(0.0), None), "{expr}");
            assert_eq!(frames[0].fields[1].name, expr);
        }
    }

    #[test]
    fn a_system_with_no_load_average_answers_an_empty_series_for_the_load_and_keeps_no_sample() {
        let mut bench = Bench::new();
        bench.sampler.load_override = Some(None);
        bench.sample(1_000_000);
        for expr in LOADS {
            let frames = bench
                .ask(expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
            assert!(
                samples_of(&bench.source, expr).is_empty(),
                "The store must hold a gap for {expr}, and not the value 0."
            );
        }
    }

    #[test]
    fn the_list_of_the_queries_holds_the_three_names_of_the_load() {
        let bench = Bench::new();
        let names = block_on(bench.source.label_values("")).unwrap();
        let error = bench.ask("cheese", 1_000_000).unwrap_err().to_string();
        for name in LOADS {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
            assert!(error.contains(name), "{error}");
        }
    }

    /// The load average is a level, so a step of a reduced answer keeps the
    /// largest sample of the step. A mean would hide a spike that lasts a
    /// few seconds.
    #[test]
    fn a_spike_of_the_load_stays_in_a_reduced_answer_of_one_day() {
        let source = SysinfoSource::idle(History::with_duration(MAX_HISTORY_MS), Schedule::Query);
        let now: Timestamp = 1_767_225_600_000;
        {
            let mut store = source.shared.store.lock().unwrap();
            for second in 1..=86_400 {
                let value = if second == 40_000 { 317.0 } else { 0.5 };
                for name in LOADS {
                    store
                        .history
                        .push(name, now - 86_400_000 + second * 1000, value);
                }
            }
        }
        for expr in LOADS {
            let request = QueryRequest::new(
                Query {
                    source: "machine".into(),
                    expr: expr.into(),
                },
                &TimeRange {
                    from: RelativeTime::Offset(-86_400_000),
                    to: RelativeTime::Now,
                },
                now,
                200,
            );
            let frames = block_on(source.query(request)).expect("The query must answer.");
            let (values, _) = only_series(&frames);
            assert!(values.len() <= 201, "The answer must be reduced. {expr}");
            let largest = values.iter().flatten().fold(f64::MIN, |a, b| a.max(*b));
            assert_eq!(
                largest, 317.0,
                "The spike must stay in the answer of {expr}."
            );
        }
    }

    #[test]
    fn a_second_data_source_on_one_file_keeps_no_file_and_the_drop_lets_the_lock_go() {
        let scratch = Scratch::new("second");
        let path = scratch.0.join(store_file_name(TEST_KEY));
        let first = SysinfoSource::idle(History::new(), Schedule::Query);
        assert!(matches!(
            first.open_store_file(&path, TEST_KEY),
            StoreFileState::Kept { .. }
        ));
        let second = SysinfoSource::idle(History::new(), Schedule::Query);
        assert_eq!(
            second.open_store_file(&path, TEST_KEY),
            StoreFileState::Locked
        );
        drop(first);
        assert!(path.exists(), "The drop must write the file one last time.");
        assert!(matches!(
            second.open_store_file(&path, TEST_KEY),
            StoreFileState::Kept { .. }
        ));
    }

    #[test]
    fn the_fault_of_a_write_reaches_the_caller() {
        let scratch = Scratch::new("write-fault");
        let path = scratch.0.join(store_file_name(TEST_KEY));
        let source = SysinfoSource::idle(History::new(), Schedule::Query);
        assert_eq!(source.store_file_fault(), None);
        source.open_store_file(&path, TEST_KEY);
        // A folder at the place of the temporary file stops the write.
        let mut temp = path.clone().into_os_string();
        temp.push(".tmp");
        std::fs::create_dir_all(&temp).unwrap();
        source.close_store_file();
        assert!(
            source.store_file_fault().is_some(),
            "The data source must report the fault of the last write."
        );
    }

    #[test]
    fn a_declaration_with_no_option_keeps_one_hour_of_history() {
        let source =
            declared("kind = \"sysinfo\"").expect("A declaration with no option must load.");
        assert!(
            keeps(&source, 3_600_000),
            "The default history must keep a sample that is one hour old."
        );
        assert!(
            !keeps(&source, 3_600_001),
            "The default history must drop a sample that is more than one hour old."
        );
    }

    #[test]
    fn a_new_data_source_keeps_one_hour_of_history() {
        let source = SysinfoSource::new();
        assert!(
            keeps(&source, 3_600_000),
            "A new data source must keep a sample that is one hour old."
        );
        assert!(
            !keeps(&source, 3_600_001),
            "A new data source must drop a sample that is more than one hour old."
        );
    }

    #[test]
    fn a_declaration_gives_the_store_the_history_that_it_states() {
        for (text, ms) in [("30m", 1_800_000), ("4h", 14_400_000), ("90s", 90_000)] {
            let source = declared(&format!("kind = \"sysinfo\"\nhistory = \"{text}\""))
                .expect("The declaration must load.");
            assert!(
                keeps(&source, ms),
                "A history of {text} must keep a sample of that age."
            );
            assert!(
                !keeps(&source, ms + 1),
                "A history of {text} must drop an older sample."
            );
        }
    }

    #[test]
    fn the_option_history_accepts_each_end_of_its_range() {
        for (text, ms) in [("1m", 60_000), ("24h", 86_400_000)] {
            let source = declared(&format!("kind = \"sysinfo\"\nhistory = \"{text}\""))
                .expect("Each end of the range must load.");
            assert!(
                keeps(&source, ms),
                "A history of {text} must keep a sample of that age."
            );
            assert!(
                !keeps(&source, ms + 1),
                "A history of {text} must drop an older sample."
            );
        }
    }

    #[test]
    fn the_option_history_returns_an_error_for_a_duration_below_one_minute() {
        assert_eq!(
            error_of("kind = \"sysinfo\"\nhistory = \"59999ms\""),
            "The dashboard is not correct. the option history of a sysinfo source holds \
             \"59999ms\", and the value must be a duration from 1m to 24h"
        );
    }

    #[test]
    fn the_option_history_returns_an_error_for_a_duration_above_24_hours() {
        assert_eq!(
            error_of("kind = \"sysinfo\"\nhistory = \"86400001ms\""),
            "The dashboard is not correct. the option history of a sysinfo source holds \
             \"86400001ms\", and the value must be a duration from 1m to 24h"
        );
    }

    #[test]
    fn the_option_history_returns_an_error_for_a_text_that_is_not_a_duration() {
        assert_eq!(
            error_of("kind = \"sysinfo\"\nhistory = \"soon\""),
            "The dashboard is not correct. the option history of a sysinfo source holds \
             \"soon\", and the value must be a duration from 1m to 24h. The text does not \
             start with a whole number."
        );
        assert_eq!(
            error_of("kind = \"sysinfo\"\nhistory = \"60\""),
            "The dashboard is not correct. the option history of a sysinfo source holds \
             \"60\", and the value must be a duration from 1m to 24h. The text holds no \
             unit. The known units are ms, s, m, h, d, and w."
        );
    }

    #[test]
    fn the_option_history_returns_an_error_for_a_value_that_is_not_a_text() {
        assert_eq!(
            error_of("kind = \"sysinfo\"\nhistory = 60"),
            "The dashboard is not correct. the option history of a sysinfo source holds \
             60, and the value must be a duration from 1m to 24h"
        );
    }

    #[test]
    fn a_declaration_with_another_option_returns_an_error() {
        let expected = "The dashboard is not correct. a sysinfo source has no option \
                        \"interval\"; it takes history, collect, processes, and store";
        assert_eq!(error_of("kind = \"sysinfo\"\ninterval = \"1s\""), expected);
        assert_eq!(
            error_of("kind = \"sysinfo\"\nhistory = \"1h\"\ninterval = \"1s\""),
            expected,
            "A correct history must not hide another option."
        );
        assert_eq!(
            error_of("kind = \"sysinfo\"\ncollect = \"2s\"\ninterval = \"1s\""),
            expected,
            "A correct collection must not hide another option."
        );
        assert_eq!(
            error_of("kind = \"sysinfo\"\nprocesses = \"query\"\ninterval = \"1s\""),
            expected,
            "A correct schedule of the processes must not hide another option."
        );
    }

    #[test]
    fn a_declaration_with_no_option_collects_each_second_and_takes_a_list_each_2_seconds() {
        for source in [
            declared("kind = \"sysinfo\"").expect("A declaration with no option must load."),
            SysinfoSource::new(),
        ] {
            assert_eq!(
                source.collect_schedule(),
                Schedule::Every(Duration::from_secs(1)),
                "The default collection is one sample each second."
            );
            assert_eq!(
                source.processes_schedule(),
                Schedule::Every(Duration::from_secs(2)),
                "The default list of the processes is one list each 2 seconds."
            );
        }
    }

    #[test]
    fn a_declaration_gives_each_part_the_schedule_that_it_states() {
        for (text, schedule) in [
            ("\"query\"", Schedule::Query),
            ("\"500ms\"", Schedule::Every(Duration::from_millis(500))),
            ("\"2s\"", Schedule::Every(Duration::from_secs(2))),
            ("\"30s\"", Schedule::Every(Duration::from_secs(30))),
        ] {
            let source = declared(&format!("kind = \"sysinfo\"\ncollect = {text}"))
                .expect("The declaration must load.");
            assert_eq!(source.collect_schedule(), schedule, "collect = {text}");
            let source = declared(&format!("kind = \"sysinfo\"\nprocesses = {text}"))
                .expect("The declaration must load.");
            assert_eq!(source.processes_schedule(), schedule, "processes = {text}");
        }
    }

    #[test]
    fn the_options_collect_and_processes_accept_each_end_of_their_range() {
        for option in ["collect", "processes"] {
            for (text, ms) in [("250ms", 250), ("1m", 60_000)] {
                let source = declared(&format!("kind = \"sysinfo\"\n{option} = \"{text}\""))
                    .expect("Each end of the range must load.");
                let schedule = if option == "collect" {
                    source.collect_schedule()
                } else {
                    source.processes_schedule()
                };
                assert_eq!(
                    schedule,
                    Schedule::Every(Duration::from_millis(ms)),
                    "{option} = {text}"
                );
            }
        }
    }

    #[test]
    fn the_options_collect_and_processes_return_an_error_for_a_duration_below_250_ms() {
        for option in ["collect", "processes"] {
            assert_eq!(
                error_of(&format!("kind = \"sysinfo\"\n{option} = \"249ms\"")),
                schedule_error(option, "\"249ms\"", "")
            );
        }
        assert_eq!(
            error_of("kind = \"sysinfo\"\ncollect = \"249ms\""),
            "The dashboard is not correct. the option collect of a sysinfo source holds \
             \"249ms\", and the value must be \"query\" or a duration from 250ms to 1m"
        );
    }

    #[test]
    fn the_options_collect_and_processes_return_an_error_for_a_duration_above_one_minute() {
        for option in ["collect", "processes"] {
            assert_eq!(
                error_of(&format!("kind = \"sysinfo\"\n{option} = \"60001ms\"")),
                schedule_error(option, "\"60001ms\"", "")
            );
        }
        assert_eq!(
            error_of("kind = \"sysinfo\"\nprocesses = \"60001ms\""),
            "The dashboard is not correct. the option processes of a sysinfo source holds \
             \"60001ms\", and the value must be \"query\" or a duration from 250ms to 1m"
        );
    }

    #[test]
    fn the_options_collect_and_processes_return_an_error_for_a_text_that_is_not_a_duration() {
        for option in ["collect", "processes"] {
            assert_eq!(
                error_of(&format!("kind = \"sysinfo\"\n{option} = \"often\"")),
                schedule_error(
                    option,
                    "\"often\"",
                    ". The text does not start with a whole number."
                )
            );
            assert_eq!(
                error_of(&format!("kind = \"sysinfo\"\n{option} = \"1\"")),
                schedule_error(
                    option,
                    "\"1\"",
                    ". The text holds no unit. The known units are ms, s, m, h, d, and w."
                )
            );
            assert_eq!(
                error_of(&format!("kind = \"sysinfo\"\n{option} = \"Query\"")),
                schedule_error(
                    option,
                    "\"Query\"",
                    ". The text does not start with a whole number."
                ),
                "The mode query takes the text in lowercase alone."
            );
        }
    }

    #[test]
    fn the_options_collect_and_processes_return_an_error_for_a_value_that_is_not_a_text() {
        for option in ["collect", "processes"] {
            assert_eq!(
                error_of(&format!("kind = \"sysinfo\"\n{option} = 1")),
                schedule_error(option, "1", "")
            );
        }
        assert_eq!(
            error_of("kind = \"sysinfo\"\nprocesses = 2"),
            "The dashboard is not correct. the option processes of a sysinfo source holds \
             2, and the value must be \"query\" or a duration from 250ms to 1m"
        );
    }

    /// The mode `query` of the store keeps the rule before ADR 0171: a query
    /// takes a sample, no thread runs, and two queries within the gap share
    /// one sample.
    #[test]
    fn in_the_mode_query_a_query_takes_a_sample_and_no_thread_starts() {
        let source = declared("kind = \"sysinfo\"\ncollect = \"query\"")
            .expect("The declaration must load.");
        assert!(
            stamps_of(&source, "cpu").is_empty(),
            "In the mode query, the constructor takes no sample."
        );
        // A gap of one minute holds the rule on any machine.
        if let Part::Idle(store) = &mut *source.store.lock().unwrap() {
            store.gap = Duration::from_secs(60);
        }
        ask(&source, "cpu", 1_000_000).expect("The query must answer.");
        assert_eq!(
            stamps_of(&source, "cpu"),
            vec![1_000_000],
            "The query must take a sample with its own moment."
        );
        ask(&source, "cpu", 1_000_100).expect("The query must answer.");
        assert_eq!(
            stamps_of(&source, "cpu"),
            vec![1_000_000],
            "A second query within the gap must take no sample."
        );
        assert!(!store_runs(&source), "No thread may run in the mode query.");
        assert_eq!(
            Arc::strong_count(&source.shared),
            1,
            "No thread may hold the store in the mode query."
        );
    }

    /// The first query of a temperature in the mode `query` reads the sensors
    /// at once, so its answer holds a point, as before ADR 0171.
    #[test]
    fn in_the_mode_query_the_first_query_of_a_temperature_takes_a_sample_at_once() {
        let source = declared("kind = \"sysinfo\"\ncollect = \"query\"")
            .expect("The declaration must load.");
        if let Part::Idle(store) = &mut *source.store.lock().unwrap() {
            store.gap = Duration::from_secs(60);
        }
        ask(&source, "cpu", 1_000_000).expect("The query must answer.");
        let frames = ask(&source, "temperature.cores", 1_000_001).expect("The query must answer.");
        let (times, _) = frames[0].time_series().expect("The frame must hold data.");
        assert_eq!(
            times.to_vec(),
            vec![1_000_001],
            "The first query of a temperature must take a sample within the gap."
        );
        ask(&source, "temperature.cores", 1_000_002).expect("The query must answer.");
        assert_eq!(
            stamps_of(&source, "cpu"),
            vec![1_000_000, 1_000_001],
            "A later query of a temperature keeps the gap."
        );
    }

    #[test]
    fn in_the_mode_query_a_query_of_the_processes_takes_a_list_and_no_thread_starts() {
        let source = declared("kind = \"sysinfo\"\nprocesses = \"query\"")
            .expect("The declaration must load.");
        let frames = ask(&source, PROCESSES, 1_000_000).expect("The query must answer.");
        assert!(
            !frames[0].is_empty(),
            "The query must take a list, and the list holds this process."
        );
        assert!(
            !list_runs(&source),
            "No thread may own the list in the mode query."
        );
        assert!(
            !store_runs(&source),
            "The list must start no thread of the store."
        );
    }

    /// In the mode of an interval, the thread takes each list. A query that
    /// took a list would show rows here, because no thread runs in this test.
    #[test]
    fn in_the_mode_of_an_interval_a_query_of_the_processes_takes_no_list() {
        let source = SysinfoSource::idle(History::new(), DEFAULT_PROCESSES);
        let frames = ask(&source, PROCESSES, 1_000_000).expect("The query must answer.");
        assert!(
            frames[0].is_empty(),
            "The query must read the last list, and the thread has given none."
        );
    }

    #[test]
    fn in_the_mode_of_an_interval_a_query_of_the_processes_reads_the_last_list() {
        let source = SysinfoSource::idle(History::new(), DEFAULT_PROCESSES);
        let mut sampler = ProcessSampler::new();
        source.shared.record_processes(&mut sampler, 999_800);
        let frames = ask(&source, PROCESSES, 1_000_000).expect("The query must answer.");
        assert!(
            !frames[0].is_empty(),
            "The query must show the list that the thread gave."
        );
    }

    #[test]
    fn the_first_query_of_the_processes_starts_the_thread_of_the_list_and_no_thread_of_the_store() {
        let source = SysinfoSource::new();
        ask(&source, PROCESSES, now_ms()).expect("The query must answer.");
        assert!(
            list_runs(&source),
            "The first query of the processes must start the thread of the list."
        );
        assert!(
            !store_runs(&source),
            "The list of the processes reads no store, so its query must start no thread of the store."
        );
    }

    #[test]
    fn a_new_data_source_holds_one_sample_and_runs_no_thread() {
        let source = SysinfoSource::new();
        assert_eq!(
            stamps_of(&source, "cpu").len(),
            1,
            "The constructor must take the first sample, so the first query gets a point."
        );
        assert!(
            !store_runs(&source) && !list_runs(&source),
            "No thread may run before the first query."
        );
    }

    #[test]
    fn the_first_query_of_a_signal_starts_the_collector() {
        let source = SysinfoSource::new();
        let frames = ask(&source, "cpu", now_ms()).expect("The query must answer.");
        assert_eq!(
            frames[0].len(),
            1,
            "The first answer must hold the sample of the constructor."
        );
        assert!(
            store_runs(&source),
            "The first query of a signal must start the thread."
        );
        assert!(
            !list_runs(&source),
            "A query of a signal must start no thread of the list."
        );
    }

    #[test]
    fn the_collector_stops_when_the_data_source_is_dropped() {
        // An interval of one minute puts each thread in a wait of up to one
        // minute. The drop must end that wait, and not wait for the next
        // sample.
        let minute = Schedule::Every(Duration::from_secs(60));
        let source = SysinfoSource::with_options(History::new(), minute, minute);
        ask(&source, "cpu", now_ms()).expect("The query must answer.");
        ask(&source, PROCESSES, now_ms()).expect("The query must answer.");
        assert!(
            store_runs(&source) && list_runs(&source),
            "The first queries must start both threads."
        );
        let shared = Arc::downgrade(&source.shared);
        let start = Instant::now();
        drop(source);
        assert!(
            shared.upgrade().is_none(),
            "Each thread must end before the drop returns."
        );
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "The drop must end the wait of the thread at once. It took {:?}.",
            start.elapsed()
        );
    }

    /// Asks the query `expr` until it returns an error, for 5 seconds at most.
    ///
    /// The interval of [`fast_source`] is 250 ms, so the thread meets its
    /// panic long before that limit.
    fn first_error(source: &SysinfoSource, expr: &str) -> Option<String> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Err(error) = ask(source, expr, now_ms()) {
                return Some(error.to_string());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    /// Returns a data source whose two threads read the machine each 250 ms.
    fn fast_source() -> SysinfoSource {
        let fast = Schedule::Every(MIN_SAMPLE_GAP);
        SysinfoSource::with_options(History::new(), fast, fast)
    }

    #[test]
    fn each_query_of_a_signal_returns_an_error_after_the_thread_of_the_store_panicked() {
        let source = fast_source();
        ask(&source, "cpu", now_ms()).expect("The first query must answer.");
        source.shared.panics.store(true, Ordering::Relaxed);
        let expected = "The data source returned an error. The thread thunderbox-sysinfo \
                        stopped after a panic, and it takes no more samples. Start the \
                        program again.";
        assert_eq!(
            first_error(&source, "cpu").as_deref(),
            Some(expected),
            "A query must not answer with old samples after the thread stopped."
        );
        // A thread that started again would now take samples with no panic.
        source.shared.panics.store(false, Ordering::Relaxed);
        for expr in ["cpu", "memory"] {
            assert_eq!(
                ask(&source, expr, now_ms())
                    .err()
                    .map(|error| error.to_string())
                    .as_deref(),
                Some(expected),
                "Each later query must return the same error, and no thread may start again."
            );
        }
        ask(&source, PROCESSES, now_ms()).expect("The other thread must still answer.");
    }

    #[test]
    fn each_query_of_the_processes_returns_an_error_after_the_thread_of_the_list_panicked() {
        let source = fast_source();
        ask(&source, PROCESSES, now_ms()).expect("The first query must answer.");
        source.shared.panics.store(true, Ordering::Relaxed);
        let expected = "The data source returned an error. The thread thunderbox-processes \
                        stopped after a panic, and it takes no more samples. Start the \
                        program again.";
        assert_eq!(
            first_error(&source, PROCESSES).as_deref(),
            Some(expected),
            "A query must not answer with an old list after the thread stopped."
        );
        source.shared.panics.store(false, Ordering::Relaxed);
        assert_eq!(
            ask(&source, PROCESSES, now_ms())
                .err()
                .map(|error| error.to_string())
                .as_deref(),
            Some(expected),
            "Each later query must return the same error, and no thread may start again."
        );
        ask(&source, "cpu", now_ms()).expect("The other thread must still answer.");
    }

    #[test]
    fn a_query_takes_no_sample() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        for now in [1_000_000, 1_005_000, 1_060_000] {
            let frames = bench.ask("cpu", now).expect("The query must answer.");
            let (times, _) = frames[0].time_series().expect("The frame must hold data.");
            assert_eq!(
                times.to_vec(),
                vec![1_000_000],
                "The answer must hold the sample of the store, and no sample of the query."
            );
        }
        assert_eq!(
            stamps_of(&bench.source, "cpu"),
            vec![1_000_000],
            "Three queries must leave the store as it was."
        );
    }

    /// Returns a data source whose store holds one hour of `cpu`, `cpu.user`,
    /// and `cpu.system`, with one sample each second up to `NOW`.
    fn source_of_one_hour() -> SysinfoSource {
        let bench = Bench::new();
        let mut store = bench.source.shared.store.lock().unwrap();
        for i in 0..=3_600_i64 {
            // Each minute holds one low sample of 1 and one peak of 90.
            let value = match i % 60 {
                20 => 1.0,
                40 => 90.0,
                _ => 10.0 + (i % 7) as f64,
            };
            let at = 10_000_000 - 3_600_000 + i * 1_000;
            store.history.push("cpu", at, value);
            store.history.push("cpu.user", at, value / 2.0);
            store.history.push("cpu.system", at, 40.0 - value / 4.0);
            // Some moments hold a second sample, and some hold a hole.
            let second = match i % 50 {
                10 => 70.0,
                20 => 5.0,
                30 => f64::NAN,
                _ => continue,
            };
            for name in ["cpu", "cpu.user", "cpu.system"] {
                store.history.push(name, at, second);
            }
        }
        drop(store);
        bench.source
    }

    /// Returns the one series of `expr` over one hour with a point limit, for a
    /// panel that reduces it with `reduce`.
    fn hour_of(source: &SysinfoSource, expr: &str, reduce: Option<Reduce>, points: u32) -> Field {
        let hour = TimeRange {
            from: RelativeTime::Offset(-3_600_000),
            to: RelativeTime::Now,
        };
        let query = request(expr, 0).query;
        let request = QueryRequest {
            reduce,
            ..QueryRequest::new(query, &hour, 10_000_000, points)
        };
        let frames = block_on(source.query(request)).expect("The query must answer.");
        frames[0]
            .numeric_fields()
            .next()
            .expect("One series.")
            .clone()
    }

    #[test]
    fn a_reduction_reads_each_sample_of_the_window_at_each_point_limit() {
        let source = source_of_one_hour();
        for expr in ["cpu", "cpu.user", "cpu.system"] {
            for step in [
                Reduce::Last,
                Reduce::First,
                Reduce::Min,
                Reduce::Max,
                Reduce::Mean,
                Reduce::Sum,
                Reduce::Count,
            ] {
                // This limit is larger than the count of the samples, so the
                // answer holds each sample.
                let whole = hour_of(&source, expr, None, 10_000);
                let of_each_sample = step.apply(whole.values.as_f64().unwrap());
                for points in [1, 40, 80, 1_000, 10_000] {
                    assert_eq!(
                        hour_of(&source, expr, Some(step), points).reduce(step),
                        of_each_sample,
                        "The step {} of {expr} at {points} points.",
                        step.name()
                    );
                }
            }
        }
        let number = |step| hour_of(&source, "cpu", Some(step), 40).reduce(step);
        assert_eq!(number(Reduce::Min), Some(1.0));
        assert_eq!(number(Reduce::Count), Some(3_601.0));
    }

    #[test]
    fn a_reduction_leaves_the_points_of_the_answer_as_they_are() {
        let source = source_of_one_hour();
        for expr in ["cpu", "cpu.user"] {
            let chart = hour_of(&source, expr, None, 40);
            let panel = hour_of(&source, expr, Some(Reduce::Min), 40);
            assert_eq!(chart.reduced, None, "A chart asks for no number.");
            assert_eq!(panel.values, chart.values, "{expr}");
        }
    }

    #[test]
    fn a_reduction_of_a_stack_group_reads_the_samples_of_the_first_query_of_the_moment() {
        let source = source_of_one_hour();
        let now = 10_001_000;
        let last_of = |expr: &str| {
            let request = QueryRequest {
                reduce: Some(Reduce::Last),
                ..request(expr, now)
            };
            let frames = block_on(source.query(request)).expect("The query must answer.");
            frames[0].numeric_fields().next()?.reduce(Reduce::Last)
        };
        assert_eq!(last_of("cpu.user"), Some(6.0));
        // The collector adds a sample between the two queries of one refresh.
        for name in ["cpu.user", "cpu.system"] {
            let mut store = source.shared.store.lock().unwrap();
            store.history.push(name, now, 99.0);
        }
        assert_eq!(last_of("cpu.system"), Some(37.0));
    }

    #[test]
    fn a_request_at_the_limits_of_the_number_gets_an_answer() {
        // The fields of a request are public, so a caller can state any number.
        // The data source must answer, and it must not panic.
        let source = SysinfoSource::new();
        for expr in [
            "cpu",
            "memory",
            "network.rx",
            "temperature.cores",
            PROCESSES,
        ] {
            for now in [i64::MAX, i64::MIN, 0] {
                for (from, to) in [(i64::MIN, i64::MAX), (i64::MAX, i64::MIN), (0, 0)] {
                    let request = QueryRequest {
                        query: Query {
                            source: "machine".into(),
                            expr: expr.into(),
                        },
                        from,
                        to,
                        now,
                        step_ms: i64::MAX,
                        max_data_points: u32::MAX,
                        reduce: None,
                    };
                    block_on(source.query(request)).expect("The query must answer.");
                }
            }
        }
    }

    /// A person can move the range one hour into the past. A sample must still
    /// carry the moment when the machine produced it. The store would
    /// otherwise hold its samples out of order, and a chart would draw a line
    /// that jumps backwards.
    #[test]
    fn a_sample_carries_the_present_moment_and_not_the_end_of_the_range() {
        let before = now_ms();
        let source = SysinfoSource::new();
        let past = TimeRange {
            from: RelativeTime::Absolute(before - 3_600_000),
            to: RelativeTime::Absolute(before - 3_540_000),
        };
        let request = QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: "cpu".into(),
            },
            &past,
            before,
            200,
        );
        block_on(source.query(request)).expect("The query must answer.");
        let after = now_ms();

        let stamps = stamps_of(&source, "cpu");
        assert!(!stamps.is_empty(), "The store must hold the first sample.");
        assert!(
            stamps.windows(2).all(|pair| pair[0] < pair[1]),
            "The store must stay in order. {stamps:?}"
        );
        assert!(
            stamps
                .iter()
                .all(|at| (before..=after + crate::collect::LEAD_MS).contains(at)),
            "Each sample must carry the moment of the machine. {stamps:?}"
        );
    }

    /// The store holds nothing from before its oldest sample. A window in the
    /// past therefore returns no point, and the panel then reports that it has
    /// no data.
    #[test]
    fn a_window_that_the_store_does_not_cover_returns_no_point() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let past = TimeRange {
            from: RelativeTime::Absolute(0),
            to: RelativeTime::Absolute(60_000),
        };
        let request = QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: "cpu".into(),
            },
            &past,
            1_000_000,
            200,
        );
        let frames = block_on(bench.source.query(request)).expect("The query must answer.");
        assert!(
            frames[0].is_empty(),
            "This data source holds nothing from that window."
        );
    }

    #[test]
    fn a_query_of_the_cpu_reads_no_sensor() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        bench
            .ask("cpu.cores", 1_000_000)
            .expect("The query must answer.");
        bench.ask("cpu", 1_000_000).expect("The query must answer.");
        bench.sample(1_001_000);
        assert!(
            !bench.sampler.reads_sensors(),
            "A dashboard with no temperature query must not read the sensors."
        );
        assert!(
            bench
                .source
                .shared
                .store
                .lock()
                .unwrap()
                .history
                .names_with_prefix("temperature.core.")
                .is_empty()
        );
    }

    /// A query takes no sample, so the query of a temperature asks the
    /// collector for the sensors. The next sample reads them.
    #[test]
    fn a_query_of_the_temperature_asks_the_collector_for_the_sensors() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let first = bench
            .ask("temperature.cores", 1_000_000)
            .expect("The query must answer.");
        assert!(
            first[0].is_empty(),
            "The first answer holds no point, because the query takes no sample."
        );
        assert!(
            !bench.sampler.reads_sensors(),
            "The query must not read the sensors itself."
        );
        bench.sample(1_001_000);
        assert!(
            bench.sampler.reads_sensors(),
            "The sample after the query must read the sensors."
        );
        let frames = bench
            .ask("temperature.cores", 1_001_000)
            .expect("The query must answer.");
        let cores = bench
            .ask("cpu.cores", 1_001_000)
            .expect("The query must answer.");
        let (_, cpu) = cores[0].time_series().unwrap();
        let (times, heat) = frames[0].time_series().unwrap();
        assert_eq!(heat.len(), cpu.len(), "One series for each core.");
        assert_eq!(times.len(), 1, "The answer must hold one point.");
        for (core, (cpu, heat)) in cpu.iter().zip(&heat).enumerate() {
            assert_eq!(heat.config.unit.as_deref(), Some("celsius"));
            assert_eq!(heat.labels, cpu.labels, "Core {core}: the labels differ.");
        }
    }

    #[test]
    fn a_number_that_is_not_a_number_becomes_a_hole_of_the_answer() {
        let points = [(1_000, 5.0), (2_000, f64::NAN), (3_000, 7.0)];
        assert_eq!(
            values_at(&[1_000, 2_000, 3_000], &points),
            vec![Some(5.0), None, Some(7.0)],
            "The store holds a hole as a number that is not a number."
        );
    }

    /// The first query of `temperature.cores` takes a sample at once. The
    /// program sends that query in its first set of queries, and another query
    /// of that set already took a sample at the same moment. Each series that
    /// the second sample writes then holds two samples at one moment. ADR 0172
    /// in `docs/contributor/adr` records the fault that this test holds.
    #[test]
    fn two_samples_at_one_moment_keep_each_later_value_of_the_answer() {
        let points = [(1_000, 5.0), (1_000, 5.0), (2_000, 7.0), (3_000, 8.0)];
        assert_eq!(
            values_at(&[1_000, 2_000, 3_000], &points),
            vec![Some(5.0), Some(7.0), Some(8.0)],
            "Each moment after the two samples must keep its value."
        );
    }

    /// A moment that holds several samples gives the largest of them, as a
    /// step of the grid of time does.
    #[test]
    fn a_moment_with_two_samples_gives_the_larger_sample() {
        for points in [[(1_000, 5.0), (1_000, 6.0)], [(1_000, 6.0), (1_000, 5.0)]] {
            assert_eq!(
                values_at(&[1_000], &points),
                vec![Some(6.0)],
                "The moment must give the larger sample. {points:?}"
            );
        }
    }

    #[test]
    fn a_hole_at_a_moment_with_two_samples_never_wins_over_a_number() {
        for points in [
            [(1_000, f64::NAN), (1_000, 5.0)],
            [(1_000, 5.0), (1_000, f64::NAN)],
        ] {
            assert_eq!(
                values_at(&[1_000], &points),
                vec![Some(5.0)],
                "The number must win over the hole. {points:?}"
            );
        }
        assert_eq!(
            values_at(&[1_000], &[(1_000, f64::NAN), (1_000, f64::NAN)]),
            vec![None],
            "A moment that holds holes alone must stay a hole."
        );
    }

    #[test]
    fn a_sample_at_a_moment_that_the_answer_does_not_hold_stops_no_later_value() {
        let points = [(1_000, 1.0), (2_000, 2.0), (3_000, 3.0)];
        assert_eq!(
            values_at(&[2_000, 3_000], &points),
            vec![Some(2.0), Some(3.0)],
            "The sample at 1 second must not hide the later samples."
        );
    }

    #[test]
    fn an_unknown_signal_returns_an_error_that_lists_the_signals() {
        let error = Bench::new()
            .ask("cheese", 1_000_000)
            .unwrap_err()
            .to_string();
        assert!(error.contains("cheese"), "The message is wrong. {error}");
        assert!(
            error.contains("cpu.cores"),
            "The message must list the signals. {error}"
        );
        assert!(
            error.contains("processes"),
            "The message must list the query of the processes. {error}"
        );
    }

    #[test]
    fn a_query_of_the_processes_returns_one_row_for_each_process() {
        let bench = Bench::new();
        let frames = bench
            .ask(" processes ", 1_000_000)
            .expect("The query must answer.");
        assert_eq!(frames.len(), 1, "The list of processes is one frame.");
        let frame = &frames[0];
        assert!(!frame.is_empty(), "A machine runs at least one process.");
        assert!(
            frame.time_field().is_none(),
            "A row describes a process and not a moment."
        );
        assert_eq!(
            frame.numeric_fields().next().map(|f| f.name.as_str()),
            Some("cpu"),
            "A top panel that names no column takes the first column of numbers."
        );
    }

    /// A list of processes reads no store. A query of that list must therefore
    /// leave the store as it was. A dashboard that shows only that list then
    /// pays for no other sample.
    #[test]
    fn a_query_of_the_processes_takes_no_sample_of_the_store() {
        let bench = Bench::new();
        bench
            .ask("processes", 1_000_000)
            .expect("The query must answer.");
        assert!(
            stamps_of(&bench.source, "cpu").is_empty(),
            "The query of the processes must take no sample of the processor."
        );
    }

    /// The window of the default dashboard ends at the present moment. A window
    /// that a person moved one hour into the past holds no list of processes.
    #[test]
    fn a_window_in_the_past_returns_no_process() {
        let bench = Bench::new();
        let past = TimeRange {
            from: RelativeTime::Absolute(1_000_000 - 3_600_000),
            to: RelativeTime::Absolute(1_000_000 - 3_540_000),
        };
        let request = QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: "processes".into(),
            },
            &past,
            1_000_000,
            200,
        );
        let frames = block_on(bench.source.query(request)).expect("The query must answer.");
        assert!(
            frames[0].is_empty(),
            "This data source keeps no list of processes from the past."
        );
    }

    #[test]
    fn a_query_of_the_processor_returns_a_frame_that_a_panel_can_draw() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let frames = bench.ask("cpu", 1_000_000).expect("The query must answer.");
        let frame = &frames[0];
        let (times, numbers) = frame
            .time_series()
            .expect("A panel needs one time column and one number column.");
        assert_eq!(times.len(), 1, "The store holds one sample.");
        assert_eq!(numbers.len(), 1);
        assert_eq!(numbers[0].config.unit.as_deref(), Some("percent"));
    }

    #[test]
    fn the_share_of_the_processor_stays_between_zero_and_one_hundred() {
        let mut bench = Bench::new();
        let mut now = 1_000_000;
        bench.sample(now);
        for _ in 0..4 {
            // The machine needs time between two reads to measure a share.
            std::thread::sleep(MIN_SAMPLE_GAP);
            now += 300;
            bench.sample(now);
            let frames = bench.ask("cpu", now).expect("The query must answer.");
            let (_, numbers) = frames[0].time_series().expect("The frame must hold data.");
            for value in numbers[0].values.as_f64().unwrap().iter().flatten() {
                assert!(
                    (0.0..=100.0).contains(value),
                    "The value is outside the range. {value}"
                );
            }
        }
    }

    #[test]
    fn the_cores_signal_returns_one_series_for_each_core() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let frames = bench
            .ask("cpu.cores", 1_000_000)
            .expect("The query must answer.");
        let count = frames[0].numeric_fields().count();
        assert!(count >= 1, "The machine must report at least one core.");
        assert_eq!(
            count,
            cores_reported(&bench.source),
            "Each core must have its own series."
        );
    }

    /// The second duty of a data source is one label for each property that
    /// separates one series from another. The position of the core is that
    /// property here.
    #[test]
    fn each_column_of_the_cores_signal_carries_the_position_of_its_core() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let frames = bench
            .ask("cpu.cores", 1_000_000)
            .expect("The query must answer.");
        for column in frames[0].numeric_fields() {
            assert_eq!(
                column.labels.get("core").map(String::as_str),
                Some(column.name.as_str()),
                "Each column must carry the position of its own core."
            );
        }
    }

    /// The two queries give a core the same type, so a grid that joins them can
    /// read the label from each one.
    #[test]
    fn each_column_of_a_core_carries_the_letter_of_its_type() {
        let mut source = SysinfoSource::idle(History::new(), DEFAULT_PROCESSES);
        source.core_types = vec![
            Some(CoreType::Efficiency),
            Some(CoreType::Performance),
            None,
        ];
        {
            let mut store = source.shared.store.lock().unwrap();
            for core in 0..3 {
                store
                    .history
                    .push(&format!("cpu.core.{core}"), 1_000_000, 1.0);
                store
                    .history
                    .push(&format!("temperature.core.{core}"), 1_000_000, 50.0);
            }
        }
        for expr in ["cpu.cores", "temperature.cores"] {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
            let names: Vec<_> = frames[0]
                .numeric_fields()
                .map(|column| {
                    (
                        column.labels["core_type"].as_str(),
                        column.labels["core"].as_str(),
                        column.display_name(),
                    )
                })
                .collect();
            let want = [("E", "0"), ("P", "1"), ("C", "2")]
                .map(|(letter, core)| (letter, core, core.to_string()));
            assert_eq!(names, want, "{expr}");
        }
    }

    /// The constructor reads the types, and it reads one for each core.
    #[test]
    fn a_new_data_source_holds_one_type_for_each_core() {
        let source = SysinfoSource::new();
        let numbers = Sampler::new().core_numbers();
        assert_eq!(source.core_types, core_types::read(&numbers));
        assert_eq!(source.core_types.len(), numbers.len());
    }

    /// A label would otherwise reach the name that a panel draws.
    /// `Field::display_name` writes `0{core="0"}` for a column that carries a
    /// label and no display name. This data source states the short name, so a
    /// target that holds no pattern draws the same name as before.
    #[test]
    fn a_column_of_a_core_shows_the_short_name_that_it_showed_before() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let frames = bench
            .ask("cpu.cores", 1_000_000)
            .expect("The query must answer.");
        for column in frames[0].numeric_fields() {
            assert_eq!(
                column.display_name(),
                column.name,
                "A person who states no pattern must read the short name."
            );
        }
    }

    #[test]
    fn a_column_of_a_signal_that_returns_one_series_carries_no_label() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        for expr in [
            "cpu",
            "cpu.user",
            "cpu.system",
            "load.1m",
            "load.5m",
            "load.15m",
            "memory",
            "memory.bytes",
            "memory.cache",
            "memory.free",
            "memory.apps",
            "memory.wired",
            "memory.compressed",
            "swap",
            "swap.bytes",
            "swap.in",
            "swap.out",
            "memory.pressure",
            "network.rx",
            "network.tx",
        ] {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            for column in frames[0].numeric_fields() {
                assert!(
                    column.labels.is_empty(),
                    "A label must separate two series. This signal returns one. {expr}"
                );
                assert!(
                    column.config.display_name.is_none(),
                    "A column that carries no label needs no display name. {expr}"
                );
            }
        }
    }

    /// Returns the count of the cores that the machine reported.
    fn cores_reported(source: &SysinfoSource) -> usize {
        source
            .shared
            .store
            .lock()
            .unwrap()
            .history
            .names_with_prefix("cpu.core.")
            .len()
    }

    #[test]
    fn the_memory_signal_reports_a_share_and_a_count_of_bytes() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let share = bench
            .ask("memory", 1_000_000)
            .expect("The query must answer.");
        let (_, numbers) = share[0].time_series().expect("The frame must hold data.");
        let value = numbers[0].values.as_f64().unwrap()[0].unwrap();
        assert!(
            (0.0..=100.0).contains(&value),
            "The share is outside the range. {value}"
        );

        let bytes = bench
            .ask("memory.bytes", 1_000_000)
            .expect("The query must answer.");
        let (_, numbers) = bytes[0].time_series().expect("The frame must hold data.");
        assert_eq!(numbers[0].config.unit.as_deref(), Some("bytes"));
        assert!(numbers[0].values.as_f64().unwrap()[0].unwrap() > 0.0);
    }

    #[test]
    fn the_first_sample_of_the_network_reports_no_rate() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let frames = bench
            .ask("network.rx", 1_000_000)
            .expect("The query must answer.");
        // One total gives no rate, so the store holds nothing yet. The frame
        // therefore holds a time column and an empty number column.
        assert!(
            frames[0].time_series().is_err() || frames[0].is_empty(),
            "One total cannot give a rate."
        );
    }

    #[test]
    fn a_later_sample_of_the_network_reports_a_rate_that_is_not_negative() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        bench.sample(1_000_300);
        let frames = bench
            .ask("network.rx", 1_000_300)
            .expect("The query must answer.");
        let (_, numbers) = frames[0]
            .time_series()
            .expect("The second sample must give a rate.");
        for value in numbers[0].values.as_f64().unwrap().iter().flatten() {
            assert!(*value >= 0.0, "A rate must not be negative. {value}");
        }
        assert_eq!(numbers[0].config.unit.as_deref(), Some("bytes/s"));
    }

    #[test]
    fn the_descriptor_states_that_this_source_reduces_the_points_itself() {
        let descriptor = Bench::new().source.descriptor();
        assert_eq!(descriptor.kind, "sysinfo");
        assert!(descriptor.downsamples);
        assert!(descriptor.supports_label_values);
    }

    #[test]
    fn label_values_lists_every_signal() {
        let names = block_on(Bench::new().source.label_values("")).unwrap();
        assert!(names.contains(&"cpu".to_string()));
        assert!(names.contains(&"network.tx".to_string()));
        assert!(names.contains(&"network.rx.interfaces".to_string()));
        assert!(names.contains(&"network.tx.interfaces".to_string()));
        assert!(names.contains(&"processes".to_string()));
    }

    /// Returns a data source whose store holds made-up samples.
    ///
    /// Each entry holds the name of a series of the store, the moment of a
    /// sample, and the value. The source has no collector, and a query takes
    /// no sample, so the store holds these samples alone.
    fn source_with_samples(samples: &[(&str, Timestamp, f64)]) -> SysinfoSource {
        let source = SysinfoSource::idle(History::new(), Schedule::Query);
        {
            let mut store = source.shared.store.lock().unwrap();
            for (name, at, value) in samples {
                store.history.push(name, *at, *value);
            }
        }
        source
    }

    /// Returns a data source whose store holds the samples of made-up
    /// interfaces, and which reads no interface of the machine.
    ///
    /// [`source_with_samples`] states the form of each entry. That source
    /// takes no sample, so it reads no interface of the machine.
    fn source_with_interfaces(samples: &[(&str, Timestamp, f64)]) -> SysinfoSource {
        source_with_samples(samples)
    }

    /// Returns the moments and the columns of the answer of a query over the
    /// window from 0 to 10 seconds.
    ///
    /// The present moment of the query lies far after that window. A slow test
    /// can take a sample of the machine, and that sample then stays outside
    /// the answer.
    fn early_answer(source: &SysinfoSource, expr: &str) -> (Vec<Timestamp>, Vec<Vec<Option<f64>>>) {
        let window = TimeRange {
            from: RelativeTime::Absolute(0),
            to: RelativeTime::Absolute(10_000),
        };
        let request = QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: expr.into(),
            },
            &window,
            1_000_000,
            200,
        );
        let frames = block_on(source.query(request)).expect("The query must answer.");
        let (times, series) = frames[0].time_series().expect("The frame must hold data.");
        let columns = series
            .iter()
            .map(|field| field.values.as_f64().unwrap().to_vec())
            .collect();
        (times.to_vec(), columns)
    }

    /// The built-in dashboard asks for `cpu`, `cpu.cores`, and
    /// `temperature.cores` in one set of queries. The first query of
    /// `temperature.cores` takes a sample at once, at the moment of the sample
    /// of that set. Each series of the processor then holds two samples at its
    /// first moment. The panels drew the first sample, and no later sample,
    /// until that moment left the window. ADR 0172 in `docs/contributor/adr`
    /// records the fault.
    #[test]
    fn a_signal_with_two_samples_at_its_first_moment_answers_each_later_sample() {
        let mut samples = Vec::new();
        for name in ["cpu", "cpu.core.0", "cpu.core.1"] {
            samples.push((name, 1_000, 40.0));
            samples.push((name, 1_000, 40.0));
            for second in 2..=5 {
                samples.push((name, second * 1_000, second as f64 * 10.0));
            }
        }
        let source = source_with_samples(&samples);
        let expected = vec![Some(40.0), Some(20.0), Some(30.0), Some(40.0), Some(50.0)];
        for (expr, count) in [("cpu", 1), ("cpu.cores", 2)] {
            let (times, columns) = early_answer(&source, expr);
            assert_eq!(
                times,
                vec![1_000, 2_000, 3_000, 4_000, 5_000],
                "The answer of {expr} must hold each moment one time."
            );
            assert_eq!(
                columns,
                vec![expected.clone(); count],
                "The answer of {expr} must hold each sample after the first moment."
            );
        }
    }

    /// The interface `eth0` started after the interface `wlan0`, so it has no
    /// sample at the first moment. The interface `eth0` comes first in the
    /// answer, so the moments of the answer cannot come from the first series
    /// alone.
    #[test]
    fn the_query_of_the_interfaces_holds_one_series_for_each_interface_and_a_hole_before_its_first_sample()
     {
        let source = source_with_interfaces(&[
            ("network.rx.interface.wlan0", 1_000, 10.0),
            ("network.rx.interface.eth0", 2_000, 2.0),
            ("network.rx.interface.wlan0", 2_000, 20.0),
            ("network.rx.interface.eth0", 3_000, 3.0),
            ("network.rx.interface.wlan0", 3_000, 30.0),
        ]);
        let frames = ask(&source, "network.rx.interfaces", 3_000).expect("The query must answer.");
        let (times, series) = frames[0].time_series().expect("The frame must hold data.");
        assert_eq!(times, &[1_000, 2_000, 3_000]);
        let columns: Vec<(&str, &[Option<f64>])> = series
            .iter()
            .map(|field| (field.name.as_str(), field.values.as_f64().unwrap()))
            .collect();
        assert_eq!(
            columns,
            vec![
                ("eth0", &[None, Some(2.0), Some(3.0)][..]),
                ("wlan0", &[Some(10.0), Some(20.0), Some(30.0)][..]),
            ]
        );
        for field in series {
            assert_eq!(
                field.labels.get("interface"),
                Some(&field.name),
                "Each series carries the name of its interface."
            );
            assert_eq!(field.config.display_name.as_ref(), Some(&field.name));
            assert_eq!(field.config.unit.as_deref(), Some("bytes/s"));
        }
    }

    #[test]
    fn an_interface_with_no_sample_inside_the_window_leaves_the_answer() {
        let source = source_with_interfaces(&[
            ("network.tx.interface.tun0", 1_000, 5.0),
            ("network.tx.interface.eth0", 1_000, 1.0),
            ("network.tx.interface.eth0", 400_000, 4.0),
        ]);
        let frames =
            ask(&source, "network.tx.interfaces", 400_000).expect("The query must answer.");
        let names: Vec<&str> = frames[0]
            .numeric_fields()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec!["eth0"],
            "The window of 5 minutes holds no sample of tun0."
        );
    }

    /// A query takes no sample, so the query of the interfaces asks the
    /// collector for them. A data source that no panel asks for the interfaces
    /// records no interface.
    #[test]
    fn a_query_of_the_interfaces_asks_the_collector_for_each_interface() {
        let mut bench = Bench::new();
        bench.sampler.network_override = Some(vec![("eth0".to_string(), 1_000, 500)]);
        bench.sample(1_000_000);
        bench
            .ask("network.rx", 1_000_000)
            .expect("The query must answer.");
        bench.sample(1_001_000);
        assert!(
            !bench.sampler.records_interfaces(),
            "A query of the sum must not start the records of each interface."
        );
        assert!(
            stamps_of(&bench.source, "network.rx.interface.eth0").is_empty(),
            "A data source that no panel asks for the interfaces must record none."
        );

        bench
            .ask("network.tx.interfaces", 1_001_000)
            .expect("The query must answer.");
        assert!(
            !bench.sampler.records_interfaces(),
            "The query must not touch the sampler, because it takes no sample."
        );
        bench.sampler.network_override = Some(vec![("eth0".to_string(), 3_000, 1_500)]);
        bench.sample(1_002_000);
        assert!(
            bench.sampler.records_interfaces(),
            "The sample after the query must start the records of each interface."
        );
        assert_eq!(
            stamps_of(&bench.source, "network.rx.interface.eth0"),
            vec![1_002_000],
            "The first sample after the query gives the first rate of the interface."
        );
    }

    /// The numbers of a made-up machine of 16 Gi of memory.
    fn machine_with_swap() -> MemoryNumbers {
        MemoryNumbers {
            total: 16 << 30,
            used: 6 << 30,
            free: 4 << 30,
            swap_total: 8 << 30,
            swap_used: 3 << 30,
            ..Default::default()
        }
    }

    /// Makes the sampler of a bench report made-up numbers for the memory.
    fn pretend(bench: &mut Bench, numbers: MemoryNumbers) {
        bench.sampler.memory_override = Some(numbers);
        // A test that states the numbers of the memory reads no real counts.
        bench.sampler.vm_override.get_or_insert(None);
    }

    /// Makes the sampler of a bench report made-up counts of macOS.
    fn pretend_vm(bench: &mut Bench, counts: Option<crate::vm_counts::VmCounts>) {
        bench.sampler.vm_override = Some(counts);
    }

    /// Returns made-up counts of a machine with pages of 16 KiB.
    fn made_up_counts(swapins: u64, swapouts: u64) -> crate::vm_counts::VmCounts {
        crate::vm_counts::VmCounts {
            page_size: 16_384,
            free: 1_000,
            active: 20_000,
            inactive: 15_000,
            speculative: 500,
            wired: 10_000,
            purgeable: 100,
            internal: 30_000,
            external: 5_000,
            compressor: 8_000,
            swapins,
            swapouts,
            ..Default::default()
        }
    }

    /// Returns the numbers of the only series of an answer.
    fn only_series(frames: &[Frame]) -> (Vec<Option<f64>>, FieldConfig) {
        let (_, numbers) = frames[0].time_series().expect("The frame must hold data.");
        (
            numbers[0].values.as_f64().unwrap().to_vec(),
            numbers[0].config.clone(),
        )
    }

    #[test]
    fn the_three_layers_of_the_memory_add_up_to_the_total_in_the_answer() {
        let mut bench = Bench::new();
        pretend(&mut bench, machine_with_swap());
        bench.sample(1_000_000);
        let mut sum = 0.0;
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            let (values, config) = only_series(&frames);
            assert_eq!(config.unit.as_deref(), Some("bytes"), "{expr}");
            sum += values[0].expect("The answer must hold a number.");
        }
        assert_eq!(
            sum,
            (16u64 << 30) as f64,
            "The layers must add up to the total."
        );
    }

    #[test]
    fn the_answers_of_the_three_layers_declare_the_total_memory_as_their_max() {
        let mut bench = Bench::new();
        pretend(&mut bench, machine_with_swap());
        bench.sample(1_000_000);
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            let (_, config) = only_series(&frames);
            assert_eq!(
                config.max,
                Some((16u64 << 30) as f64),
                "The answer of {expr} must declare the total memory."
            );
            assert_eq!(config.min, Some(0.0), "{expr}");
        }
    }

    #[test]
    fn the_answer_of_the_swap_in_bytes_declares_the_swap_total_as_its_max() {
        let mut bench = Bench::new();
        pretend(&mut bench, machine_with_swap());
        bench.sample(1_000_000);
        let frames = bench
            .ask("swap.bytes", 1_000_000)
            .expect("The query must answer.");
        let (values, config) = only_series(&frames);
        assert_eq!(values, vec![Some((3u64 << 30) as f64)]);
        assert_eq!(config.unit.as_deref(), Some("bytes"));
        assert_eq!(
            config.max,
            Some((8u64 << 30) as f64),
            "The answer must declare the swap total, and not the memory total."
        );
    }

    #[test]
    fn a_machine_with_no_swap_area_answers_an_empty_series_and_no_error() {
        let mut bench = Bench::new();
        pretend(
            &mut bench,
            MemoryNumbers {
                swap_total: 0,
                swap_used: 0,
                ..machine_with_swap()
            },
        );
        bench.sample(1_000_000);
        for expr in ["swap", "swap.bytes"] {
            let frames = bench
                .ask(expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert_eq!(frames.len(), 1, "{expr}");
            assert!(
                frames[0].is_empty(),
                "A machine with no swap area must answer no point for {expr}."
            );
            let column = frames[0]
                .numeric_fields()
                .next()
                .expect("The answer must hold the column.");
            assert_eq!(
                column.config.max,
                if expr == "swap" { Some(100.0) } else { None }
            );
        }
    }

    /// This test reads the real machine, and it states no number of the
    /// machine. It holds the rule for each system that runs the test.
    #[test]
    fn on_this_machine_the_layers_add_up_to_the_declared_total() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let mut sum = 0.0;
        let mut declared = None;
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            let (values, config) = only_series(&frames);
            sum += values[0].expect("The answer must hold a number.");
            declared = config.max;
        }
        assert_eq!(Some(sum), declared, "The layers must add up to the total.");
    }

    #[test]
    fn the_answer_of_a_memory_layer_declares_no_max_for_a_machine_with_no_memory() {
        let mut bench = Bench::new();
        pretend(&mut bench, MemoryNumbers::default());
        bench.sample(1_000_000);
        let frames = bench
            .ask("memory.cache", 1_000_000)
            .expect("The query must answer.");
        let (_, config) = only_series(&frames);
        assert_eq!(config.max, None, "A total of 0 is no limit.");
    }

    /// Makes the sampler of a bench report made-up numbers of the kernel.
    fn pretend_kernel(bench: &mut Bench, numbers: crate::kernel::KernelNumbers) {
        bench.sampler.kernel_override = Some(numbers);
        bench.sampler.vm_override.get_or_insert(None);
    }

    fn kernel_numbers(
        pages_in: u64,
        pages_out: u64,
        pressure: f64,
    ) -> crate::kernel::KernelNumbers {
        crate::kernel::KernelNumbers {
            swap: Some(crate::kernel::SwapCounters {
                pages_in,
                pages_out,
            }),
            pressure: Some(pressure),
        }
    }

    #[test]
    fn the_swap_traffic_needs_two_samples_and_then_answers_in_bytes_for_each_second() {
        let mut bench = Bench::new();
        pretend_kernel(&mut bench, kernel_numbers(100, 10, 1.0));
        bench.sample(1_000_000);
        let first = bench
            .ask("swap.in", 1_000_000)
            .expect("The query must answer.");
        assert!(first[0].is_empty(), "One counter gives no rate.");

        pretend_kernel(&mut bench, kernel_numbers(300, 30, 1.0));
        bench.sample(1_002_000);
        let page = crate::kernel::page_size();
        let rx = bench
            .ask("swap.in", 1_002_000)
            .expect("The query must answer.");
        let (values, config) = only_series(&rx);
        assert_eq!(values, vec![Some(200.0 * page as f64 / 2.0)]);
        assert_eq!(config.unit.as_deref(), Some("bytes/s"));
        assert_eq!(config.max, None);
        let tx = bench
            .ask("swap.out", 1_002_000)
            .expect("The query must answer.");
        let (values, _) = only_series(&tx);
        assert_eq!(values, vec![Some(20.0 * page as f64 / 2.0)]);
    }

    #[test]
    fn the_pressure_answers_a_percent_from_zero_to_one_hundred() {
        let mut bench = Bench::new();
        pretend_kernel(&mut bench, kernel_numbers(0, 0, 12.5));
        bench.sample(1_000_000);
        let frames = bench
            .ask("memory.pressure", 1_000_000)
            .expect("The query must answer.");
        let (values, config) = only_series(&frames);
        assert_eq!(values, vec![Some(12.5)]);
        assert_eq!(config.unit.as_deref(), Some("percent"));
        assert_eq!((config.min, config.max), (Some(0.0), Some(100.0)));
    }

    #[test]
    fn a_system_with_no_kernel_numbers_answers_an_empty_series_and_no_error() {
        let mut bench = Bench::new();
        pretend_kernel(&mut bench, crate::kernel::KernelNumbers::default());
        bench.sample(1_000_000);
        for expr in ["swap.in", "swap.out", "memory.pressure"] {
            let frames = bench
                .ask(expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert_eq!(frames.len(), 1, "{expr}");
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    /// The real machine, on a system that is neither Linux nor macOS.
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    #[test]
    fn a_system_that_is_not_linux_answers_an_empty_series_for_the_kernel_signals() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        for expr in ["swap.in", "swap.out", "memory.pressure"] {
            let frames = bench
                .ask(expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    #[test]
    fn the_counts_of_macos_give_the_three_parts_of_the_memory_in_use() {
        let mut bench = Bench::new();
        pretend(&mut bench, machine_with_swap());
        pretend_vm(&mut bench, Some(made_up_counts(0, 0)));
        bench.sample(1_000_000);
        let page = 16_384.0;
        let expect = [
            ("memory.apps", (30_000.0 - 100.0) * page),
            ("memory.wired", 10_000.0 * page),
            ("memory.compressed", 8_000.0 * page),
        ];
        for (expr, bytes) in expect {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            let (values, config) = only_series(&frames);
            assert_eq!(values, vec![Some(bytes)], "{expr}");
            assert_eq!(config.unit.as_deref(), Some("bytes"), "{expr}");
            assert_eq!(config.max, Some((16u64 << 30) as f64), "{expr}");
        }
    }

    #[test]
    fn the_layers_on_macos_take_the_memory_in_use_and_the_cache_from_the_counts() {
        let mut bench = Bench::new();
        pretend(&mut bench, machine_with_swap());
        pretend_vm(&mut bench, Some(made_up_counts(0, 0)));
        bench.sample(1_000_000);
        let value = |expr: &str| {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            only_series(&frames).0[0].expect("The answer must hold a number.")
        };
        let page = 16_384.0;
        let used = value("memory.bytes");
        let cache = value("memory.cache");
        let free = value("memory.free");
        assert_eq!(used, (29_900.0 + 10_000.0 + 8_000.0) * page);
        assert_eq!(cache, (5_000.0 + 100.0) * page);
        assert_eq!(used + cache + free, (16u64 << 30) as f64);
    }

    #[test]
    fn the_meminfo_of_linux_gives_three_parts_that_add_up_to_the_memory_in_use() {
        let mut bench = Bench::new();
        pretend(
            &mut bench,
            machine_with_swap().with_meminfo(crate::memory::Meminfo {
                anon_pages: 4 << 30,
                zswap: 1 << 29,
            }),
        );
        bench.sample(1_000_000);
        let value = |expr: &str| {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            only_series(&frames).0[0].expect("The answer must hold a number.")
        };
        assert_eq!(value("memory.apps"), (4u64 << 30) as f64);
        assert_eq!(value("memory.compressed"), (1u64 << 29) as f64);
        assert_eq!(
            value("memory.apps") + value("memory.wired") + value("memory.compressed"),
            value("memory.bytes"),
            "The three parts must add up to the memory in use."
        );
        assert_eq!(value("memory.bytes"), (6u64 << 30) as f64);
    }

    #[test]
    fn a_system_with_no_counts_answers_an_empty_series_for_the_parts_of_the_memory() {
        let mut bench = Bench::new();
        pretend(&mut bench, machine_with_swap());
        pretend_vm(&mut bench, None);
        bench.sample(1_000_000);
        for expr in ["memory.apps", "memory.wired", "memory.compressed"] {
            let frames = bench
                .ask(expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    #[test]
    fn the_counts_of_macos_give_the_swap_traffic_in_bytes_for_each_second() {
        let mut bench = Bench::new();
        pretend_kernel(&mut bench, crate::kernel::KernelNumbers::default());
        pretend_vm(&mut bench, Some(made_up_counts(100, 10)));
        bench.sample(1_000_000);
        let first = bench
            .ask("swap.in", 1_000_000)
            .expect("The query must answer.");
        assert!(first[0].is_empty(), "One counter gives no rate.");

        pretend_vm(&mut bench, Some(made_up_counts(300, 30)));
        bench.sample(1_002_000);
        let page = crate::kernel::page_size() as f64;
        let rx = bench
            .ask("swap.in", 1_002_000)
            .expect("The query must answer.");
        assert_eq!(only_series(&rx).0, vec![Some(200.0 * page / 2.0)]);
        let tx = bench
            .ask("swap.out", 1_002_000)
            .expect("The query must answer.");
        assert_eq!(only_series(&tx).0, vec![Some(20.0 * page / 2.0)]);
        let pressure = bench
            .ask("memory.pressure", 1_002_000)
            .expect("The query must answer.");
        assert!(pressure[0].is_empty(), "macOS gives no pressure.");
    }

    /// The real machine, on Linux or on macOS. The test states no number of
    /// the machine.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn on_this_machine_the_parts_answer_and_the_layers_add_up() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        let mut sum = 0.0;
        let mut declared = None;
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
            let (values, config) = only_series(&frames);
            sum += values[0].expect("The answer must hold a number.");
            declared = config.max;
        }
        assert_eq!(Some(sum), declared, "The layers must add up to the total.");
        let parts: f64 = ["memory.apps", "memory.wired", "memory.compressed"]
            .iter()
            .map(|expr| {
                let frames = bench.ask(expr, 1_000_000).expect("The query must answer.");
                only_series(&frames).0[0].expect("The answer must hold a number.")
            })
            .sum();
        let used = only_series(&bench.ask("memory.bytes", 1_000_000).unwrap()).0[0].unwrap();
        assert_eq!(
            parts, used,
            "The three parts must add up to the memory in use."
        );
    }

    /// The real machine, on macOS: the second sample gives a swap rate.
    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_the_real_counters_give_a_swap_rate_that_is_not_negative() {
        let mut bench = Bench::new();
        bench.sample(1_000_000);
        bench.sample(1_002_000);
        let frames = bench
            .ask("swap.in", 1_002_000)
            .expect("The query must answer.");
        let (values, _) = only_series(&frames);
        assert!(values[0].expect("The answer must hold a number.") >= 0.0);
    }

    /// Makes the sampler of a bench report made-up ticks of the processor.
    fn pretend_cpu(bench: &mut Bench, times: Option<crate::cpu_times::CpuTimes>) {
        bench.sampler.cpu_override = Some(times);
    }

    fn cpu_ticks(user: u64, system: u64, total: u64) -> crate::cpu_times::CpuTimes {
        crate::cpu_times::CpuTimes {
            user,
            system,
            total,
        }
    }

    #[test]
    fn the_shares_of_the_processor_need_two_samples_and_then_answer_in_percent() {
        let mut bench = Bench::new();
        pretend_cpu(&mut bench, Some(cpu_ticks(100, 50, 1000)));
        bench.sample(1_000_000);
        let first = bench
            .ask("cpu.user", 1_000_000)
            .expect("The query must answer.");
        assert!(first[0].is_empty(), "One read of the ticks gives no share.");

        pretend_cpu(&mut bench, Some(cpu_ticks(130, 60, 1100)));
        bench.sample(1_002_000);
        let user = bench
            .ask("cpu.user", 1_002_000)
            .expect("The query must answer.");
        let (values, config) = only_series(&user);
        assert_eq!(values, vec![Some(30.0)]);
        assert_eq!(config.unit.as_deref(), Some("percent"));
        assert_eq!((config.min, config.max), (Some(0.0), Some(100.0)));
        let system = bench
            .ask("cpu.system", 1_002_000)
            .expect("The query must answer.");
        assert_eq!(only_series(&system).0, vec![Some(10.0)]);
    }

    #[test]
    fn the_queries_of_one_moment_read_the_same_samples_of_a_stack_group() {
        let mut bench = Bench::new();
        pretend_cpu(&mut bench, Some(cpu_ticks(100, 50, 1000)));
        bench.sample(1_000_000);
        pretend_cpu(&mut bench, Some(cpu_ticks(130, 60, 1100)));
        bench.sample(1_001_000);
        let now = 1_002_000;
        let user = bench.ask("cpu.user", now).expect("The query must answer.");
        assert_eq!(only_series(&user).0, vec![Some(30.0)]);
        // The collector adds a sample between the two queries of one refresh.
        // The sample gives 20 percent of user time and 40 percent of system
        // time.
        pretend_cpu(&mut bench, Some(cpu_ticks(150, 100, 1200)));
        bench.sample(now);
        let system = bench
            .ask("cpu.system", now)
            .expect("The query must answer.");
        assert_eq!(
            only_series(&system).0,
            vec![Some(10.0)],
            "The second query of the moment reads the sample of the first query alone."
        );
        let later = bench
            .ask("cpu.system", now + 1_000)
            .expect("The query must answer.");
        assert_eq!(
            only_series(&later).0,
            vec![Some(10.0), Some(40.0)],
            "A query of a later moment reads the new sample."
        );
        let memory = bench
            .ask("memory.bytes", now)
            .expect("The query must answer.");
        assert_eq!(
            memory[0].fields[0].len(),
            3,
            "The first query of another group reads each sample up to the end of the window."
        );
    }

    #[test]
    fn a_system_with_no_cpu_times_answers_an_empty_series_and_no_error() {
        let mut bench = Bench::new();
        pretend_cpu(&mut bench, None);
        bench.sample(1_000_000);
        for expr in ["cpu.user", "cpu.system"] {
            let frames = bench
                .ask(expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    /// The real machine. The test states no number of the machine.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn on_this_machine_the_two_shares_stay_inside_the_range_and_fit_in_one_machine() {
        let mut bench = Bench::new();
        let mut now = 1_000_000;
        bench.sample(now);
        for _ in 0..3 {
            // The ticks of the machine need time to grow between two reads.
            std::thread::sleep(MIN_SAMPLE_GAP);
            now += 300;
            bench.sample(now);
            let user = bench.ask("cpu.user", now).expect("The query must answer.");
            let system = bench
                .ask("cpu.system", now)
                .expect("The query must answer.");
            let user = only_series(&user).0;
            let system = only_series(&system).0;
            let (u, s) = (
                user.last().unwrap().unwrap(),
                system.last().unwrap().unwrap(),
            );
            assert!(
                (0.0..=100.0).contains(&u) && (0.0..=100.0).contains(&s),
                "{u} {s}"
            );
            assert!(
                u + s <= 100.5,
                "The shares must fit in the machine. {u} {s}"
            );
        }
    }

    #[test]
    fn the_list_of_the_queries_holds_the_new_names_of_the_processor() {
        let bench = Bench::new();
        let names = block_on(bench.source.label_values("")).unwrap();
        for name in ["cpu.user", "cpu.system"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
        }
        let error = bench.ask("cheese", 1_000_000).unwrap_err().to_string();
        assert!(error.contains("cpu.system"), "{error}");
    }

    #[test]
    fn the_list_of_the_queries_holds_the_new_names_of_macos() {
        let bench = Bench::new();
        let names = block_on(bench.source.label_values("")).unwrap();
        for name in ["memory.apps", "memory.wired", "memory.compressed"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
        }
        let error = bench.ask("cheese", 1_000_000).unwrap_err().to_string();
        assert!(error.contains("memory.compressed"), "{error}");
    }

    #[test]
    fn the_list_of_the_queries_holds_the_new_names_of_the_kernel() {
        let bench = Bench::new();
        let names = block_on(bench.source.label_values("")).unwrap();
        for name in ["swap.in", "swap.out", "memory.pressure"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
        }
        let error = bench.ask("cheese", 1_000_000).unwrap_err().to_string();
        assert!(error.contains("memory.pressure"), "{error}");
    }

    #[test]
    fn the_list_of_the_queries_holds_the_new_names_of_the_memory() {
        let bench = Bench::new();
        let names = block_on(bench.source.label_values("")).unwrap();
        for name in ["memory.cache", "memory.free", "swap.bytes"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
            Signal::parse(name).expect("The name must parse.");
        }
        let error = bench.ask("cheese", 1_000_000).unwrap_err().to_string();
        assert!(error.contains("swap.bytes"), "{error}");
    }

    /// Runs a future to completion. This function lets the tests of this crate
    /// run without a dependency on an async runtime.
    ///
    /// The loop polls without a pause and without a limit. The waker that it
    /// builds wakes nothing. The function therefore holds one rule: the future
    /// must reach its end after a limited number of polls, and it must never
    /// wait for a wake. Every data source of this crate awaits nothing, so each
    /// future here reaches its end on the first poll.
    ///
    /// A future that returns `Poll::Pending` even once turns this loop into a
    /// spin that never ends. Such a test reports no failure. It holds a
    /// processor at full speed until the job reaches its limit of time, and the
    /// report then names a timeout. Use an async runtime for a future that
    /// awaits.
    ///
    /// `crates/thunderbox-source/src/lib.rs` and
    /// `crates/thunderbox-source-testdata/src/lib.rs` each hold a copy of this
    /// function.
    ///
    /// # Safety
    ///
    /// The vtable of the waker holds no state, and the pointer of the waker is
    /// null. No function of that vtable reads the pointer, so no code ever
    /// dereferences it. `Pin::new_unchecked` is sound because `fut` stays on
    /// this stack frame, and this function never moves it after the pin.
    fn block_on<F: std::future::Future>(mut fut: F) -> F::Output {
        use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
        fn vt() -> &'static RawWakerVTable {
            &RawWakerVTable::new(
                |_| RawWaker::new(std::ptr::null(), vt()),
                |_| {},
                |_| {},
                |_| {},
            )
        }
        // SAFETY: the doc comment of this function states why the waker is sound.
        let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), vt())) };
        let mut cx = Context::from_waker(&waker);
        // SAFETY: the doc comment of this function states why the pin is sound.
        let mut fut = unsafe { std::pin::Pin::new_unchecked(&mut fut) };
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }
}
