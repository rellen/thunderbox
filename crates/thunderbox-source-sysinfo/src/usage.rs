//! The code that reads the load average and the usage of the current process.
//!
//! A program that embeds this crate can show these numbers beside its own
//! interface. The reader here is not a data source, and it keeps no store over
//! time. Each read asks the machine for the numbers of one moment. The read
//! never lists the processes of the machine. It refreshes one process, which is
//! the process of the caller.

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, get_current_pid};

/// The numbers of one read.
///
/// A number that the machine does not give is `NaN`. A caller writes such a
/// number as the symbol `—`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usage {
    /// The load average of the machine for 1 minute, 5 minutes, and 15
    /// minutes, in this order. A value of 1 means that one task wants a core
    /// at each moment.
    pub load: [f64; 3],
    /// The share of the processor that the current process used since the read
    /// before. A value of 100 is one whole core, as in the column `cpu` of the
    /// query `processes`, so the value can pass 100.
    pub cpu: f64,
    /// The memory that the current process holds in physical memory, in bytes.
    pub memory: f64,
}

/// The reader of the load average and of the usage of the current process.
///
/// The reader holds one `System` of its own. The `sysinfo` crate measures the
/// share of a process against the time of the processor between two refreshes
/// of that process. The first read therefore reports the share since the call
/// of [`UsageReader::new`].
pub struct UsageReader {
    system: System,
    /// The number of the current process, when the machine gives it.
    pid: Option<Pid>,
}

impl Default for UsageReader {
    fn default() -> Self {
        Self::new()
    }
}

impl UsageReader {
    /// Returns a reader for the current process.
    ///
    /// The call refreshes the process one time, so that the first read can
    /// report a share of the processor.
    pub fn new() -> Self {
        let mut reader = Self {
            system: System::new(),
            pid: get_current_pid().ok(),
        };
        reader.refresh();
        reader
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
        let (memory, cpu) = self.refresh();
        let load = System::load_average();
        Usage {
            load: [load.one, load.five, load.fifteen],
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
}
