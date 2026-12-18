//! The code that reads the load average and the usage of the current process.
//!
//! A program that embeds this crate can show these numbers beside its own
//! interface. The reader here is not a data source, and it keeps no store over
//! time. Each read asks the machine for the numbers of one moment. The read
//! never lists the processes of the machine. It reads one process, which is the
//! process of the caller.
//!
//! The function [`machine_load`] also serves the sampler of the store, which
//! keeps the load average as three series. ADR 0198 in `docs/contributor/adr`
//! records the rule.

use sysinfo::System;
#[cfg(not(target_os = "macos"))]
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, get_current_pid};

/// Returns `true` when the crate `sysinfo` gives a real load average on a
/// system.
///
/// `supported` is the constant `sysinfo::IS_SUPPORTED_SYSTEM`, and `windows`
/// is `true` on Windows. The crate gives the value 0 for each load average on
/// a system that it does not support. On Windows it gives an estimate, and
/// its own documentation states that the estimate does not work. Each such
/// system therefore has no load average. ADR 0198 in `docs/contributor/adr` records the rule.
pub(crate) const fn has_load_average(supported: bool, windows: bool) -> bool {
    supported && !windows
}

/// Returns the load average of the machine for 1 minute, 5 minutes, and 15
/// minutes, in this order.
///
/// The function returns `None` on a system that has no load average, as
/// [`has_load_average`] states. Each call asks the machine once. On macOS the
/// call reads one value of the kernel. On Linux it reads the file
/// `/proc/loadavg`.
pub(crate) fn machine_load() -> Option<[f64; 3]> {
    if !has_load_average(sysinfo::IS_SUPPORTED_SYSTEM, cfg!(windows)) {
        return None;
    }
    let load = System::load_average();
    Some([load.one, load.five, load.fifteen])
}

/// The numbers of one read.
///
/// A number that the machine does not give is `NaN`. A caller writes such a
/// number as the symbol `—`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usage {
    /// The load average of the machine for 1 minute, 5 minutes, and 15
    /// minutes, in this order. A value of 1 means that one task wants a core
    /// at each moment. Each value is `NaN` on a system that has no load
    /// average.
    pub load: [f64; 3],
    /// The share of the processor that the current process used since the read
    /// before. A value of 100 is one whole core, as in the column `cpu` of the
    /// query `processes`, so the value can pass 100.
    pub cpu: f64,
    /// The memory that the current process holds in physical memory, in bytes.
    pub memory: f64,
}

/// The reader of the current process on macOS.
///
/// Each read makes one call `proc_pidinfo` for the current process, through
/// the module `macos_procs`. For the same read, the crate `sysinfo` 0.38.4
/// listed the number of every process of the machine, and it made five calls
/// for the current process. ADR 0197 in `docs/contributor/adr` records the
/// decision.
#[cfg(target_os = "macos")]
struct Own {
    /// The number of the current process.
    pid: u32,
    /// The ratio of the Mach ticks of this machine.
    timebase: crate::process_table::Timebase,
    /// The moment and the processor time of the read before.
    last: Option<(std::time::Instant, u64)>,
}

#[cfg(target_os = "macos")]
impl Own {
    /// Returns a reader that has read nothing.
    fn new() -> Self {
        Self {
            pid: std::process::id(),
            timebase: crate::macos_procs::timebase(),
            last: None,
        }
    }

    /// Reads the current process, and returns the memory and the share of the
    /// processor. Each value is `NaN` when the machine gives none. The first
    /// read gives a share of 0.
    fn refresh(&mut self) -> (f64, f64) {
        let Some(task) = crate::macos_procs::task(self.pid) else {
            return (f64::NAN, f64::NAN);
        };
        let now = std::time::Instant::now();
        let cpu = self.last.map_or(0.0, |(at, ticks)| {
            let used = self.timebase.nanos(task.ticks.saturating_sub(ticks));
            let elapsed = u64::try_from(now.duration_since(at).as_nanos()).unwrap_or(u64::MAX);
            crate::process_table::share(used, elapsed)
        });
        self.last = Some((now, task.ticks));
        (task.resident as f64, cpu)
    }
}

/// The reader of the current process on a system that is not macOS.
///
/// The reader holds one `System` of its own. The `sysinfo` crate measures the
/// share of a process against the time of the processor between two refreshes
/// of that process.
#[cfg(not(target_os = "macos"))]
struct Own {
    system: System,
    /// The number of the current process, when the machine gives it.
    pid: Option<Pid>,
}

#[cfg(not(target_os = "macos"))]
impl Own {
    /// Returns a reader that has read nothing.
    fn new() -> Self {
        Self {
            system: System::new(),
            pid: get_current_pid().ok(),
        }
    }

