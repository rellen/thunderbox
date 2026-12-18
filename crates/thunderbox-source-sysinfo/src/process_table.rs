//! The rules that turn the numbers of the kernel of macOS into the rows of the
//! process list.
//!
//! The module `macos_procs` makes the calls to the kernel, and it holds the
//! `unsafe` code. This module holds the rules, and it reads no machine. A test
//! therefore gives it made-up lists and made-up counts on every system. ADR 0197
//! in `docs/contributor/adr` records the rules.
//!
//! A Mach tick is the unit of the processor time that the kernel of macOS
//! counts. On Apple Silicon one tick is not one nanosecond. The timebase of the
//! machine gives the ratio.

use std::collections::HashMap;

/// The ratio that turns a count of Mach ticks into nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timebase {
    /// The numerator of the ratio.
    pub numer: u32,
    /// The denominator of the ratio. The kernel never gives 0, and this type
    /// takes 0 as 1.
    pub denom: u32,
}

impl Timebase {
    /// Returns the nanoseconds of `ticks`.
    ///
    /// The product uses 128 bits, so it does not overflow. A result above the
    /// largest `u64` gives the largest `u64`.
    pub fn nanos(self, ticks: u64) -> u64 {
        let nanos = u128::from(ticks) * u128::from(self.numer) / u128::from(self.denom.max(1));
        u64::try_from(nanos).unwrap_or(u64::MAX)
    }
}

/// Returns the share of the processor of a process, in percent.
///
/// `used` is the processor time of the process between two samples, and
/// `elapsed` is the time of the clock between the same two samples. Both are
/// nanoseconds. A value of 100 is one whole core, so a process that runs on two
/// cores reports 200. A time of the clock of 0 gives a share of 0.
pub fn share(used: u64, elapsed: u64) -> f64 {
    if elapsed == 0 {
        return 0.0;
    }
    used as f64 * 100.0 / elapsed as f64
}

/// Returns the last part of a path, or `None` for a path that ends with `/`.
pub fn base_name(path: &[u8]) -> Option<String> {
    let name = path.rsplit(|byte| *byte == b'/').next()?;
    (!name.is_empty()).then(|| String::from_utf8_lossy(name).into_owned())
}

/// The count of bytes before the path of the program in the answer of
/// `KERN_PROCARGS2`. The answer starts with the count of the arguments, which is
/// a C `int`.
const ARGC_BYTES: usize = 4;

/// Returns the name of the program from the answer of the call `sysctl` with
/// `KERN_PROCARGS2`.
///
/// The answer starts with the count of the arguments, in 4 bytes. The path that
/// the process gave to `exec` follows, and a zero byte ends it. The name is the
/// last part of that path. The function returns `None` for an answer that holds
/// no path.
pub fn exec_name(answer: &[u8]) -> Option<String> {
    let rest = answer.get(ARGC_BYTES..)?;
    let end = rest
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(rest.len());
    base_name(&rest[..end])
}

/// One process in the list of the kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelProcess {
    /// The number of the process.
    pub pid: u32,
    /// The number of the effective user of the process.
    pub uid: u32,
    /// The moment when the process started, in microseconds since the start of
    /// 1970.
    pub start: u64,
    /// The short name of the kernel, which holds at most 16 bytes.
    pub comm: String,
    /// True for a process that ended and that waits for its parent.
    pub zombie: bool,
}

/// The numbers of one process that the call `proc_pidinfo` gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskNumbers {
    /// The processor time in user code and in system code, in Mach ticks.
    pub ticks: u64,
    /// The memory that the process holds in physical memory, in bytes.
    pub resident: u64,
}

/// The calls to the kernel that a [`ProcessTable`] makes.
///
/// The module `macos_procs` makes the real calls. A test gives made-up answers.
pub trait ProcessCalls {
    /// Returns the list of every process, or `None` when the call fails.
    fn list(&mut self) -> Option<Vec<KernelProcess>>;
    /// Returns the numbers of one process, or `None` when the kernel refuses.
    fn task(&mut self, pid: u32) -> Option<TaskNumbers>;
    /// Returns the name from the path that the process gave to `exec`, or
    /// `None` when the kernel refuses.
    fn exec_name(&mut self, pid: u32) -> Option<String>;
    /// Returns the name from the path of the file of the program, or `None`
    /// when the kernel refuses.
    fn path_name(&mut self, pid: u32) -> Option<String>;
}

