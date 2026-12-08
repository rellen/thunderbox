//! A data source that reads this machine.
//!
//! The `sysinfo` crate reports the state of the machine at one moment. A panel
//! draws values against time, so this crate keeps its own store of samples.
//! The query `processes` is the one exception, and the section below states
//! it.
//!
//! The store fills when a caller runs a query. This crate starts no task of its
//! own, and it needs no async runtime. The trait gives this crate no place to
//! stop such a task. A dashboard that refreshes once a second therefore adds
//! one sample a second to each series.
//!
//! Two effects follow from that choice, and a reader should know both:
//!
//! - The store holds nothing from before the program started. A chart of the
//!   last hour draws only the part of that hour that the program saw.
//! - The distance between two samples equals the refresh interval of the
//!   dashboard. A dashboard that refreshes every ten seconds cannot draw a
//!   change that lasted one second.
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
//! cannot grow it without end. The store lives in memory alone, so a restart of
//! the program empties it. ADR 0160 in `docs/contributor/adr` records the
//! rules.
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
//! machine that measured it. This data source therefore reads them only after a
//! query asked for a temperature. It then reads them one time each 5 seconds,
//! and each sample in between writes the last numbers again.
//!
//! The signals `network.rx.interfaces` and `network.tx.interfaces` return one
//! series for each network interface that has carried a byte since the machine
//! started. Each of those series carries the label `interface`, and its value
//! is the name of the interface. The series come in the order of those names,
//! and a run of digits counts as one number. The sampler records them only
//! after a query asked for one, as it does for the sensors. An interface can
//! start or stop inside the window, so each series holds a hole at each moment
//! that its interface has no sample of. The signals `network.rx` and
//! `network.tx` keep the sum of every interface, and that sum also counts the
//! loopback interface and each tunnel. ADR 0169 in `docs/contributor/adr`
//! records the rules.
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
//! Every other signal returns one series, so no property separates one series
//! of that signal from another. Those signals therefore carry no label.
//!
//! # The list of processes
//!
//! The query `processes` returns one frame, and that frame holds one row for
//! each process of the machine. The five columns are these:
//!
//! - `pid`, the number of the process. This column holds numbers and is an
//!   identifier, so a panel writes every digit of 1234 and never writes
//!   `1.2K`. A top panel never puts the rows in order by this column;
//! - `name`, the short name of the program that the process runs. The column
//!   holds text. It has the weight 3 for its share of the free room;
//! - `user`, the name of the user who owns the process. The column holds text,
//!   and it has the weight 1 for its share of the free room. A panel cuts a
//!   name that does not fit. The text is
//!   the number of the user when the machine gives no name, and it is empty
//!   when the machine gives no number. This crate reads the list of the users
//!   one time, and it reads the list again only for a number that no earlier
//!   read named. ADR 0120 in `docs/contributor/adr` records the rule;
//! - `cpu`, the share of the processor since the sample before. A value of 100
//!   is one whole core, as in the program `top`;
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
//! hold the moment of the last sample therefore returns the five columns and no
//! row. The first sample reports a share of 0 for each process, because the
//! `sysinfo` crate needs two samples before it can report a share.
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

// ADR 0148 allows `unsafe` code in the module `macos_vm` alone. Each block there
// needs a `SAFETY` comment.
#![deny(clippy::undocumented_unsafe_blocks)]

mod cpu_times;
mod history;
mod kernel;
#[cfg(target_os = "macos")]
mod macos_vm;
mod memory;
mod process;
mod sample;
mod temperature;
mod usage;
// Only macOS builds the counts in product code. The tests build them everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod vm_counts;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use thunderbox_core::{
    Error, Field, FieldConfig, Frame, QueryRequest, Result, SourceDecl, Timestamp,
    parse_duration_ms,
};
use thunderbox_source::{DataSource, SourceDescriptor};

/// The type name that a dashboard writes in the `kind` field.
pub const KIND: &str = "sysinfo";

use crate::history::{DEFAULT_HISTORY_MS, History, MAX_HISTORY_MS, MIN_HISTORY_MS};
use crate::process::{PROCESSES, ProcessSampler};
use crate::sample::{Sampler, Signal, query_names};
pub use crate::usage::{Usage, UsageReader};

/// The shortest time between two samples.
///
/// A dashboard runs the query of each panel, and every panel reads the same
/// machine. This limit stops a dashboard of six panels from taking six samples
/// for one refresh.
const MIN_SAMPLE_GAP: Duration = Duration::from_millis(250);

