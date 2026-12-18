//! The code that reads the processes of this machine.
//!
//! The query `processes` returns one row for each process. A row describes one
//! thing, and not one moment, so this code keeps no store over time. It keeps
//! the list of the last sample alone.

use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sysinfo::Users;
#[cfg(not(target_os = "macos"))]
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use thunderbox_core::{Field, FieldConfig, Frame, Timestamp, Values};

#[cfg(target_os = "macos")]
use crate::macos_procs::{MacCalls, timebase};
#[cfg(target_os = "macos")]
use crate::process_table::ProcessTable;

/// The text of the query that returns the processes of this machine.
pub const PROCESSES: &str = "processes";

/// The width of the column `cputime`, in cells. The unit `duration` of
/// `thunderbox-widgets` writes its widest text, `999:59:59` or `99999999h`, in
/// 9 cells. A test of `thunderbox-dashboard` holds the two widths together
/// (ADR 0189 in docs/contributor/adr).
const CPU_TIME_WIDTH: u16 = 9;

/// The width of the column `lazy`, in cells. The header `lazy` takes four
/// cells, and the cell of the arrow of the order takes one more (ADR 0188 in
/// docs/contributor/adr). A share of four digits, such as `1250%`, fills the
/// width too. ADR 0195 in docs/contributor/adr records the width.
const LAZY_WIDTH: u16 = 5;

/// The smallest age of a process, in seconds, that the share over its life
/// divides by.
///
/// The machine gives the start of a process in whole seconds, so an age below
/// one second holds no information. A process that started in this second
/// therefore takes an age of one second.
const MIN_AGE_SECONDS: f64 = 1.0;

/// Returns the share of the processor over the life of a process, in percent.
///
/// The share is the CPU time of the process divided by its age. A value of
/// 100 is one whole core, as for the column `cpu`. The argument `cpu_time` is
/// in milliseconds. The arguments `start` and `now` are in seconds since
/// 1970-01-01 UTC, the clock of the start of a process on each system. An
/// age below [`MIN_AGE_SECONDS`] takes that age. A process that has no CPU
/// time gives 0.
fn lifetime_share(cpu_time: u64, start: u64, now: f64) -> f64 {
    let age = (now - start as f64).max(MIN_AGE_SECONDS);
    cpu_time as f64 / 1_000.0 / age * 100.0
}

/// Returns the time now, in seconds since 1970-01-01 UTC, with the part of a
/// second. A clock before 1970 gives 0.
fn seconds_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64())
}

/// One process, at the moment of the last sample.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessRow {
    /// The number that the operating system gives the process.
    pub pid: u32,
    /// The short name of the program that the process runs.
    pub name: String,
    /// The name of the effective user of the process. The text is the number of
    /// the user when the machine gives no name, and it is empty when the machine
    /// gives no number.
    pub user: String,
    /// The share of the processor that the process used since the sample
    /// before. A value of 100 is one whole core, so a process that runs on two
    /// cores reports 200.
    pub cpu: f64,
    /// The share of the processor over the life of the process, in percent.
    /// It is the CPU time divided by the age of the process. A value of 100
    /// is one whole core, as for the field `cpu`. [`lifetime_share`] states
    /// the rule.
    pub lazy: f64,
    /// The CPU time that the process used since it started, in milliseconds.
    /// The value is the sum over all cores, so a process that runs on two cores
    /// for one second adds two seconds.
    pub cpu_time: u64,
    /// The memory that the process holds in physical memory, in bytes.
    pub memory: f64,
}

/// The weight of the column `name` for its share of the free room.
///
/// The column `user` has the weight 1, so the column `name` takes three parts
/// for each part of the column `user`.
const NAME_FLEX: u32 = 3;

/// The weight of the column `user` for its share of the free room.
///
/// A panel cuts a name that does not fit, and it ends the cut text with a full
/// stop.
const USER_FLEX: u32 = 1;

/// Returns the text that the column `user` shows for one process.
///
/// This function reads nothing from the machine. The caller gives it the
/// number of the user of the process and the table of the names.
///
/// - The text is the name when `names` holds the number.
/// - The text is the number when `names` does not hold it.
/// - The text is empty when the process has no number.
fn user_text(uid: Option<u32>, names: &HashMap<u32, String>) -> String {
    match uid {
        Some(uid) => names.get(&uid).cloned().unwrap_or_else(|| uid.to_string()),
        None => String::new(),
    }
}

/// Reads the list of the users of this machine, as a table from the number of
/// a user to the name of that user.
///
/// The machine gives no name for some accounts, as for an account that has no
/// shell. This table holds no entry for such an account. [`lookup_user`] asks
/// for the name of such an account.
fn read_users() -> HashMap<u32, String> {
    Users::new_with_refreshed_list()
        .list()
        .iter()
        .filter_map(|user| Some((uid_number(user.id())?, user.name().to_string())))
        .collect()
}