/// One row that a [`ProcessTable`] reads.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadProcess {
    /// The number of the process.
    pub pid: u32,
    /// The name of the program that the process runs.
    pub name: String,
    /// The number of the effective user of the process.
    pub uid: u32,
    /// The share of the processor since the read before, in percent.
    pub cpu: f64,
    /// The processor time since the start of the process, in milliseconds.
    pub cpu_time: u64,
    /// The memory that the process holds in physical memory, in bytes.
    pub memory: u64,
    /// The moment when the process started, in microseconds since the start
    /// of 1970. The list of the kernel gives it also for a process of another
    /// user.
    pub start: u64,
}

/// What a [`ProcessTable`] keeps of one process between two reads.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    /// The moment of the start. A new moment means a new process with the
    /// same number.
    start: u64,
    /// The short name of the kernel. A new short name means that the process
    /// started a new program.
    comm: String,
    /// The name that the table gave the process.
    name: String,
    /// The processor time at the read, or `None` when the kernel refused.
    ticks: Option<u64>,
}

/// The table that reads the processes of macOS, and that keeps the numbers of
/// the read before.
///
/// Each read makes one call for the whole list, and one call for the numbers of
/// each process. The table finds the name of a process one time, and it keeps
/// it. These are the rules:
///
/// - The name is the last part of the path that the process gave to `exec`.
///   The crate `sysinfo` 0.38.4 gives the same name.
/// - The table takes the last part of the path of the file of the program when
///   the kernel refuses the first call. The kernel refuses it for a process of
///   another user.
/// - The table takes the short name of the kernel when both calls fail.
/// - The table finds the name again when the moment of the start or the short
///   name of the kernel changes.
/// - A zombie is a process that ended and that waits for its parent. The table
///   gives it no row.
/// - The kernel refuses the numbers of a process of another user when the
///   program runs with no root rights. That row then holds 0 for the share,
///   the processor time, and the memory.
/// - The first read of a process gives a share of 0.
#[derive(Debug)]
pub struct ProcessTable {
    /// The ratio of the Mach ticks of this machine.
    timebase: Timebase,
    /// The processes of the read before, by their number.
    known: HashMap<u32, Known>,
    /// The moment of the read before, in nanoseconds on a clock that does not
    /// go back.
    last: Option<u64>,
}

impl ProcessTable {
    /// Returns a table that has read nothing.
    pub fn new(timebase: Timebase) -> Self {
        Self {
            timebase,
            known: HashMap::new(),
            last: None,
        }
    }

    /// Reads every process, at the moment `at` in nanoseconds on a clock that
    /// does not go back.
    ///
    /// The rows come in the order of the list of the kernel. The function
    /// returns no row when the call for the list fails, and it then keeps the
    /// numbers of the read before.
    pub fn read(&mut self, calls: &mut impl ProcessCalls, at: u64) -> Vec<ReadProcess> {
        let Some(list) = calls.list() else {
            return Vec::new();
        };
        let elapsed = self.last.map(|last| at.saturating_sub(last));
        let mut known = HashMap::with_capacity(list.len());
        let mut rows = Vec::with_capacity(list.len());
        for process in list {
            if process.zombie {
                continue;
            }
            let before = self
                .known
                .remove(&process.pid)
                .filter(|old| old.start == process.start && old.comm == process.comm);
            let task = calls.task(process.pid);
            let ticks = task.map(|task| task.ticks);
            let cpu = match (before.as_ref().and_then(|old| old.ticks), ticks, elapsed) {
                (Some(old), Some(new), Some(elapsed)) => {
                    share(self.timebase.nanos(new.saturating_sub(old)), elapsed)
                }
                _ => 0.0,
            };
            let name = match before {
                Some(old) => old.name,
                None => name_of(calls, &process),
            };
            rows.push(ReadProcess {
                pid: process.pid,
                name: name.clone(),
                uid: process.uid,
                cpu,
                cpu_time: ticks.map_or(0, |ticks| self.timebase.nanos(ticks) / 1_000_000),
                memory: task.map_or(0, |task| task.resident),
                start: process.start,
            });
            known.insert(
                process.pid,
                Known {
                    start: process.start,
                    comm: process.comm,
                    name,
                    ticks,
                },
            );
        }
        self.known = known;
        self.last = Some(at);
        rows
    }
}