/// The name of the option that states how long the store keeps each sample.
const HISTORY: &str = "history";

/// The range of the option `history`, in the words of an error.
///
/// The text names [`MIN_HISTORY_MS`] and [`MAX_HISTORY_MS`] in the units of a
/// dashboard file.
const HISTORY_RANGE: &str = "from 1m to 24h";

/// Returns the history that the value of the option `history` states, in
/// milliseconds.
///
/// # Errors
///
/// This function returns an error in each of these conditions:
///
/// - the value is not a text;
/// - the text is not a duration;
/// - the duration is outside the range.
///
/// Each error names the option, the value, and the range.
fn history_ms(value: &toml::Value) -> Result<i64> {
    // The error writes a text in quotes, as the other errors of an option do.
    // It writes any other value in its TOML form.
    let shown = value
        .as_str()
        .map_or_else(|| value.to_string(), |text| format!("{text:?}"));
    let wrong = |reason: &str| {
        Error::Dashboard(format!(
            "the option {HISTORY} of a sysinfo source holds {shown}, and the value \
             must be a duration {HISTORY_RANGE}{reason}"
        ))
    };
    let text = value.as_str().ok_or_else(|| wrong(""))?;
    let ms = parse_duration_ms(text).map_err(|error| match error {
        Error::Time { reason, .. } => wrong(&format!(". {reason}")),
        other => other,
    })?;
    if (MIN_HISTORY_MS..=MAX_HISTORY_MS).contains(&ms) {
        Ok(ms)
    } else {
        Err(wrong(""))
    }
}

/// A data source that reads the processor, the memory, the network, and the
/// processes of this machine.
pub struct SysinfoSource {
    inner: Mutex<Inner>,
}

struct Inner {
    sampler: Sampler,
    history: History,
    last_sample: Option<Instant>,
    processes: ProcessSampler,
}

impl Default for SysinfoSource {
    fn default() -> Self {
        Self::new()
    }
}

impl SysinfoSource {
    /// Returns a data source that holds no sample yet.
    ///
    /// The first query takes the first sample. The processor needs two samples
    /// before it can report a share of use, so the first chart of the processor
    /// holds one point at zero.
    ///
    /// The store keeps one hour of history. ADR 0160 in `docs/contributor/adr`
    /// states that default.
    pub fn new() -> Self {
        Self::with_history(History::new())
    }

    /// Returns a data source that holds no sample yet and fills `history`.
    fn with_history(history: History) -> Self {
        Self {
            inner: Mutex::new(Inner {
                sampler: Sampler::new(),
                history,
                last_sample: None,
                processes: ProcessSampler::new(),
            }),
        }
    }

    /// Returns a data source from the declaration in a dashboard.
    ///
    /// This data source reads the machine that the program runs on, so it takes
    /// no address. It reads one option:
    ///
    /// - `history`, a duration from `1m` to `24h`. The store keeps each sample
    ///   for that time. The default is `1h`. ADR 0160 in `docs/contributor/adr`
    ///   records the option.
    ///
    /// # Errors
    ///
    /// This function returns an error in each of these conditions:
    ///
    /// - the declaration holds an option that is not in the list above;
    /// - the value of `history` is not a text;
    /// - the text of `history` is not a duration;
    /// - the duration of `history` is outside the range.
    pub fn from_declaration(declaration: &SourceDecl) -> Result<Self> {
        let mut keep_ms = DEFAULT_HISTORY_MS;
        for (key, value) in &declaration.options {
            match key.as_str() {
                HISTORY => keep_ms = history_ms(value)?,
                other => {
                    return Err(Error::Dashboard(format!(
                        "a sysinfo source has no option {other:?}; it takes {HISTORY}"
                    )));
                }
            }
        }
        Ok(Self::with_history(History::with_duration(keep_ms)))
    }

    /// Takes a sample when enough time has passed since the last one.
    fn sample_if_due(inner: &mut Inner, now: Timestamp) {
        let due = match inner.last_sample {
            None => true,
            Some(at) => at.elapsed() >= MIN_SAMPLE_GAP,
        };
        if !due {
            return;
        }
        inner.last_sample = Some(Instant::now());
        inner.sampler.sample(&mut inner.history, now);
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
        let processes = req.query.expr.trim() == PROCESSES;
        let signal = if processes {
            None
        } else {
            Some(Signal::parse(&req.query.expr)?)
        };
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| Error::Query("The store of samples is not usable.".into()))?;

