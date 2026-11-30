//! The code that reads the processes of this machine.
//!
//! The query `processes` returns one row for each process. A row describes one
//! thing, and not one moment, so this code keeps no store over time. It keeps
//! the list of the last sample alone.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};
use thunderbox_core::{Field, FieldConfig, Frame, Timestamp, Values};

/// The text of the query that returns the processes of this machine.
pub const PROCESSES: &str = "processes";

/// One process, at the moment of the last sample.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessRow {
    /// The number that the operating system gives the process.
    pub pid: u32,
    /// The short name of the program that the process runs.
    pub name: String,
    /// The name of the user who owns the process. The text is the number of
    /// the user when the machine gives no name, and it is empty when the machine
    /// gives no number.
    pub user: String,
    /// The share of the processor that the process used since the sample
    /// before. A value of 100 is one whole core, so a process that runs on two
    /// cores reports 200.
    pub cpu: f64,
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
/// shell. This table holds no entry for such an account.
fn read_users() -> HashMap<u32, String> {
    Users::new_with_refreshed_list()
        .list()
        .iter()
        .filter_map(|user| Some((uid_number(user.id())?, user.name().to_string())))
        .collect()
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

/// The names of the users, and the rule that says when to read them again.
///
/// A read of the list of the users is slow, and it opens files of the machine.
/// The list changes seldom. This type therefore holds these rules:
///
/// - It reads the list one time, at the first sample of the processes.
/// - It reads the list again when a process holds a number that the table does
///   not hold, and that no earlier read named.
/// - It never reads the list for a number that an earlier read did not name.
///   The machine lists no name for some accounts, so such a process shows its
///   number at each sample. A read at each sample would give no new name.
struct UserNames {
    /// The reader of the list. A test gives a double that reads no machine.
    read: Box<dyn FnMut() -> HashMap<u32, String> + Send>,
    /// The table of the last read.
    names: HashMap<u32, String>,
    /// The numbers that the last reads did not name.
    unnamed: HashSet<u32>,
    /// True after the first read.
    loaded: bool,
}

impl UserNames {
    /// Returns a table that uses `read` to read the list of the users.
    ///
    /// The table reads nothing until the first call of
    /// [`UserNames::resolve`].
    fn new(read: impl FnMut() -> HashMap<u32, String> + Send + 'static) -> Self {
        Self {
            read: Box::new(read),
            names: HashMap::new(),
            unnamed: HashSet::new(),
            loaded: false,
        }
    }

    /// Returns a table that reads the users of this machine.
    fn system() -> Self {
        Self::new(read_users)
    }

    /// Returns the text of the column `user` for each number in `uids`.
    ///
    /// The function reads the list of the users when it is due, as the type
    /// states.
    fn resolve(&mut self, uids: &[Option<u32>]) -> Vec<String> {
        let known =
            |this: &Self, uid: u32| this.names.contains_key(&uid) || this.unnamed.contains(&uid);
        let due = !self.loaded || uids.iter().flatten().any(|uid| !known(self, *uid));
        if due {
            self.names = (self.read)();
            self.loaded = true;
            for uid in uids.iter().flatten() {
                if !self.names.contains_key(uid) {
                    self.unnamed.insert(*uid);
                }
            }
        }
        uids.iter()
            .map(|uid| user_text(*uid, &self.names))
            .collect()
    }
}

/// The reader that takes one sample of the processes of this machine.
///
/// The reader holds a `System` of its own, and it shares no `System` with the
/// signal `cpu`. The `sysinfo` crate measures the share of a process against
/// the time of the processor between two refreshes. Each refresh of the
/// processes therefore reads the time of the processor again. A shared
/// `System` would then measure the signal `cpu` over a shorter period than the
/// time between two of its own samples.
pub struct ProcessSampler {
    system: System,
    /// The names of the users of the processes.
    users: UserNames,
    /// The processes of the last sample, in the order of their number.
    rows: Vec<ProcessRow>,
    /// The moment when the machine produced the last sample.
    taken_at: Option<Timestamp>,
    /// The moment of the last sample, on the clock that measures a gap.
    last: Option<Instant>,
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
            system: System::new(),
            users,
            rows: Vec::new(),
            taken_at: None,
            last: None,
        }
    }

    /// Reads the processes again when `gap` has passed since the last sample.
    ///
    /// Two panels can show the processes, and both panels ask in one refresh.
    /// The gap stops the second query from a second sample.
    ///
    /// The first sample reports a share of 0 for every process. The `sysinfo`
    /// crate needs two samples before it can report a share, as it does for the
    /// signal `cpu`.
    pub fn sample_if_due(&mut self, now: Timestamp, gap: Duration) {
        if self.last.is_some_and(|at| at.elapsed() < gap) {
            return;
        }
        self.last = Some(Instant::now());
        self.taken_at = Some(now);
        // The reader asks for no task. A task is a thread of a process, and
        // `sysinfo` otherwise lists each thread as a process of its own. A
        // thread of the kernel stays in the list, because the kernel runs it as
        // a process of its own.
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                // The number of the user does not change for a process, so
                // `sysinfo` reads it one time for each process.
                .with_user(UpdateKind::OnlyIfNotSet)
                .without_tasks(),
        );
        let processes: Vec<&sysinfo::Process> = self.system.processes().values().collect();
        let uids: Vec<Option<u32>> = processes
            .iter()
            .map(|process| process.user_id().and_then(uid_number))
            .collect();
        let users = self.users.resolve(&uids);
        let mut rows: Vec<ProcessRow> = processes
            .iter()
            .zip(users)
            .map(|(process, user)| ProcessRow {
                pid: process.pid().as_u32(),
                user,
                name: process.name().to_string_lossy().into_owned(),
                cpu: f64::from(process.cpu_usage()),
                memory: process.memory() as f64,
            })
            .collect();
        // The map of `sysinfo` holds no order. A panel keeps the order of the
        // data for two rows that hold the same number. An order that changed
        // on each sample would move those rows on each refresh.
        rows.sort_by_key(|row| row.pid);
        self.rows = rows;
    }

    /// Returns the frame of the last sample, for a window from `from` to `to`.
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
        // writes `1.2K`. A top panel never puts the rows in order by it.
        let identifier = |values: Vec<f64>, name: &str| {
            Field::f64(name, values.into_iter().map(Some).collect()).with_config(FieldConfig {
                identifier: true,
                width: Some(6),
                ..Default::default()
            })
        };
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
        assert_eq!(names, vec!["pid", "name", "user", "cpu", "MemB"]);
        let rows = frame.len();
        assert!(rows > 0, "A machine runs at least one process.");
        assert!(
            frame.fields.iter().all(|f| f.len() == rows),
            "The fifth duty of a data source asks for one length."
        );
        assert_eq!(frame.fields[3].config.unit.as_deref(), Some("percent"));
        assert_eq!(frame.fields[4].config.unit.as_deref(), Some("bytes"));
        assert_eq!(
            frame.fields[4].config.short,
            Some(true),
            "The column MemB takes the short form, so a panel writes `855Mi`."
        );
        assert_eq!(
            frame.fields[4].config.scale, None,
            "The column MemB leaves the scale to the panel."
        );
    }

    #[test]
    fn the_columns_state_the_widths_of_the_process_list() {
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        let frame = sampler.frame(0, 2_000);
        let widths: Vec<Option<u16>> = frame.fields.iter().map(|f| f.config.width).collect();
        assert_eq!(widths, vec![Some(6), None, None, Some(4), Some(5)]);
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
        let mut sampler = ProcessSampler::new();
        sampler.sample_if_due(1_000, GAP);
        sampler.sample_if_due(1_100, GAP);
        assert_eq!(
            sampler.taken_at,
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
            assert_eq!(frame.fields.len(), 5, "The columns must stay.");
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

    #[test]
    fn the_list_of_the_users_is_read_one_time_for_many_samples() {
        let count = Arc::new(AtomicUsize::new(0));
        let mut names = UserNames::new(counted_reader(two_users(), &count));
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
    fn the_list_of_the_users_is_read_again_for_an_identifier_that_it_does_not_know() {
        let count = Arc::new(AtomicUsize::new(0));
        let mut names = UserNames::new(counted_reader(two_users(), &count));
        names.resolve(&[Some(0)]);
        assert_eq!(count.load(Ordering::SeqCst), 1);
        // The machine can add a user while the program runs. A new process of
        // that user then holds an identifier that the list does not know.
        let texts = names.resolve(&[Some(0), Some(1000)]);
        assert_eq!(texts, vec!["root", "build"]);
        assert_eq!(
            count.load(Ordering::SeqCst),
            1,
            "The list names both identifiers, so no second read is due."
        );
        let texts = names.resolve(&[Some(0), Some(777)]);
        assert_eq!(texts, vec!["root", "777"]);
        assert_eq!(
            count.load(Ordering::SeqCst),
            2,
            "A new identifier that the list does not know must cause one read."
        );
    }

    #[test]
    fn a_read_that_names_a_new_user_gives_the_name_at_once() {
        let users = Arc::new(Mutex::new(two_users()));
        let source = Arc::clone(&users);
        let mut names = UserNames::new(move || source.lock().unwrap().clone());
        assert_eq!(names.resolve(&[Some(777)]), vec!["777"]);
        users.lock().unwrap().insert(888, "guest".to_string());
        assert_eq!(
            names.resolve(&[Some(888)]),
            vec!["guest"],
            "The identifier 888 is new, so the reader must read the list again."
        );
    }

    #[test]
    fn an_identifier_that_a_read_did_not_name_causes_no_read_at_the_next_samples() {
        // The machine lists no name for some users, as for an account that
        // has no shell. Such a process shows its number at each sample. The
        // reader must not read the whole list at each sample for it.
        let count = Arc::new(AtomicUsize::new(0));
        let mut names = UserNames::new(counted_reader(two_users(), &count));
        for _ in 0..10 {
            assert_eq!(names.resolve(&[Some(0), Some(241)]), vec!["root", "241"]);
        }
        assert_eq!(
            count.load(Ordering::SeqCst),
            1,
            "The first read did not name 241, and the next samples must not read again."
        );
    }

    #[test]
    fn a_sampler_reads_the_list_of_the_users_one_time_for_many_samples() {
        let count = Arc::new(AtomicUsize::new(0));
        let mut sampler =
            ProcessSampler::with_users(UserNames::new(counted_reader(HashMap::new(), &count)));
        for at in 0..5 {
            sampler.sample_if_due(1_000 * at, Duration::ZERO);
        }
        let reads = count.load(Ordering::SeqCst);
        // Each process that the double does not name causes at most one read,
        // and the first sample reads the list.
        assert!(
            (1..=2).contains(&reads),
            "Five samples must not read the list five times. {reads}"
        );
    }

    #[test]
    fn the_frame_holds_the_five_columns_in_order_with_their_widths() {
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
        assert_eq!(weights, vec![None, Some(3), Some(1), None, None]);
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
        let mut sampler =
            ProcessSampler::with_users(UserNames::new(counted_reader(HashMap::new(), &count)));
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

    #[test]
    fn a_reader_that_took_no_sample_returns_no_row() {
        let frame = ProcessSampler::new().frame(Timestamp::MIN, Timestamp::MAX);
        assert_eq!(frame.fields.len(), 5);
        assert!(frame.is_empty());
    }
}