/// Returns the name of a process that the table reads for the first time.
///
/// [`ProcessTable`] states the order of the three ways.
fn name_of(calls: &mut impl ProcessCalls, process: &KernelProcess) -> String {
    calls
        .exec_name(process.pid)
        .or_else(|| calls.path_name(process.pid))
        .unwrap_or_else(|| process.comm.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ratio of one Mac with Apple Silicon.
    const APPLE: Timebase = Timebase {
        numer: 125,
        denom: 3,
    };

    /// One second, in nanoseconds.
    const SECOND: u64 = 1_000_000_000;

    #[test]
    fn the_ticks_turn_into_nanoseconds_with_the_ratio_of_the_timebase() {
        assert_eq!(APPLE.nanos(24_000_000), 1_000_000_000);
        assert_eq!(APPLE.nanos(3), 125);
        assert_eq!(APPLE.nanos(0), 0);
        let one = Timebase { numer: 1, denom: 1 };
        assert_eq!(one.nanos(1_234), 1_234);
    }

    #[test]
    fn a_timebase_with_a_denominator_of_zero_counts_it_as_one() {
        let broken = Timebase { numer: 7, denom: 0 };
        assert_eq!(broken.nanos(3), 21);
    }

    #[test]
    fn ticks_at_the_limit_of_the_number_give_the_largest_number_and_do_not_panic() {
        assert_eq!(APPLE.nanos(u64::MAX), u64::MAX);
        let small = Timebase {
            numer: 1,
            denom: 1_000,
        };
        assert_eq!(small.nanos(u64::MAX), u64::MAX / 1_000);
    }

    #[test]
    fn one_core_for_the_whole_time_is_a_share_of_one_hundred() {
        assert_eq!(share(SECOND, SECOND), 100.0);
        assert_eq!(share(SECOND / 4, SECOND), 25.0);
        assert_eq!(share(2 * SECOND, SECOND), 200.0);
        assert_eq!(share(0, SECOND), 0.0);
    }

    #[test]
    fn a_time_of_the_clock_of_zero_gives_a_share_of_zero() {
        assert_eq!(share(SECOND, 0), 0.0);
    }

    #[test]
    fn the_base_name_is_the_last_part_of_the_path() {
        assert_eq!(base_name(b"/usr/bin/head").as_deref(), Some("head"));
        assert_eq!(base_name(b"head").as_deref(), Some("head"));
        assert_eq!(
            base_name(b"/Applications/A B.app/Contents/MacOS/A B Helper (Renderer)").as_deref(),
            Some("A B Helper (Renderer)")
        );
        assert_eq!(base_name(b"/usr/bin/"), None);
        assert_eq!(base_name(b""), None);
    }

    #[test]
    fn the_name_of_the_answer_of_procargs_is_the_last_part_of_the_path_of_exec() {
        let mut answer = 2i32.to_ne_bytes().to_vec();
        answer.extend_from_slice(b"/run/current-system/sw/bin/head\0\0\0head\0-n\0HOME=/x\0");
        assert_eq!(exec_name(&answer).as_deref(), Some("head"));
    }

    #[test]
    fn an_answer_of_procargs_with_no_path_gives_no_name() {
        assert_eq!(exec_name(&[]), None);
        assert_eq!(exec_name(&[1, 0, 0]), None);
        assert_eq!(exec_name(&[1, 0, 0, 0]), None);
        assert_eq!(exec_name(&[1, 0, 0, 0, 0, b'x']), None);
    }

    #[test]
    fn an_answer_of_procargs_with_no_end_byte_takes_the_whole_rest() {
        let mut answer = 1i32.to_ne_bytes().to_vec();
        answer.extend_from_slice(b"/bin/sh");
        assert_eq!(exec_name(&answer).as_deref(), Some("sh"));
    }

    /// A made-up kernel. Each field is the answer of one call, and the double
    /// counts the calls.
    #[derive(Default)]
    struct Fake {
        list: Option<Vec<KernelProcess>>,
        tasks: HashMap<u32, TaskNumbers>,
        exec_names: HashMap<u32, String>,
        path_names: HashMap<u32, String>,
        name_calls: Vec<u32>,
    }

    impl ProcessCalls for Fake {
        fn list(&mut self) -> Option<Vec<KernelProcess>> {
            self.list.clone()
        }
        fn task(&mut self, pid: u32) -> Option<TaskNumbers> {
            self.tasks.get(&pid).copied()
        }
        fn exec_name(&mut self, pid: u32) -> Option<String> {
            self.name_calls.push(pid);
            self.exec_names.get(&pid).cloned()
        }
        fn path_name(&mut self, pid: u32) -> Option<String> {
            self.path_names.get(&pid).cloned()
        }
    }

    fn process(pid: u32, start: u64, comm: &str) -> KernelProcess {
        KernelProcess {
            pid,
            uid: 501,
            start,
            comm: comm.to_string(),
            zombie: false,
        }
    }

    fn task(ticks: u64, resident: u64) -> TaskNumbers {
        TaskNumbers { ticks, resident }
    }

    /// The count of Mach ticks of `APPLE` in one second.
    const TICKS_PER_SECOND: u64 = 24_000_000;

    #[test]
    fn the_first_read_gives_a_share_of_zero_and_the_second_read_gives_the_share() {
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "worker")]),
            ..Fake::default()
        };
        fake.tasks.insert(7, task(TICKS_PER_SECOND, 4096));
        let mut table = ProcessTable::new(APPLE);
        let first = table.read(&mut fake, 10 * SECOND);
        assert_eq!(first[0].cpu, 0.0, "The first read has no read before it.");
        assert_eq!(first[0].cpu_time, 1_000);
        assert_eq!(first[0].memory, 4096);

        // The process used half a second of the processor in two seconds.
        fake.tasks
            .insert(7, task(TICKS_PER_SECOND + TICKS_PER_SECOND / 2, 8192));
        let second = table.read(&mut fake, 12 * SECOND);
        assert_eq!(second[0].cpu, 25.0);
        assert_eq!(second[0].cpu_time, 1_500);
        assert_eq!(second[0].memory, 8192);
    }

    #[test]
    fn a_process_that_used_no_time_gives_a_share_of_zero_after_a_busy_read() {
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "worker")]),
            ..Fake::default()
        };
        let mut table = ProcessTable::new(APPLE);
        fake.tasks.insert(7, task(0, 1));
        table.read(&mut fake, 0);
        fake.tasks.insert(7, task(TICKS_PER_SECOND, 1));
        assert_eq!(table.read(&mut fake, SECOND)[0].cpu, 100.0);
        assert_eq!(
            table.read(&mut fake, 2 * SECOND)[0].cpu,
            0.0,
            "A process that used no time since the read before has a share of 0."
        );
    }

    /// The new process keeps the short name of the old one, as two runs of one
    /// program do. Only the moment of the start tells the two apart.
    #[test]
    fn a_new_process_with_the_number_of_an_old_one_gives_a_share_of_zero_and_a_new_name() {
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "worker")]),
            ..Fake::default()
        };
        fake.tasks.insert(7, task(0, 1));
        fake.exec_names.insert(7, "old".into());
        let mut table = ProcessTable::new(APPLE);
        table.read(&mut fake, 0);

        fake.list = Some(vec![process(7, 2, "worker")]);
        fake.tasks.insert(7, task(TICKS_PER_SECOND, 1));
        fake.exec_names.insert(7, "new".into());
        let rows = table.read(&mut fake, SECOND);
        assert_eq!(
            rows[0].cpu, 0.0,
            "The ticks of the old process must not count."
        );
        assert_eq!(rows[0].name, "new");
    }

    #[test]
    fn a_process_that_starts_a_new_program_gets_its_name_again() {
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "sh")]),
            ..Fake::default()
        };
        fake.exec_names.insert(7, "sh".into());
        let mut table = ProcessTable::new(APPLE);
        assert_eq!(table.read(&mut fake, 0)[0].name, "sh");
        fake.list = Some(vec![process(7, 1, "coreutils")]);
        fake.exec_names.insert(7, "head".into());
        assert_eq!(table.read(&mut fake, SECOND)[0].name, "head");
    }

    #[test]
    fn the_table_asks_for_the_name_of_a_process_one_time() {
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "worker"), process(8, 1, "other")]),
            ..Fake::default()
        };
        fake.exec_names.insert(7, "worker".into());
        let mut table = ProcessTable::new(APPLE);
        for at in 0..5 {
            table.read(&mut fake, at * SECOND);
        }
        assert_eq!(
            fake.name_calls,
            vec![7, 8],
            "Five reads must ask one time for each process."
        );
    }

    #[test]
    fn the_name_takes_the_path_of_exec_then_the_path_of_the_file_then_the_short_name() {
        let mut fake = Fake {
            list: Some(vec![
                process(1, 1, "coreutils"),
                process(2, 1, "Google Chrome He"),
                process(3, 1, "kernel_task"),
            ]),
            ..Fake::default()
        };
        fake.exec_names.insert(1, "head".into());
        fake.path_names.insert(1, "coreutils".into());
        fake.path_names
            .insert(2, "Google Chrome Helper (Renderer)".into());
        let names: Vec<String> = ProcessTable::new(APPLE)
            .read(&mut fake, 0)
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(
            names,
            vec!["head", "Google Chrome Helper (Renderer)", "kernel_task"]
        );
    }

    #[test]
    fn a_zombie_gives_no_row() {
        let mut zombie = process(9, 1, "gone");
        zombie.zombie = true;
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "worker"), zombie]),
            ..Fake::default()
        };
        let rows = ProcessTable::new(APPLE).read(&mut fake, 0);
        let pids: Vec<u32> = rows.iter().map(|row| row.pid).collect();
        assert_eq!(pids, vec![7]);
    }

    #[test]
    fn a_process_that_the_kernel_refuses_gives_zeros_and_keeps_its_user() {
        let mut other = process(5, 1, "launchd");
        other.uid = 0;
        let mut fake = Fake {
            list: Some(vec![other]),
            ..Fake::default()
        };
        let mut table = ProcessTable::new(APPLE);
        table.read(&mut fake, 0);
        let rows = table.read(&mut fake, SECOND);
        assert_eq!(
            rows,
            vec![ReadProcess {
                pid: 5,
                name: "launchd".into(),
                uid: 0,
                cpu: 0.0,
                cpu_time: 0,
                memory: 0,
                start: 1,
            }]
        );
    }

    #[test]
    fn a_list_that_fails_gives_no_row_and_keeps_the_read_before() {
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "worker")]),
            ..Fake::default()
        };
        fake.tasks.insert(7, task(0, 1));
        let mut table = ProcessTable::new(APPLE);
        table.read(&mut fake, 0);
        fake.list = None;
        assert!(table.read(&mut fake, SECOND).is_empty());
        fake.list = Some(vec![process(7, 1, "worker")]);
        fake.tasks.insert(7, task(2 * TICKS_PER_SECOND, 1));
        assert_eq!(
            table.read(&mut fake, 2 * SECOND)[0].cpu,
            100.0,
            "The share covers the time since the last read that holds a list."
        );
    }

    #[test]
    fn a_process_that_leaves_the_list_is_forgotten() {
        let mut fake = Fake {
            list: Some(vec![process(7, 1, "worker")]),
            ..Fake::default()
        };
        fake.tasks.insert(7, task(0, 1));
        let mut table = ProcessTable::new(APPLE);
        table.read(&mut fake, 0);
        fake.list = Some(Vec::new());
        table.read(&mut fake, SECOND);
        fake.list = Some(vec![process(7, 1, "worker")]);
        fake.tasks.insert(7, task(TICKS_PER_SECOND, 1));
        assert_eq!(
            table.read(&mut fake, 2 * SECOND)[0].cpu,
            0.0,
            "A process that came back has no read before it."
        );
        assert_eq!(fake.name_calls, vec![7, 7]);
    }
}