        // The list of processes reads no store. A sample of the processes
        // costs more than a sample of the other signals. A dashboard that shows
        // no list of processes therefore takes no such sample.
        let Some(signal) = signal else {
            inner.processes.sample_if_due(req.now, MIN_SAMPLE_GAP);
            return Ok(vec![inner.processes.frame(req.from, req.to)]);
        };

        // The sample carries the moment when the machine produced it, and
        // never the end of the range. This data source would otherwise stamp
        // every sample with an old moment while a person studies the past. The
        // store would then hold its samples out of order.
        // The sensors cost more than the other signals. The sampler reads
        // them only after a query asked for a temperature. The first such
        // query forces a sample, so that its answer holds a point.
        if matches!(signal, Signal::TemperatureCores) && inner.sampler.start_sensors() {
            inner.last_sample = None;
        }
        // The series of each interface cost memory in the store. The sampler
        // records them only after a query asked for them. One total gives no
        // rate, so the first answer holds no interface.
        let interfaces = matches!(
            signal,
            Signal::NetworkRxInterfaces | Signal::NetworkTxInterfaces
        );
        if interfaces {
            inner.sampler.start_interfaces();
        }
        Self::sample_if_due(&mut inner, req.now);

        let names = signal.series_names(&inner.history);
        let totals = inner.sampler.totals();
        let mut series: Vec<(&String, Vec<(Timestamp, f64)>)> = names
            .iter()
            .map(|name| {
                let points = inner
                    .history
                    .range(name, req.from, req.to, req.max_data_points);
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
                unit: Some(signal.unit().to_string()),
                min: signal.min(),
                max: signal.declared_max(totals),
                ..Default::default()
            });
            let labels = signal.series_labels(name);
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
    use thunderbox_core::{Query, RelativeTime, TimeRange};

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

    /// Returns the time of every sample of one series.
    fn stamps_of(source: &SysinfoSource, name: &str) -> Vec<Timestamp> {
        source
            .inner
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
        let mut inner = source.inner.lock().unwrap();
        inner.history.push(&name, 0, 1.0);
        inner.history.push(&name, age, 2.0);
        inner
            .history
            .range(&name, Timestamp::MIN, Timestamp::MAX, u32::MAX)
            .len()
            == 2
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
                        \"interval\"; it takes history";
        assert_eq!(error_of("kind = \"sysinfo\"\ninterval = \"1s\""), expected);
        assert_eq!(
            error_of("kind = \"sysinfo\"\nhistory = \"1h\"\ninterval = \"1s\""),
            expected,
            "A correct history must not hide another option."
        );
    }