/// Asks the operating system for the name of one user.
///
/// The function starts the program `id` with the options `-un` and the number
/// of the user. The program reads the user database of the machine, and the
/// program finds a system user that [`read_users`] leaves out. The function
/// returns no name when the system has no such program, when the program returns
/// an error, or when it writes no text.
#[cfg(unix)]
fn lookup_user(uid: u32) -> Option<String> {
    let output = Command::new("id")
        .arg("-un")
        .arg(uid.to_string())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let name = text.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Asks the operating system for the name of one user.
///
/// This system names a user by a value that is not a number, so the function
/// has no number to ask for. It returns no name.
#[cfg(not(unix))]
fn lookup_user(_uid: u32) -> Option<String> {
    None
}

/// Returns the number of a user, when the operating system gives a number.
#[cfg(unix)]
fn uid_number(uid: &sysinfo::Uid) -> Option<u32> {
    Some(**uid)
}

/// Returns the number of a user, when the operating system gives a number.
///
/// This system names a user by a value that is not a number, so the function
/// returns no number.
#[cfg(not(unix))]
fn uid_number(_uid: &sysinfo::Uid) -> Option<u32> {
    None
}

/// The names of the users, and the rule that says when to ask for a name.
///
/// A read of the list of the users is slow, and it opens files of the machine.
/// A lookup of one name starts a program of the system. The list changes
/// seldom. This type therefore holds these rules:
///
/// - It reads the list one time, at the first sample of the processes.
/// - It asks the lookup for a number that the list does not hold.
/// - It asks the lookup one time for each number, and it keeps the answer. The
///   answer "no name" is also an answer. The process then shows its number at
///   each sample, and the lookup does not run again for it.
/// - It never reads the list again.
struct UserNames {
    /// The reader of the list. A test gives a double that reads no machine.
    read: Box<dyn FnMut() -> HashMap<u32, String> + Send>,
    /// The lookup of one name. A test gives a double that reads no machine.
    lookup: Box<dyn FnMut(u32) -> Option<String> + Send>,
    /// The names that the list and the lookup gave.
    names: HashMap<u32, String>,
    /// The numbers that the lookup already answered, with a name or with none.
    asked: HashSet<u32>,
    /// True after the first read.
    loaded: bool,
}

impl UserNames {
    /// Returns a table that uses `read` to read the list of the users.
    ///
    /// The table uses `lookup` to ask for the name of a number that the list
    /// does not hold.
    ///
    /// The table reads nothing and asks nothing until the first call of
    /// [`UserNames::resolve`].
    fn new(
        read: impl FnMut() -> HashMap<u32, String> + Send + 'static,
        lookup: impl FnMut(u32) -> Option<String> + Send + 'static,
    ) -> Self {
        Self {
            read: Box::new(read),
            lookup: Box::new(lookup),
            names: HashMap::new(),
            asked: HashSet::new(),
            loaded: false,
        }
    }

    /// Returns a table that asks the operating system of this machine.
    fn system() -> Self {
        Self::new(read_users, lookup_user)
    }

    /// Returns the text of the column `user` for each number in `uids`.
    ///
    /// The function reads the list and asks the lookup when it is due, as the
    /// type states.
    fn resolve(&mut self, uids: &[Option<u32>]) -> Vec<String> {
        if !self.loaded {
            self.names = (self.read)();
            self.loaded = true;
        }
        for uid in uids.iter().flatten() {
            if self.names.contains_key(uid) || !self.asked.insert(*uid) {
                continue;
            }
            if let Some(name) = (self.lookup)(*uid) {
                self.names.insert(*uid, name);
            }
        }
        uids.iter()
            .map(|uid| user_text(*uid, &self.names))
            .collect()
    }
}

/// One process as the reader of this system gives it, before the table of the
/// users names its user.
struct ReadRow {
    /// The number of the process.
    pid: u32,
    /// The short name of the program that the process runs.
    name: String,
    /// The number of the effective user of the process, when the system gives
    /// one.
    uid: Option<u32>,
    /// The share of the processor since the sample before, in percent.
    cpu: f64,
    /// The CPU time since the start of the process, in milliseconds.
    cpu_time: u64,
    /// The memory that the process holds in physical memory, in bytes.
    memory: f64,
    /// The moment when the process started, in whole seconds since the start
    /// of 1970. The column `lazy` reads it (ADR 0195 in docs/contributor/adr).
    start: u64,
}

/// The reader of the processes of macOS.
///
/// The reader calls the kernel of macOS through the module `macos_procs`. One
/// sample makes one call for the list and one call for the numbers of each
/// process. The crate `sysinfo` 0.38.4 made five calls for each process.
/// ADR 0197 in `docs/contributor/adr` records the decision.
#[cfg(target_os = "macos")]
struct Reader {
    /// The numbers of the sample before.
    table: ProcessTable,
    /// The moment that the table measures each sample from.
    origin: Instant,
}

#[cfg(target_os = "macos")]
impl Reader {
    /// Returns a reader that has taken no sample.
    fn new() -> Self {
        Self {
            table: ProcessTable::new(timebase()),
            origin: Instant::now(),
        }
    }

    /// Reads every process of the machine.
    fn read(&mut self) -> Vec<ReadRow> {
        let at = u64::try_from(self.origin.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.table
            .read(&mut MacCalls, at)
            .into_iter()
            .map(|row| ReadRow {
                pid: row.pid,
                name: row.name,
                uid: Some(row.uid),
                cpu: row.cpu,
                cpu_time: row.cpu_time,
                memory: row.memory as f64,
                // The list of the kernel gives the start in microseconds.
                start: row.start / 1_000_000,
            })
            .collect()
    }
}

/// The reader of the processes of a system that is not macOS.
///
/// The reader holds a `System` of its own, and it shares no `System` with the
/// signal `cpu`. The `sysinfo` crate measures the share of a process against
/// the time of the processor between two refreshes. Each refresh of the
/// processes therefore reads the time of the processor again. A shared
/// `System` would then measure the signal `cpu` over a shorter period than the
/// time between two of its own samples.
#[cfg(not(target_os = "macos"))]
struct Reader {
    system: System,
}

#[cfg(not(target_os = "macos"))]
impl Reader {
    /// Returns a reader that has taken no sample.
    fn new() -> Self {
        Self {
            system: System::new(),
        }
    }

    /// Reads every process of the machine.
    fn read(&mut self) -> Vec<ReadRow> {
        // The reader asks for no task. A task is a thread of a process, and
        // `sysinfo` otherwise lists each thread as a process of its own. A
        // thread of the kernel stays in the list, because the kernel runs it as
        // a process of its own.
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                // The share of the processor and the CPU time of the process
                // both need this kind of refresh.
                .with_cpu()
                .with_memory()
                // The number of the user does not change for a process, so
                // `sysinfo` reads it one time for each process.
                .with_user(UpdateKind::OnlyIfNotSet)
                .without_tasks(),
        );
        self.system
            .processes()
            .values()
            .map(|process| ReadRow {
                pid: process.pid().as_u32(),
                name: process.name().to_string_lossy().into_owned(),
                // The effective user decides the rights of the process, so
                // the row takes it on each system. ADR 0197 in
                // docs/contributor/adr records the rule.
                uid: process.effective_user_id().and_then(uid_number),
                cpu: f64::from(process.cpu_usage()),
                cpu_time: process.accumulated_cpu_time(),
                memory: process.memory() as f64,
                start: process.start_time(),
            })
            .collect()
    }
}

/// The reader that takes one sample of the processes of this machine.
///
/// On macOS the reader calls the kernel itself. On every other system it reads
/// the processes through the crate `sysinfo`. The compiler makes the choice, and
/// ADR 0197 in `docs/contributor/adr` records it.
pub struct ProcessSampler {
    /// The reader of this system.
    reader: Reader,
    /// The names of the users of the processes.
    users: UserNames,
    /// The list of the last sample.
    list: ProcessList,
    /// The moment of the last sample, on the clock that measures a gap.
    last: Option<Instant>,
    /// A report and a pause that a test puts at the start of each read of the
    /// processes. The reader sends one message on the channel, and it then
    /// waits for the time.
    #[cfg(test)]
    pub(crate) during_read: Option<(std::sync::mpsc::Sender<()>, Duration)>,
}

/// The list of the processes of one sample, and the moment of that sample.
///
/// The thread of the list takes a list from its sampler and gives it to the
/// queries. A query then builds its frame from the list, and it takes no
/// sample. ADR 0171 in `docs/contributor/adr` records the rule.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProcessList {
    /// The processes of the sample, in the order of their number.
    rows: Vec<ProcessRow>,
    /// The moment when the machine produced the sample. It is `None` before
    /// the first sample.
    taken_at: Option<Timestamp>,
}