    /// Refreshes the current process alone, and returns the memory and the
    /// share of the processor. Each value is `NaN` when the machine gives none.
    fn refresh(&mut self) -> (f64, f64) {
        let Some(pid) = self.pid else {
            return (f64::NAN, f64::NAN);
        };
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            false,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        match self.system.process(pid) {
            Some(process) => (process.memory() as f64, f64::from(process.cpu_usage())),
            None => (f64::NAN, f64::NAN),
        }
    }
}

/// The reader of the load average and of the usage of the current process.
///
/// The first read reports the share of the processor since the call of
/// [`UsageReader::new`].
pub struct UsageReader {
    /// The reader of the current process for this system.
    own: Own,
}

impl Default for UsageReader {
    fn default() -> Self {
        Self::new()
    }
}

impl UsageReader {
    /// Returns a reader for the current process.
    ///
    /// The call reads the process one time, so that the first read can report
    /// a share of the processor.
    pub fn new() -> Self {
        let mut own = Own::new();
        own.refresh();
        Self { own }
    }

    /// Reads the load average and the usage of the current process.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_source_sysinfo::UsageReader;
    /// let mut reader = UsageReader::new();
    /// let usage = reader.read();
    /// assert_eq!(usage.load.len(), 3);
    /// ```
    pub fn read(&mut self) -> Usage {
        let (memory, cpu) = self.own.refresh();
        Usage {
            load: machine_load().unwrap_or([f64::NAN; 3]),
            cpu,
            memory,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_gives_finite_numbers_or_missing_numbers_and_a_memory_above_zero() {
        let mut reader = UsageReader::new();
        let usage = reader.read();
        for value in usage.load.into_iter().chain([usage.cpu, usage.memory]) {
            assert!(
                value.is_finite() || value.is_nan(),
                "A number is finite or missing."
            );
        }
        assert!(usage.memory > 0.0, "The process holds some memory.");
    }

    /// Returns the CPU time of this process in milliseconds, from the crate
    /// `sysinfo`. The test compares the reader of macOS against it.
    #[cfg(target_os = "macos")]
    fn sysinfo_cpu_time() -> u64 {
        let pid = sysinfo::get_current_pid().expect("The program has a number.");
        let mut system = System::new();
        system.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&[pid]),
            false,
            sysinfo::ProcessRefreshKind::nothing().with_cpu(),
        );
        system
            .process(pid)
            .expect("The crate sysinfo must find this process.")
            .accumulated_cpu_time()
    }

    /// The share of the reader agrees with the CPU time that the crate
    /// `sysinfo` gives over the same time. A share that forgets the timebase is
    /// 40 times too small on Apple Silicon. The machine can be busy, so the test
    /// compares the two measures and not a fixed share.
    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_the_share_of_a_read_agrees_with_the_cpu_time_of_the_crate_sysinfo() {
        let mut reader = UsageReader::new();
        let before = sysinfo_cpu_time();
        let start = std::time::Instant::now();
        reader.read();
        let end = start + std::time::Duration::from_millis(400);
        let mut spins: u64 = 0;
        while std::time::Instant::now() < end {
            spins = std::hint::black_box(spins.wrapping_add(1));
        }
        let usage = reader.read();
        let elapsed = start.elapsed().as_secs_f64() * 1_000.0;
        let after = sysinfo_cpu_time();
        let expected = (after - before) as f64 * 100.0 / elapsed;
        assert!(
            expected > 1.0,
            "The spin must use the processor. {before} {after}"
        );
        assert!(
            usage.cpu > expected / 3.0 && usage.cpu < expected * 3.0,
            "The share {} must agree with the share {expected} of the crate sysinfo.",
            usage.cpu
        );
    }

    #[test]
    fn only_a_system_that_sysinfo_supports_and_that_is_not_windows_has_a_load_average() {
        assert!(has_load_average(true, false));
        assert!(
            !has_load_average(false, false),
            "The crate sysinfo gives 0 on a system that it does not support."
        );
        assert!(
            !has_load_average(true, true),
            "The crate sysinfo gives no real load average on Windows."
        );
        assert!(!has_load_average(false, true));
    }

    /// The real machine, on the two systems that the workflow runs.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn linux_and_macos_give_a_load_average_of_three_finite_values_from_zero() {
        let load = machine_load().expect("Linux and macOS give a load average.");
        assert!(
            load.iter().all(|value| value.is_finite() && *value >= 0.0),
            "Each load average is a finite value from 0. {load:?}"
        );
    }
}