    /// The fields of a request are public, so a caller can state any number.
    /// The data source must answer, and it must not panic.
    #[test]
    fn a_request_at_the_limits_of_the_number_gets_an_answer() {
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
                    };
                    block_on(source.query(request)).expect("The query must answer.");
                }
            }
        }
    }

    /// A person can move the range one hour into the past. A new sample must
    /// still carry the moment when the machine produced it. The store would
    /// otherwise hold its samples out of order, and a chart would draw a line
    /// that jumps backwards.
    #[test]
    fn a_sample_carries_the_present_moment_and_not_the_end_of_the_range() {
        let source = SysinfoSource::new();
        ask(&source, "cpu", 1_000_000).expect("The query must answer.");
        std::thread::sleep(MIN_SAMPLE_GAP);

        let past = TimeRange {
            from: RelativeTime::Absolute(1_000_000 - 3_600_000),
            to: RelativeTime::Absolute(1_000_000 - 3_540_000),
        };
        let request = QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: "cpu".into(),
            },
            &past,
            1_000_300,
            200,
        );
        block_on(source.query(request)).expect("The query must answer.");

        let stamps = stamps_of(&source, "cpu");
        assert_eq!(stamps.len(), 2, "The store must hold both samples.");
        assert!(
            stamps.windows(2).all(|pair| pair[0] < pair[1]),
            "The store must stay in order. {stamps:?}"
        );
        assert!(
            stamps.iter().all(|at| *at >= 1_000_000),
            "Each sample must carry the moment of the machine. {stamps:?}"
        );
    }

    /// The store holds nothing from before the program started. A window in
    /// the past therefore returns no point, and the panel then reports that it
    /// has no data.
    #[test]
    fn a_window_that_the_store_does_not_cover_returns_no_point() {
        let source = SysinfoSource::new();
        ask(&source, "cpu", 1_000_000).expect("The query must answer.");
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
        let frames = block_on(source.query(request)).expect("The query must answer.");
        assert!(
            frames[0].is_empty(),
            "This data source holds nothing from that window."
        );
    }

    #[test]
    fn a_query_of_the_cpu_reads_no_sensor() {
        let source = SysinfoSource::new();
        ask(&source, "cpu.cores", 1_000_000).expect("The query must answer.");
        ask(&source, "cpu", 1_000_300).expect("The query must answer.");
        let inner = source.inner.lock().unwrap();
        assert!(
            !inner.sampler.reads_sensors(),
            "A dashboard with no temperature query must not read the sensors."
        );
        assert!(
            inner
                .history
                .names_with_prefix("temperature.core.")
                .is_empty()
        );
    }

    #[test]
    fn a_query_of_the_temperature_reads_the_sensors_and_answers_at_once() {
        let source = SysinfoSource::new();
        // A first query of the cpu takes a sample with no sensor read. The
        // query of the temperature must still get a point at once.
        ask(&source, "cpu.cores", 1_000_000).expect("The query must answer.");
        let frames = ask(&source, "temperature.cores", 1_000_001).expect("The query must answer.");
        assert!(source.inner.lock().unwrap().sampler.reads_sensors());
        let cores = ask(&source, "cpu.cores", 1_000_002).unwrap();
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
        let error = ask(&SysinfoSource::new(), "cheese", 1_000_000)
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
        let source = SysinfoSource::new();
        let frames = ask(&source, " processes ", 1_000_000).expect("The query must answer.");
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
        let source = SysinfoSource::new();
        ask(&source, "processes", 1_000_000).expect("The query must answer.");
        assert!(
            stamps_of(&source, "cpu").is_empty(),
            "The query of the processes must take no sample of the processor."
        );
    }

    /// The window of the default dashboard ends at the present moment. A window
    /// that a person moved one hour into the past holds no list of processes.
    #[test]
    fn a_window_in_the_past_returns_no_process() {
        let source = SysinfoSource::new();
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
        let frames = block_on(source.query(request)).expect("The query must answer.");
        assert!(
            frames[0].is_empty(),
            "This data source keeps no list of processes from the past."
        );
    }

    #[test]
    fn a_query_of_the_processor_returns_a_frame_that_a_panel_can_draw() {
        let source = SysinfoSource::new();
        let frames = ask(&source, "cpu", 1_000_000).expect("The query must answer.");
        let frame = &frames[0];
        let (times, numbers) = frame
            .time_series()
            .expect("A panel needs one time column and one number column.");
        assert_eq!(times.len(), 1, "The first query takes the first sample.");
        assert_eq!(numbers.len(), 1);
        assert_eq!(numbers[0].config.unit.as_deref(), Some("percent"));
    }

    #[test]
    fn the_share_of_the_processor_stays_between_zero_and_one_hundred() {
        let source = SysinfoSource::new();
        let mut now = 1_000_000;
        for _ in 0..4 {
            std::thread::sleep(MIN_SAMPLE_GAP);
            now += 300;
            let frames = ask(&source, "cpu", now).expect("The query must answer.");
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
    fn two_queries_close_together_take_one_sample_only() {
        let source = SysinfoSource::new();
        for _ in 0..6 {
            ask(&source, "cpu", 1_000_000).expect("The query must answer.");
        }
        let frames = ask(&source, "cpu", 1_000_000).expect("The query must answer.");
        let (times, _) = frames[0].time_series().expect("The frame must hold data.");
        assert_eq!(
            times.len(),
            1,
            "A dashboard of six panels must not take six samples."
        );
    }

    #[test]
    fn the_cores_signal_returns_one_series_for_each_core() {
        let source = SysinfoSource::new();
        let frames = ask(&source, "cpu.cores", 1_000_000).expect("The query must answer.");
        let count = frames[0].numeric_fields().count();
        assert!(count >= 1, "The machine must report at least one core.");
        assert_eq!(
            count,
            cores_reported(&source),
            "Each core must have its own series."
        );
    }

    /// The second duty of a data source is one label for each property that
    /// separates one series from another. The position of the core is that
    /// property here.
    #[test]
    fn each_column_of_the_cores_signal_carries_the_position_of_its_core() {
        let source = SysinfoSource::new();
        let frames = ask(&source, "cpu.cores", 1_000_000).expect("The query must answer.");
        for column in frames[0].numeric_fields() {
            assert_eq!(
                column.labels.get("core").map(String::as_str),
                Some(column.name.as_str()),
                "Each column must carry the position of its own core."
            );
        }
    }

    /// A label would otherwise reach the name that a panel draws.
    /// `Field::display_name` writes `0{core="0"}` for a column that carries a
    /// label and no display name. This data source states the short name, so a
    /// target that holds no pattern draws the same name as before.
    #[test]
    fn a_column_of_a_core_shows_the_short_name_that_it_showed_before() {
        let source = SysinfoSource::new();
        let frames = ask(&source, "cpu.cores", 1_000_000).expect("The query must answer.");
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
        let source = SysinfoSource::new();
        for expr in [
            "cpu",
            "cpu.user",
            "cpu.system",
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
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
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
            .inner
            .lock()
            .unwrap()
            .history
            .names_with_prefix("cpu.core.")
            .len()
    }

    #[test]
    fn the_memory_signal_reports_a_share_and_a_count_of_bytes() {
        let source = SysinfoSource::new();
        let share = ask(&source, "memory", 1_000_000).expect("The query must answer.");
        let (_, numbers) = share[0].time_series().expect("The frame must hold data.");
        let value = numbers[0].values.as_f64().unwrap()[0].unwrap();
        assert!(
            (0.0..=100.0).contains(&value),
            "The share is outside the range. {value}"
        );

        let bytes = ask(&source, "memory.bytes", 1_000_000).expect("The query must answer.");
        let (_, numbers) = bytes[0].time_series().expect("The frame must hold data.");
        assert_eq!(numbers[0].config.unit.as_deref(), Some("bytes"));
        assert!(numbers[0].values.as_f64().unwrap()[0].unwrap() > 0.0);
    }

    #[test]
    fn the_first_sample_of_the_network_reports_no_rate() {
        let source = SysinfoSource::new();
        let frames = ask(&source, "network.rx", 1_000_000).expect("The query must answer.");
        // One total gives no rate, so the store holds nothing yet. The frame
        // therefore holds a time column and an empty number column.
        assert!(
            frames[0].time_series().is_err() || frames[0].is_empty(),
            "One total cannot give a rate."
        );
    }

    #[test]
    fn a_later_sample_of_the_network_reports_a_rate_that_is_not_negative() {
        let source = SysinfoSource::new();
        ask(&source, "network.rx", 1_000_000).expect("The query must answer.");
        std::thread::sleep(MIN_SAMPLE_GAP);
        let frames = ask(&source, "network.rx", 1_000_300).expect("The query must answer.");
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
        let descriptor = SysinfoSource::new().descriptor();
        assert_eq!(descriptor.kind, "sysinfo");
        assert!(descriptor.downsamples);
        assert!(descriptor.supports_label_values);
    }

    #[test]
    fn label_values_lists_every_signal() {
        let names = block_on(SysinfoSource::new().label_values("")).unwrap();
        assert!(names.contains(&"cpu".to_string()));
        assert!(names.contains(&"network.tx".to_string()));
        assert!(names.contains(&"network.rx.interfaces".to_string()));
        assert!(names.contains(&"network.tx.interfaces".to_string()));
        assert!(names.contains(&"processes".to_string()));
    }

    /// Returns a data source whose store holds made-up samples.
    ///
    /// Each entry holds the name of a series of the store, the moment of a
    /// sample, and the value. The source takes no sample of its own during a
    /// test that runs fast, because its last sample is new.
    fn source_with_samples(samples: &[(&str, Timestamp, f64)]) -> SysinfoSource {
        let source = SysinfoSource::new();
        {
            let mut inner = source.inner.lock().unwrap();
            inner.last_sample = Some(Instant::now());
            for (name, at, value) in samples {
                inner.history.push(name, *at, *value);
            }
        }
        source
    }

    /// Returns a data source whose store holds the samples of made-up
    /// interfaces, and which reads no interface of the machine.
    ///
    /// [`source_with_samples`] states the form of each entry.
    fn source_with_interfaces(samples: &[(&str, Timestamp, f64)]) -> SysinfoSource {
        let source = source_with_samples(samples);
        {
            let mut inner = source.inner.lock().unwrap();
            inner.sampler.network_override = Some(Vec::new());
            inner.sampler.start_interfaces();
        }
        source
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

    #[test]
    fn a_query_of_the_interfaces_starts_the_records_of_each_interface() {
        let source = SysinfoSource::new();
        source.inner.lock().unwrap().sampler.network_override = Some(Vec::new());
        ask(&source, "network.rx", 1_000_000).expect("The query must answer.");
        assert!(
            !source.inner.lock().unwrap().sampler.records_interfaces(),
            "A query of the sum must not start the records of each interface."
        );
        ask(&source, "network.tx.interfaces", 1_000_000).expect("The query must answer.");
        assert!(source.inner.lock().unwrap().sampler.records_interfaces());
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

    /// Makes the sampler of a source report made-up numbers for the memory.
    fn pretend(source: &SysinfoSource, numbers: MemoryNumbers) {
        let mut inner = source.inner.lock().unwrap();
        inner.sampler.memory_override = Some(numbers);
        // A test that states the numbers of the memory reads no real counts.
        inner.sampler.vm_override.get_or_insert(None);
    }

    /// Makes the sampler of a source report made-up counts of macOS.
    fn pretend_vm(source: &SysinfoSource, counts: Option<crate::vm_counts::VmCounts>) {
        source.inner.lock().unwrap().sampler.vm_override = Some(counts);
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
        let source = SysinfoSource::new();
        pretend(&source, machine_with_swap());
        let mut sum = 0.0;
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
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
        let source = SysinfoSource::new();
        pretend(&source, machine_with_swap());
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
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
        let source = SysinfoSource::new();
        pretend(&source, machine_with_swap());
        let frames = ask(&source, "swap.bytes", 1_000_000).expect("The query must answer.");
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
        let source = SysinfoSource::new();
        pretend(
            &source,
            MemoryNumbers {
                swap_total: 0,
                swap_used: 0,
                ..machine_with_swap()
            },
        );
        for expr in ["swap", "swap.bytes"] {
            let frames = ask(&source, expr, 1_000_000)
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
        let source = SysinfoSource::new();
        let mut sum = 0.0;
        let mut declared = None;
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
            let (values, config) = only_series(&frames);
            sum += values[0].expect("The answer must hold a number.");
            declared = config.max;
        }
        assert_eq!(Some(sum), declared, "The layers must add up to the total.");
    }

    #[test]
    fn the_answer_of_a_memory_layer_declares_no_max_for_a_machine_with_no_memory() {
        let source = SysinfoSource::new();
        pretend(&source, MemoryNumbers::default());
        let frames = ask(&source, "memory.cache", 1_000_000).expect("The query must answer.");
        let (_, config) = only_series(&frames);
        assert_eq!(config.max, None, "A total of 0 is no limit.");
    }

    /// Makes the sampler of a source report made-up numbers of the kernel.
    fn pretend_kernel(source: &SysinfoSource, numbers: crate::kernel::KernelNumbers) {
        let mut inner = source.inner.lock().unwrap();
        inner.sampler.kernel_override = Some(numbers);
        inner.sampler.vm_override.get_or_insert(None);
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
        let source = SysinfoSource::new();
        pretend_kernel(&source, kernel_numbers(100, 10, 1.0));
        let first = ask(&source, "swap.in", 1_000_000).expect("The query must answer.");
        assert!(first[0].is_empty(), "One counter gives no rate.");

        std::thread::sleep(MIN_SAMPLE_GAP);
        pretend_kernel(&source, kernel_numbers(300, 30, 1.0));
        let page = crate::kernel::page_size();
        let rx = ask(&source, "swap.in", 1_002_000).expect("The query must answer.");
        let (values, config) = only_series(&rx);
        assert_eq!(values, vec![Some(200.0 * page as f64 / 2.0)]);
        assert_eq!(config.unit.as_deref(), Some("bytes/s"));
        assert_eq!(config.max, None);
        let tx = ask(&source, "swap.out", 1_002_000).expect("The query must answer.");
        let (values, _) = only_series(&tx);
        assert_eq!(values, vec![Some(20.0 * page as f64 / 2.0)]);
    }

    #[test]
    fn the_pressure_answers_a_percent_from_zero_to_one_hundred() {
        let source = SysinfoSource::new();
        pretend_kernel(&source, kernel_numbers(0, 0, 12.5));
        let frames = ask(&source, "memory.pressure", 1_000_000).expect("The query must answer.");
        let (values, config) = only_series(&frames);
        assert_eq!(values, vec![Some(12.5)]);
        assert_eq!(config.unit.as_deref(), Some("percent"));
        assert_eq!((config.min, config.max), (Some(0.0), Some(100.0)));
    }

    #[test]
    fn a_system_with_no_kernel_numbers_answers_an_empty_series_and_no_error() {
        let source = SysinfoSource::new();
        pretend_kernel(&source, crate::kernel::KernelNumbers::default());
        for expr in ["swap.in", "swap.out", "memory.pressure"] {
            let frames = ask(&source, expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert_eq!(frames.len(), 1, "{expr}");
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    /// The real machine, on a system that is neither Linux nor macOS.
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    #[test]
    fn a_system_that_is_not_linux_answers_an_empty_series_for_the_kernel_signals() {
        let source = SysinfoSource::new();
        for expr in ["swap.in", "swap.out", "memory.pressure"] {
            let frames = ask(&source, expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    #[test]
    fn the_counts_of_macos_give_the_three_parts_of_the_memory_in_use() {
        let source = SysinfoSource::new();
        pretend(&source, machine_with_swap());
        pretend_vm(&source, Some(made_up_counts(0, 0)));
        let page = 16_384.0;
        let expect = [
            ("memory.apps", (30_000.0 - 100.0) * page),
            ("memory.wired", 10_000.0 * page),
            ("memory.compressed", 8_000.0 * page),
        ];
        for (expr, bytes) in expect {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
            let (values, config) = only_series(&frames);
            assert_eq!(values, vec![Some(bytes)], "{expr}");
            assert_eq!(config.unit.as_deref(), Some("bytes"), "{expr}");
            assert_eq!(config.max, Some((16u64 << 30) as f64), "{expr}");
        }
    }

    #[test]
    fn the_layers_on_macos_take_the_memory_in_use_and_the_cache_from_the_counts() {
        let source = SysinfoSource::new();
        pretend(&source, machine_with_swap());
        pretend_vm(&source, Some(made_up_counts(0, 0)));
        let value = |expr: &str| {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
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
        let source = SysinfoSource::new();
        pretend(
            &source,
            machine_with_swap().with_meminfo(crate::memory::Meminfo {
                anon_pages: 4 << 30,
                zswap: 1 << 29,
            }),
        );
        let value = |expr: &str| {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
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
        let source = SysinfoSource::new();
        pretend(&source, machine_with_swap());
        pretend_vm(&source, None);
        for expr in ["memory.apps", "memory.wired", "memory.compressed"] {
            let frames = ask(&source, expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    #[test]
    fn the_counts_of_macos_give_the_swap_traffic_in_bytes_for_each_second() {
        let source = SysinfoSource::new();
        pretend_kernel(&source, crate::kernel::KernelNumbers::default());
        pretend_vm(&source, Some(made_up_counts(100, 10)));
        let first = ask(&source, "swap.in", 1_000_000).expect("The query must answer.");
        assert!(first[0].is_empty(), "One counter gives no rate.");

        std::thread::sleep(MIN_SAMPLE_GAP);
        pretend_vm(&source, Some(made_up_counts(300, 30)));
        let page = crate::kernel::page_size() as f64;
        let rx = ask(&source, "swap.in", 1_002_000).expect("The query must answer.");
        assert_eq!(only_series(&rx).0, vec![Some(200.0 * page / 2.0)]);
        let tx = ask(&source, "swap.out", 1_002_000).expect("The query must answer.");
        assert_eq!(only_series(&tx).0, vec![Some(20.0 * page / 2.0)]);
        let pressure = ask(&source, "memory.pressure", 1_002_000).expect("The query must answer.");
        assert!(pressure[0].is_empty(), "macOS gives no pressure.");
    }

    /// The real machine, on Linux or on macOS. The test states no number of
    /// the machine.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn on_this_machine_the_parts_answer_and_the_layers_add_up() {
        let source = SysinfoSource::new();
        let mut sum = 0.0;
        let mut declared = None;
        for expr in ["memory.bytes", "memory.cache", "memory.free"] {
            let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
            let (values, config) = only_series(&frames);
            sum += values[0].expect("The answer must hold a number.");
            declared = config.max;
        }
        assert_eq!(Some(sum), declared, "The layers must add up to the total.");
        let parts: f64 = ["memory.apps", "memory.wired", "memory.compressed"]
            .iter()
            .map(|expr| {
                let frames = ask(&source, expr, 1_000_000).expect("The query must answer.");
                only_series(&frames).0[0].expect("The answer must hold a number.")
            })
            .sum();
        let used = only_series(&ask(&source, "memory.bytes", 1_000_000).unwrap()).0[0].unwrap();
        assert_eq!(
            parts, used,
            "The three parts must add up to the memory in use."
        );
    }

    /// The real machine, on macOS: the second sample gives a swap rate.
    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_the_real_counters_give_a_swap_rate_that_is_not_negative() {
        let source = SysinfoSource::new();
        ask(&source, "swap.in", 1_000_000).expect("The query must answer.");
        std::thread::sleep(MIN_SAMPLE_GAP);
        let frames = ask(&source, "swap.in", 1_002_000).expect("The query must answer.");
        let (values, _) = only_series(&frames);
        assert!(values[0].expect("The answer must hold a number.") >= 0.0);
    }

    /// Makes the sampler of a source report made-up ticks of the processor.
    fn pretend_cpu(source: &SysinfoSource, times: Option<crate::cpu_times::CpuTimes>) {
        source.inner.lock().unwrap().sampler.cpu_override = Some(times);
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
        let source = SysinfoSource::new();
        pretend_cpu(&source, Some(cpu_ticks(100, 50, 1000)));
        let first = ask(&source, "cpu.user", 1_000_000).expect("The query must answer.");
        assert!(first[0].is_empty(), "One read of the ticks gives no share.");

        std::thread::sleep(MIN_SAMPLE_GAP);
        pretend_cpu(&source, Some(cpu_ticks(130, 60, 1100)));
        let user = ask(&source, "cpu.user", 1_002_000).expect("The query must answer.");
        let (values, config) = only_series(&user);
        assert_eq!(values, vec![Some(30.0)]);
        assert_eq!(config.unit.as_deref(), Some("percent"));
        assert_eq!((config.min, config.max), (Some(0.0), Some(100.0)));
        let system = ask(&source, "cpu.system", 1_002_000).expect("The query must answer.");
        assert_eq!(only_series(&system).0, vec![Some(10.0)]);
    }

    #[test]
    fn a_system_with_no_cpu_times_answers_an_empty_series_and_no_error() {
        let source = SysinfoSource::new();
        pretend_cpu(&source, None);
        for expr in ["cpu.user", "cpu.system"] {
            let frames = ask(&source, expr, 1_000_000)
                .unwrap_or_else(|error| panic!("{expr} must not return an error. {error}"));
            assert!(frames[0].is_empty(), "{expr} must answer no point.");
        }
    }

    /// The real machine. The test states no number of the machine.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn on_this_machine_the_two_shares_stay_inside_the_range_and_fit_in_one_machine() {
        let source = SysinfoSource::new();
        let mut now = 1_000_000;
        ask(&source, "cpu.user", now).expect("The query must answer.");
        for _ in 0..3 {
            std::thread::sleep(MIN_SAMPLE_GAP);
            now += 300;
            let user = ask(&source, "cpu.user", now).expect("The query must answer.");
            let system = ask(&source, "cpu.system", now).expect("The query must answer.");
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
        let names = block_on(SysinfoSource::new().label_values("")).unwrap();
        for name in ["cpu.user", "cpu.system"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
        }
        let error = ask(&SysinfoSource::new(), "cheese", 1_000_000)
            .unwrap_err()
            .to_string();
        assert!(error.contains("cpu.system"), "{error}");
    }

    #[test]
    fn the_list_of_the_queries_holds_the_new_names_of_macos() {
        let names = block_on(SysinfoSource::new().label_values("")).unwrap();
        for name in ["memory.apps", "memory.wired", "memory.compressed"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
        }
        let error = ask(&SysinfoSource::new(), "cheese", 1_000_000)
            .unwrap_err()
            .to_string();
        assert!(error.contains("memory.compressed"), "{error}");
    }

    #[test]
    fn the_list_of_the_queries_holds_the_new_names_of_the_kernel() {
        let names = block_on(SysinfoSource::new().label_values("")).unwrap();
        for name in ["swap.in", "swap.out", "memory.pressure"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
        }
        let error = ask(&SysinfoSource::new(), "cheese", 1_000_000)
            .unwrap_err()
            .to_string();
        assert!(error.contains("memory.pressure"), "{error}");
    }

    #[test]
    fn the_list_of_the_queries_holds_the_new_names_of_the_memory() {
        let names = block_on(SysinfoSource::new().label_values("")).unwrap();
        for name in ["memory.cache", "memory.free", "swap.bytes"] {
            assert!(names.contains(&name.to_string()), "{name} is missing.");
            Signal::parse(name).expect("The name must parse.");
        }
        let error = ask(&SysinfoSource::new(), "cheese", 1_000_000)
            .unwrap_err()
            .to_string();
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