impl Default for ProcessSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessSampler {
    /// Returns a reader that has taken no sample.
    ///
    /// The reader reads no process until a query asks for the list. A dashboard
    /// that shows no list of processes therefore pays nothing for this
    /// reader.
    pub fn new() -> Self {
        Self::with_users(UserNames::system())
    }

    /// Returns a reader that takes the names of the users from `users`.
    fn with_users(users: UserNames) -> Self {
        Self {
            reader: Reader::new(),
            users,
            list: ProcessList::default(),
            last: None,
            #[cfg(test)]
            during_read: None,
        }
    }

    /// Reads the processes again when `gap` has passed since the last sample.
    ///
    /// Two panels can show the processes, and both panels ask in one refresh.
    /// The gap stops the second query from a second sample.
    ///
    /// The first sample reports a share of 0 for every process. A share needs
    /// two samples, as it does for the signal `cpu`.
    ///
    /// The method returns `true` when it took a sample.
    pub fn sample_if_due(&mut self, now: Timestamp, gap: Duration) -> bool {
        if self.last.is_some_and(|at| at.elapsed() < gap) {
            return false;
        }
        self.last = Some(Instant::now());
        self.sample(now);
        true
    }

    /// Reads the processes again, and gives the list the moment `now`.
    ///
    /// The thread of the list calls this method at each interval. A query in
    /// the mode `query` calls [`ProcessSampler::sample_if_due`] instead.
    pub fn sample(&mut self, now: Timestamp) {
        #[cfg(test)]
        if let Some((started, pause)) = &self.during_read {
            let _ = started.send(());
            std::thread::sleep(*pause);
        }
        let read = self.reader.read();
        let uids: Vec<Option<u32>> = read.iter().map(|row| row.uid).collect();
        let users = self.users.resolve(&uids);
        // The start of a process is a time of the wall clock, in whole
        // seconds, so the age reads the wall clock too.
        let wall = seconds_now();
        let mut rows: Vec<ProcessRow> = read
            .into_iter()
            .zip(users)
            .map(|(row, user)| ProcessRow {
                pid: row.pid,
                user,
                name: row.name,
                cpu: row.cpu,
                lazy: lifetime_share(row.cpu_time, row.start, wall),
                cpu_time: row.cpu_time,
                memory: row.memory,
            })
            .collect();
        // The map of `sysinfo` holds no order, and the list of macOS holds the
        // newest process first. A panel keeps the order of the data for two
        // rows that hold the same number. An order that changed
        // on each sample would move those rows on each refresh.
        rows.sort_by_key(|row| row.pid);
        self.list = ProcessList {
            rows,
            taken_at: Some(now),
        };
    }

    /// Returns the list of the last sample, and leaves an empty list in the
    /// reader.
    ///
    /// The next sample builds a new list from the machine, so the reader needs
    /// no copy of the old one.
    pub fn take_list(&mut self) -> ProcessList {
        std::mem::take(&mut self.list)
    }

    /// Returns the frame of the last sample, for a window from `from` to `to`.
    ///
    /// [`ProcessList::frame`] states the rule.
    #[cfg(test)]
    pub fn frame(&self, from: Timestamp, to: Timestamp) -> Frame {
        self.list.frame(from, to)
    }
}

impl ProcessList {
    /// Returns the moment of the sample of this list.
    #[cfg(test)]
    pub fn taken_at(&self) -> Option<Timestamp> {
        self.taken_at
    }

    /// Returns the frame of this list, for a window from `from` to `to`.
    ///
    /// The frame holds the rows only when the window holds the moment of the
    /// sample. This data source keeps no list of processes from the past. A
    /// window that a person moved into the past therefore holds the columns
    /// and no row. The panel then reports that it has no data.
    pub fn frame(&self, from: Timestamp, to: Timestamp) -> Frame {
        let inside = self.taken_at.is_some_and(|at| from <= at && at <= to);
        let rows: &[ProcessRow] = if inside { &self.rows } else { &[] };
        let text = |values: Vec<String>, name: &str| Field {
            name: name.to_string(),
            values: Values::Str(values.into_iter().map(Some).collect()),
            ..Default::default()
        };
        let number = |values: Vec<f64>, name: &str, unit: &str| {
            Field::f64(name, values.into_iter().map(Some).collect()).with_config(FieldConfig {
                unit: Some(unit.to_string()),
                min: Some(0.0),
                width: Some(4),
                ..Default::default()
            })
        };
        // The memory column holds bytes in the short form. A panel then writes
        // the letter of the scale alone, as in `855Mi`. The column takes five
        // cells, because the letters of the IEC scale hold two characters.
        let memory = |values: Vec<f64>, name: &str| {
            Field::f64(name, values.into_iter().map(Some).collect()).with_config(FieldConfig {
                unit: Some("bytes".to_string()),
                short: Some(true),
                min: Some(0.0),
                width: Some(5),
                ..Default::default()
            })
        };
        // The number of a process is a name, and not a quantity. The column
        // is an identifier, so a panel writes every digit of 1234 and never
        // writes `1.2K`. A top panel that states no `sort` field does not take
        // it for its order.
        let identifier = |values: Vec<f64>, name: &str| {
            Field::f64(name, values.into_iter().map(Some).collect()).with_config(FieldConfig {
                identifier: true,
                width: Some(6),
                ..Default::default()
            })
        };
        // The CPU time is a number of whole seconds with the unit `duration`.
        // A panel writes it in the form `H:MM:SS`, and a sort puts the largest
        // time first. The column drops the part of a second, as the program
        // `ps` does (ADR 0189 in docs/contributor/adr).
        let cpu_time = Field::f64(
            "cputime",
            rows.iter()
                .map(|r| Some((r.cpu_time / 1_000) as f64))
                .collect(),
        )
        .with_config(FieldConfig {
            unit: Some("duration".to_string()),
            min: Some(0.0),
            width: Some(CPU_TIME_WIDTH),
            ..Default::default()
        });
        // The share over the life of each process. A top panel in the order of
        // this column moves each busy row up to the top, by the rule of btop.
        // ADR 0195 in docs/contributor/adr records the rule.
        let lazy = Field::f64("lazy", rows.iter().map(|r| Some(r.lazy)).collect()).with_config(
            FieldConfig {
                unit: Some("percent".to_string()),
                min: Some(0.0),
                width: Some(LAZY_WIDTH),
                lift_by: Some("cpu".to_string()),
                ..Default::default()
            },
        );
        Frame::named(
            PROCESSES,
            vec![
                identifier(rows.iter().map(|r| f64::from(r.pid)).collect(), "pid"),
                // The columns `name` and `user` have no width, so they share the
                // room that the fixed columns leave. The weights give `name` three
                // parts and `user` one part. A panel cuts a longer text.
                text(rows.iter().map(|r| r.name.clone()).collect(), "name").with_config(
                    FieldConfig {
                        flex: Some(NAME_FLEX),
                        ..Default::default()
                    },
                ),
                text(rows.iter().map(|r| r.user.clone()).collect(), "user").with_config(
                    FieldConfig {
                        flex: Some(USER_FLEX),
                        ..Default::default()
                    },
                ),
                number(rows.iter().map(|r| r.cpu).collect(), "cpu", "percent"),
                lazy,
                cpu_time,
                memory(rows.iter().map(|r| r.memory).collect(), "MemB"),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    /// The gap that the tests of this module wait between two samples.
    const GAP: Duration = Duration::from_millis(250);

    /// Returns the number of each process of a frame, in the order of the rows.
    fn pids(frame: &Frame) -> Vec<u32> {
        let Values::F64(values) = &frame.fields[0].values else {
            panic!("The first column must hold numbers. {:?}", frame.fields[0]);
        };
        values
            .iter()
            .map(|v| {
                v.map(|number| number as u32)
                    .expect("Each row must hold the number of its process.")
            })
            .collect()
    }

    #[test]
    fn a_sample_lists_this_process() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        assert!(
            pids(&frame).contains(&std::process::id()),
            "The list must hold the process that runs this test."
        );
    }

    #[test]
    fn the_column_pid_holds_numbers_and_is_an_identifier() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let pid = &frame.fields[0];
        assert_eq!(pid.name, "pid");
        assert!(matches!(pid.values, Values::F64(_)), "{pid:?}");
        assert!(pid.config.identifier, "{pid:?}");
        assert!(
            !pid.is_numeric(),
            "The number of a process is not a series, so it never gives the order."
        );
        assert!(
            frame.fields[1..].iter().all(|f| !f.config.identifier),
            "Only the column pid is an identifier."
        );
    }

    #[test]
    fn every_column_holds_one_value_for_each_process() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["pid", "name", "user", "cpu", "lazy", "cputime", "MemB"]
        );
        let rows = frame.len();
        assert!(rows > 0, "A machine runs at least one process.");
        assert!(
            frame.fields.iter().all(|f| f.len() == rows),
            "The fifth duty of a data source asks for one length."
        );
        assert_eq!(frame.fields[3].config.unit.as_deref(), Some("percent"));
        assert_eq!(frame.fields[4].config.unit.as_deref(), Some("percent"));
        assert_eq!(frame.fields[6].config.unit.as_deref(), Some("bytes"));
        assert_eq!(
            frame.fields[6].config.short,
            Some(true),
            "The column MemB takes the short form, so a panel writes `855Mi`."
        );
        assert_eq!(
            frame.fields[6].config.scale, None,
            "The column MemB leaves the scale to the panel."
        );
    }

    #[test]
    fn the_columns_state_the_widths_of_the_process_list() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let widths: Vec<Option<u16>> = frame.fields.iter().map(|f| f.config.width).collect();
        assert_eq!(
            widths,
            vec![Some(6), None, None, Some(4), Some(5), Some(9), Some(5)]
        );
    }

    #[test]
    fn the_column_cputime_holds_whole_seconds_with_the_unit_duration() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let column = &frame.fields[5];
        assert_eq!(column.name, "cputime");
        assert!(column.is_numeric(), "The column is a series of numbers.");
        assert_eq!(column.config.unit.as_deref(), Some("duration"));
        assert_eq!(column.config.width, Some(CPU_TIME_WIDTH));
        assert_eq!(column.config.min, Some(0.0));
        let Values::F64(values) = &column.values else {
            panic!("The column cputime must hold numbers. {column:?}");
        };
        assert!(
            !values.is_empty()
                && values
                    .iter()
                    .all(|v| v.is_some_and(|seconds| seconds >= 0.0 && seconds.fract() == 0.0)),
            "Each value must be a whole number of seconds. {values:?}"
        );
    }

    /// The frame drops the part of a second, as the program `ps` does.
    #[test]
    fn the_column_cputime_drops_the_part_of_a_second() {
        let row = |cpu_time: u64| ProcessRow {
            pid: 1,
            name: "init".into(),
            user: "root".into(),
            cpu: 0.0,
            lazy: 0.0,
            cpu_time,
            memory: 0.0,
        };
        let list = ProcessList {
            rows: vec![row(0), row(999), row(59_999), row(187_000)],
            taken_at: Some(1_000),
        };
        let frame = list.frame(0, 2_000);
        let Values::F64(values) = &frame.fields[5].values else {
            panic!("The column cputime must hold numbers.");
        };
        assert_eq!(values, &vec![Some(0.0), Some(0.0), Some(59.0), Some(187.0)]);
    }

    #[test]
    fn a_sample_reports_the_cpu_time_that_this_machine_gives() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let list = sampler.take_list();
        let largest = list.rows.iter().map(|row| row.cpu_time).max();
        println!("The largest CPU time of a process: {largest:?} ms.");
        assert!(
            largest.is_some_and(|ms| ms > 0),
            "The refresh must ask for the CPU time, so a machine that runs for a while \
             gives a value above 0. {largest:?}"
        );
    }

    #[test]
    fn the_rows_come_in_the_order_of_the_number_of_each_process() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let pids = pids(&sampler.frame(0, 2_000));
        assert!(
            pids.windows(2).all(|pair| pair[0] < pair[1]),
            "A panel keeps the order of the data for a tie, so the order must not change. \
             {pids:?}"
        );
    }

    /// A process that runs two threads appears one time. `sysinfo` lists each
    /// thread as a process of its own when a refresh reads the tasks.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_thread_of_this_process_is_not_a_row_of_its_own() {
        let (send, receive) = std::sync::mpsc::channel();
        let (stop, wait) = std::sync::mpsc::channel::<()>();
        let worker = std::thread::spawn(move || {
            // The link names the thread as `process/task/thread`.
            let link = std::fs::read_link("/proc/thread-self").expect("Linux holds this link.");
            let thread: u32 = link
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.parse().ok())
                .expect("The link ends with the number of the thread.");
            send.send(thread)
                .expect("The test must receive the number.");
            let _ = wait.recv();
        });
        let thread = receive.recv().expect("The thread must report its number.");
        assert_ne!(
            thread,
            std::process::id(),
            "A new thread holds a number of its own."
        );

        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let pids = pids(&sampler.frame(0, 2_000));
        stop.send(()).expect("The thread must still wait.");
        worker.join().expect("The thread must end.");

        assert!(pids.contains(&std::process::id()));
        assert!(
            !pids.contains(&thread),
            "A thread of this process must not appear as a process. {thread}"
        );
    }

    /// Holds one core of the processor for this long.
    fn spin(time: Duration) {
        let end = Instant::now() + time;
        let mut spins: u64 = 0;
        while Instant::now() < end {
            spins = std::hint::black_box(spins.wrapping_add(1));
        }
    }

    /// The process must use the processor before the first sample as well.
    /// Version 0.38.4 of `sysinfo` reports no share for a process that held no
    /// time of the processor at the sample before. `compute_cpu_usage` in
    /// `src/unix/linux/process.rs` returns early in that state. A test program
    /// that starts this test first holds less than one tick of 10 milliseconds
    /// at that sample. This test then failed 30 times of 30, and the sandbox
    /// of Nix ran it in that way.
    #[test]
    fn a_second_sample_reports_the_share_of_a_busy_process() {
        spin(Duration::from_millis(100));
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        spin(Duration::from_millis(400));
        sampler.sample_if_due(1_400, GAP);
        let me = sampler
            .list
            .rows
            .iter()
            .find(|row| row.pid == std::process::id())
            .expect("The list must hold this process.");
        assert!(
            me.cpu > 0.0,
            "This process held a core for 400 milliseconds. It reports {}.",
            me.cpu
        );
        assert!(me.memory > 0.0, "This process holds memory.");
    }

    #[test]
    fn two_queries_close_together_take_one_sample_only() {
        // The gap starts before the sampler reads every process, and that read
        // can take more than 250 milliseconds on a loaded machine. A gap of one
        // minute holds the rule on any machine.
        let gap = Duration::from_secs(60);
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, gap);
        sampler.sample_if_due(1_100, gap);
        assert_eq!(
            sampler.list.taken_at,
            Some(1_000),
            "Two panels that ask in one refresh must share one sample."
        );
    }

    #[test]
    fn a_window_that_does_not_hold_the_sample_returns_the_columns_and_no_row() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000_000, GAP);
        for (from, to) in [(0, 60_000), (1_000_001, 2_000_000)] {
            let frame = sampler.frame(from, to);
            assert_eq!(frame.fields.len(), 7, "The columns must stay.");
            assert!(
                frame.is_empty(),
                "This data source keeps no list from the past. {from} {to}"
            );
        }
        assert!(
            !sampler.frame(1_000_000, 1_000_000).is_empty(),
            "A window that ends at the moment of the sample holds it."
        );
    }

    /// Returns a table of two users, as a machine can hold it.
    fn two_users() -> HashMap<u32, String> {
        HashMap::from([(0, "root".to_string()), (1000, "build".to_string())])
    }

    /// Returns a reader of the users that is a double. It returns `users`, and
    /// it adds one to `count` at each read. It reads no data of this machine.
    fn counted_reader(
        users: HashMap<u32, String>,
        count: &Arc<AtomicUsize>,
    ) -> impl FnMut() -> HashMap<u32, String> + Send + 'static {
        let count = Arc::clone(count);
        move || {
            count.fetch_add(1, Ordering::SeqCst);
            users.clone()
        }
    }

    #[test]
    fn a_known_identifier_gives_the_name_of_its_user() {
        assert_eq!(user_text(Some(0), &two_users()), "root");
        assert_eq!(user_text(Some(1000), &two_users()), "build");
    }

    #[test]
    fn an_unknown_identifier_gives_the_identifier_as_a_number() {
        assert_eq!(user_text(Some(501), &two_users()), "501");
        assert_eq!(
            user_text(Some(4_294_967_294), &HashMap::new()),
            "4294967294"
        );
    }

    #[test]
    fn a_process_with_no_identifier_gives_an_empty_text() {
        assert_eq!(user_text(None, &two_users()), "");
        assert_eq!(user_text(None, &HashMap::new()), "");
    }

    /// Returns a lookup that is a double. It names each number that `answers`
    /// holds, and it adds the asked number to `asked` at each call. It reads no
    /// data of this machine.
    fn counted_lookup(
        answers: HashMap<u32, String>,
        asked: &Arc<Mutex<Vec<u32>>>,
    ) -> impl FnMut(u32) -> Option<String> + Send + 'static {
        let asked = Arc::clone(asked);
        move |uid| {
            asked.lock().unwrap().push(uid);
            answers.get(&uid).cloned()
        }
    }

    /// Returns a table of one name that only the lookup holds.
    fn lookup_answers() -> HashMap<u32, String> {
        HashMap::from([(777, "mail".to_string())])
    }

    #[test]
    fn the_list_of_the_users_is_read_one_time_for_many_samples() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut names = UserNames::new(
            counted_reader(two_users(), &count),
            counted_lookup(HashMap::new(), &asked),
        );
        assert_eq!(
            count.load(Ordering::SeqCst),
            0,
            "A new reader reads nothing."
        );
        for _ in 0..10 {
            let texts = names.resolve(&[Some(0), Some(1000), None]);
            assert_eq!(texts, vec!["root", "build", ""]);
        }
        assert_eq!(
            count.load(Ordering::SeqCst),
            1,
            "Ten samples of known users must read the list one time."
        );
    }

    #[test]
    fn an_identifier_of_the_first_list_does_not_reach_the_lookup() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut names = UserNames::new(
            counted_reader(two_users(), &count),
            counted_lookup(lookup_answers(), &asked),
        );
        let texts = names.resolve(&[Some(0), Some(1000), None]);
        assert_eq!(texts, vec!["root", "build", ""]);
        assert!(
            asked.lock().unwrap().is_empty(),
            "The list names 0 and 1000, and a process with no number has nothing to ask."
        );
    }

    #[test]
    fn an_identifier_that_the_lookup_names_gives_the_name() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut names = UserNames::new(
            counted_reader(two_users(), &count),
            counted_lookup(lookup_answers(), &asked),
        );
        assert_eq!(
            names.resolve(&[Some(777)]),
            vec!["mail"],
            "The list does not hold 777, so the lookup must name it."
        );
    }

    #[test]
    fn an_identifier_that_the_lookup_does_not_name_gives_the_number() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut names = UserNames::new(
            counted_reader(two_users(), &count),
            counted_lookup(lookup_answers(), &asked),
        );
        assert_eq!(names.resolve(&[Some(241)]), vec!["241"]);
    }

    #[test]
    fn one_call_gives_the_name_the_number_and_the_empty_text_for_the_three_cases() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut names = UserNames::new(
            counted_reader(two_users(), &count),
            counted_lookup(lookup_answers(), &asked),
        );
        let texts = names.resolve(&[Some(0), Some(777), Some(241), None]);
        assert_eq!(texts, vec!["root", "mail", "241", ""]);
    }

    #[test]
    fn the_lookup_runs_one_time_for_an_identifier_across_many_samples() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut names = UserNames::new(
            counted_reader(two_users(), &count),
            counted_lookup(lookup_answers(), &asked),
        );
        for _ in 0..10 {
            let texts = names.resolve(&[Some(0), Some(777), Some(241), Some(241)]);
            assert_eq!(texts, vec!["root", "mail", "241", "241"]);
        }
        let mut asked = asked.lock().unwrap().clone();
        asked.sort_unstable();
        assert_eq!(
            asked,
            vec![241, 777],
            "Each identifier must reach the lookup one time, also the one with no name."
        );
    }

    #[test]
    fn a_new_identifier_does_not_read_the_list_again() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut names = UserNames::new(
            counted_reader(two_users(), &count),
            counted_lookup(lookup_answers(), &asked),
        );
        names.resolve(&[Some(0)]);
        names.resolve(&[Some(0), Some(777), Some(241)]);
        assert_eq!(
            count.load(Ordering::SeqCst),
            1,
            "The lookup names a new identifier, so the list needs no second read."
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_machine_names_the_identifier_0_root() {
        assert_eq!(lookup_user(0).as_deref(), Some("root"));
    }

    #[test]
    fn a_sampler_reads_the_list_of_the_users_one_time_for_many_samples() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut sampler = ProcessSampler::with_users(UserNames::new(
            counted_reader(HashMap::new(), &count),
            counted_lookup(HashMap::new(), &asked),
        ));
        for at in 0..5 {
            sampler.sample_if_due(1_000 * at, Duration::ZERO);
        }
        assert_eq!(
            count.load(Ordering::SeqCst),
            1,
            "Five samples must read the list one time."
        );
        let asked = asked.lock().unwrap();
        let mut once = asked.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(
            asked.len(),
            once.len(),
            "Five samples must ask for an identifier one time. {asked:?}"
        );
    }

    #[test]
    fn the_frame_holds_the_seven_columns_in_order_with_their_widths() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let columns: Vec<(&str, Option<u16>)> = frame
            .fields
            .iter()
            .map(|f| (f.name.as_str(), f.config.width))
            .collect();
        assert_eq!(
            columns,
            vec![
                ("pid", Some(6)),
                ("name", None),
                ("user", None),
                ("cpu", Some(4)),
                ("lazy", Some(5)),
                ("cputime", Some(9)),
                ("MemB", Some(5)),
            ]
        );
    }

    #[test]
    fn the_frame_states_the_weights_of_the_columns_name_and_user_and_no_width_for_user() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let weights: Vec<Option<u32>> = frame.fields.iter().map(|f| f.config.flex).collect();
        assert_eq!(
            weights,
            vec![None, Some(3), Some(1), None, None, None, None]
        );
        assert_eq!(frame.fields[2].name, "user");
        assert_eq!(frame.fields[2].config.width, None);
        assert_eq!(frame.fields[1].config.width, None);
    }

    #[test]
    fn the_column_user_is_text_and_no_identifier_rule_reaches_it() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let user = &frame.fields[2];
        assert_eq!(user.name, "user");
        assert!(matches!(user.values, Values::Str(_)), "{user:?}");
        assert!(!user.config.identifier, "A name is not an identifier.");
        assert!(!user.is_numeric(), "A name is not a series.");
        assert_eq!(user.config.unit, None);
    }

    #[test]
    fn the_column_user_holds_the_text_that_the_rule_gives_for_each_process() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut sampler = ProcessSampler::with_users(UserNames::new(
            counted_reader(HashMap::new(), &count),
            counted_lookup(HashMap::new(), &asked),
        ));
        sampler.sample_if_due(1_000, GAP);
        let Values::Str(texts) = &sampler.frame(0, 2_000).fields[2].values else {
            panic!("The column user must hold text.");
        };
        // The double names no user, so each text is a number or empty.
        assert!(
            texts.iter().all(|t| t
                .as_deref()
                .is_some_and(|t| t.chars().all(|c| c.is_ascii_digit()))),
            "{texts:?}"
        );
    }

    /// On macOS the list of the kernel gives the number of the user of each
    /// process, also of a process of another user. ADR 0197 in
    /// `docs/contributor/adr` records the rule.
    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_each_process_shows_the_number_of_its_user() {
        let count = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let mut sampler = ProcessSampler::with_users(UserNames::new(
            counted_reader(HashMap::new(), &count),
            counted_lookup(HashMap::new(), &asked),
        ));
        sampler.sample_if_due(1_000, GAP);
        let Values::Str(texts) = &sampler.frame(0, 2_000).fields[2].values else {
            panic!("The column user must hold text.");
        };
        assert!(
            texts.iter().all(|t| t
                .as_deref()
                .is_some_and(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()))),
            "The double names no user, so each text must be a number. {texts:?}"
        );
    }

    #[test]
    fn a_reader_that_took_no_sample_returns_no_row() {
        let frame = ProcessSampler::new().frame(Timestamp::MIN, Timestamp::MAX);
        assert_eq!(frame.fields.len(), 7);
        assert!(frame.is_empty());
    }

    #[test]
    fn the_column_lazy_holds_the_share_over_the_life_and_lifts_by_the_column_cpu() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let lazy = &frame.fields[4];
        assert_eq!(lazy.name, "lazy");
        assert!(lazy.is_numeric(), "The column is a series of numbers.");
        assert_eq!(lazy.config.unit.as_deref(), Some("percent"));
        assert_eq!(lazy.config.min, Some(0.0));
        assert_eq!(lazy.config.width, Some(LAZY_WIDTH));
        assert_eq!(lazy.config.lift_by.as_deref(), Some("cpu"));
        assert!(
            frame
                .fields
                .iter()
                .filter(|f| f.name != "lazy")
                .all(|f| f.config.lift_by.is_none()),
            "Only the column lazy lifts its rows."
        );
        let Values::F64(values) = &lazy.values else {
            panic!("The column lazy must hold numbers. {lazy:?}");
        };
        assert!(
            values
                .iter()
                .all(|v| v.is_some_and(|share| share.is_finite() && share >= 0.0)),
            "Each share must be a finite number of 0 or more. {values:?}"
        );
    }

    #[test]
    fn the_frame_gives_each_row_its_share_over_the_life() {
        let row = |pid: u32, lazy: f64| ProcessRow {
            pid,
            name: "init".into(),
            user: "root".into(),
            cpu: 0.0,
            lazy,
            cpu_time: 0,
            memory: 0.0,
        };
        let list = ProcessList {
            rows: vec![row(1, 12.5), row(2, 0.0), row(3, 250.0)],
            taken_at: Some(1_000),
        };
        let Values::F64(values) = &list.frame(0, 2_000).fields[4].values else {
            panic!("The column lazy must hold numbers.");
        };
        assert_eq!(values, &vec![Some(12.5), Some(0.0), Some(250.0)]);
    }

    #[test]
    fn the_share_over_the_life_is_the_cpu_time_over_the_age() {
        // One minute of CPU time over a life of two minutes is half a core.
        assert_eq!(lifetime_share(60_000, 1_000, 1_120.0), 50.0);
        // Two cores for the whole life give 200.
        assert_eq!(lifetime_share(20_000, 1_000, 1_010.0), 200.0);
        assert_eq!(
            lifetime_share(0, 1_000, 5_000.0),
            0.0,
            "No CPU time gives 0."
        );
    }

    #[test]
    fn a_process_younger_than_one_second_takes_an_age_of_one_second() {
        assert_eq!(lifetime_share(500, 1_000, 1_000.25), 50.0);
        assert_eq!(
            lifetime_share(500, 1_000, 999.0),
            50.0,
            "A start after the time now also takes one second."
        );
        assert_eq!(lifetime_share(500, 1_000, 1_002.0), 25.0);
    }

    #[test]
    fn a_sample_gives_this_process_a_share_over_its_life() {
        spin(Duration::from_millis(300));
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let me = sampler
            .list
            .rows
            .iter()
            .find(|row| row.pid == std::process::id())
            .expect("The list must hold this process.");
        println!(
            "This process: CPU time {} ms, share over the life {}.",
            me.cpu_time, me.lazy
        );
        // The test runs in a process of its own. That process started a few
        // seconds ago at most, so its share over its life is well above 1
        // percent. A start of 1970 would give a share near 0.
        assert!(
            me.lazy > 1.0,
            "This process held a core for 300 milliseconds. It reports {}.",
            me.lazy
        );
    }
}
