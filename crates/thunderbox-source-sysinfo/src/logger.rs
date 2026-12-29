//! The logger, which fills the store and keeps the store file while no
//! dashboard reads this machine.
//!
//! A dashboard fills the store through its queries. The first query of a
//! signal starts the collector, and a query of a temperature or of a network
//! interface turns those series on. A logger has no query, so it takes
//! those three steps itself. It holds no data source and no list of the
//! processes, because the store file holds no process. ADR 0219 in
//! `docs/contributor/adr` records the rules.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use thunderbox_core::{Timestamp, now_ms};

use crate::collect::{Collector, Plan, Shared};
use crate::file;
use crate::history::{History, MAX_HISTORY_MS};
use crate::keeper::{self, Keeper, Request, StoreFileState, WriteFault};
use crate::sample::Sampler;

/// The time between two writes of the store file by a logger.
///
/// Each write holds the whole store. A dashboard program writes each 60
/// seconds, and a logger runs for the whole day, so it writes less often. A
/// stop signal and the request of a dashboard program each write at once. Only
/// a stop of the power loses the samples since the last write. ADR 0219 in
/// `docs/contributor/adr` records the value.
pub const LOGGER_SAVE_INTERVAL: Duration = Duration::from_secs(300);

/// The time between two samples of a logger, in milliseconds.
///
/// The value is the default of the option `collect`, which the built-in
/// dashboard of floc takes.
const SAMPLE_INTERVAL_MS: Timestamp = 1000;

/// The time that the collector adds before its first sample, in
/// milliseconds.
///
/// The share of the processor is the difference between two reads of the
/// machine, and a difference across less than 200 ms gives the value 0. The
/// constructor of the sampler takes the first read. The collector reads the
/// machine 200 ms before the moment of a sample. That moment lies 250 ms or
/// more after the moment that the collector gets. This value therefore puts
/// the second read 250 ms or more after the first one.
const WARM_MS: Timestamp = 200;

/// A logger that holds the store file and fills it.
///
/// The logger keeps 24 hours of samples, which is the longest history. It
/// takes one sample each second, with the temperature of each core and the
/// series of each network interface. A drop of this value stops the collector,
/// writes the store file one last time, and lets the locks go.
#[derive(Debug)]
pub struct Logger {
    /// The store.
    shared: Arc<Shared>,
    /// The thread that takes the samples.
    collector: Option<Collector>,
    /// The thread that writes the store file. It holds the locks.
    keeper: Option<Keeper>,
    /// The file through which a dashboard program asks for the store file.
    request: Request,
    /// The text of the fault of the last write.
    fault: WriteFault,
    /// The count of the samples of the file that the store kept.
    restored: usize,
    /// The fault of a file that the logger could not read, and the path
    /// that the logger moved that file to.
    moved: Option<(file::Fault, PathBuf)>,
}

impl Logger {
    /// Takes the store file at `path`, reads it, and starts to log.
    ///
    /// `key` is the key of this machine, which [`crate::machine_key`]
    /// returns. The function returns `Ok(None)` while another program writes
    /// the store file, and while a dashboard program asks for it. It then
    /// holds no lock, no store, and no thread. The caller tries again later.
    ///
    /// # Errors
    ///
    /// This function returns an error when it cannot make the folder or a
    /// lock file, and when the system cannot start a thread. It also returns
    /// an error for a file that is no store file, and for a file that it can
    /// neither read nor move. That file stays in its place.
    pub fn start(path: &Path, key: &str) -> io::Result<Option<Self>> {
        Self::start_every(path, key, LOGGER_SAVE_INTERVAL)
    }

    /// Takes the store file as [`Logger::start`] does, and writes it each
    /// `interval`.
    ///
    /// A test of a caller passes a short interval, so it does not wait 5
    /// minutes for a write.
    ///
    /// # Errors
    ///
    /// This function returns the errors of [`Logger::start`].
    pub fn start_every(path: &Path, key: &str, interval: Duration) -> io::Result<Option<Self>> {
        Self::start_with(path, key, interval, SAMPLE_INTERVAL_MS)
    }

    /// Starts a logger that writes the store file each `interval`, and that
    /// takes a sample each `sample_ms` milliseconds.
    fn start_with(
        path: &Path,
        key: &str,
        interval: Duration,
        sample_ms: Timestamp,
    ) -> io::Result<Option<Self>> {
        let Some((locks, request)) = keeper::take_for_logger(path)? else {
            return Ok(None);
        };
        let shared = Arc::new(Shared::new(History::with_duration(MAX_HISTORY_MS)));
        // No query asks a logger for a temperature or for an interface, so
        // the logger sets both flags before the first sample.
        shared.sensors.store(true, Ordering::Relaxed);
        shared.interfaces.store(true, Ordering::Relaxed);
        let fault = WriteFault::default();
        let (state, keeper) =
            keeper::open_for_logger(&shared, path, key, interval, Arc::clone(&fault), locks);
        let (restored, moved) = match state {
            StoreFileState::Kept { restored, moved } => (restored, moved),
            StoreFileState::Locked => return Ok(None),
            StoreFileState::CannotWrite(cause) => return Err(io::Error::other(cause)),
            // The keeper left the file in its place for each state below, so the
            // logger must not write over it.
            StoreFileState::NotStoreFile(cause) => {
                return Err(io::Error::other(format!("It is not a store file. {cause}")));
            }
            StoreFileState::CannotRead(cause) => {
                return Err(io::Error::other(format!("The read failed. {cause}")));
            }
            StoreFileState::CannotMove { fault, cause } => {
                return Err(io::Error::other(format!(
                    "The logger can neither read nor move the file. {fault} {cause}"
                )));
            }
        };
        let collector = Collector::store(
            Arc::clone(&shared),
            Sampler::new(),
            Plan::new(sample_ms),
            now_ms() + WARM_MS,
        )?;
        Ok(Some(Self {
            shared,
            collector: Some(collector),
            keeper,
            request,
            fault,
            restored,
            moved,
        }))
    }

    /// Returns `true` while a dashboard program asks for the store file.
    ///
    /// The caller then stops the logger, and it starts a new one after the
    /// dashboard program let the file go.
    pub fn asked(&self) -> bool {
        self.request.asked()
    }

    /// Returns the count of the samples of the store file that the store
    /// kept at the start.
    pub fn restored(&self) -> usize {
        self.restored
    }

    /// Returns the fault of a store file that the logger could not read,
    /// and the path that the logger moved that file to.
    pub fn moved(&self) -> Option<&(file::Fault, PathBuf)> {
        self.moved.as_ref()
    }

    /// Returns the text of the fault of the last write of the store file, or
    /// `None` when the last write worked or no write ran.
    pub fn write_fault(&self) -> Option<String> {
        fault_of(&self.fault)
    }

    /// Returns the moment of the newest sample of the store, or `None` for a
    /// store with no sample.
    ///
    /// The collector adds a sample of the series `cpu` each second. A caller
    /// that reads the same moment for a long time therefore knows that the
    /// collector stopped.
    pub fn newest(&self) -> Option<Timestamp> {
        self.shared
            .store
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .history
            .newest("cpu")
    }

    /// Stops the logger, and returns the text of the fault of the last
    /// write, or `None` when that write worked.
    ///
    /// The method stops the collector, writes the store file one last time,
    /// and lets the locks go.
    pub fn stop(mut self) -> Option<String> {
        self.end();
        fault_of(&self.fault)
    }

    /// Stops the collector, and then the thread that writes the file.
    ///
    /// The collector stops first, so the last write holds its last sample.
    fn end(&mut self) {
        drop(self.collector.take());
        drop(self.keeper.take());
    }
}

impl Drop for Logger {
    fn drop(&mut self) {
        self.end();
    }
}

/// Returns the text that a write fault holds at this moment.
fn fault_of(fault: &Mutex<Option<String>>) -> Option<String> {
    fault.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Samples;
    use rustix::fs::{FlockOperation, flock};
    use std::fs;
    use std::time::Instant;

    const KEY: &str = "test-machine";
    const HOUR: Duration = Duration::from_secs(3600);
    const HOUR_MS: i64 = 3_600_000;

    /// The limit of a wait that must end by itself.
    const LONG: Duration = Duration::from_secs(30);

    /// The interval of the samples of a test, in milliseconds.
    const FAST_MS: Timestamp = 50;

    /// A folder for one test under the temporary folder of the system. The
    /// folder leaves when the value drops.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("thunderbox-logger-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }

        /// The store file in a folder that does not exist yet.
        fn file(&self) -> PathBuf {
            self.0.join("state").join(keeper::file_name(KEY))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Starts a logger that writes only at its stop.
    fn started(path: &Path) -> Logger {
        Logger::start_with(path, KEY, HOUR, FAST_MS)
            .expect("The logger must be able to make the folder.")
            .expect("A logger must take a free file.")
    }

    /// Waits until the collector of the logger took a sample.
    fn wait_for_a_sample(logger: &Logger) {
        let start = Instant::now();
        while logger.newest().is_none() && start.elapsed() < LONG {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Returns the series of the store file at `path`.
    fn series_of(path: &Path) -> Vec<file::Series> {
        let bytes = fs::read(path).expect("The store file must exist.");
        file::decode(
            &file::decompress(&bytes).expect("The file must be gzip."),
            KEY,
        )
        .expect("The file must hold the format.")
    }

    #[test]
    fn a_logger_takes_samples_with_no_query_and_its_stop_writes_them() {
        let scratch = Scratch::new("samples");
        let path = scratch.file();
        let logger = started(&path);
        wait_for_a_sample(&logger);
        assert!(
            logger.newest().is_some(),
            "The collector must take a sample with no query."
        );
        assert_eq!(logger.stop(), None, "The last write must work.");
        let names: Vec<String> = series_of(&path).into_iter().map(|(name, _)| name).collect();
        for name in ["cpu", "cpu.core.0", "memory.bytes"] {
            assert!(
                names.iter().any(|own| own == name),
                "The file must hold the series {name}. {names:?}"
            );
        }
    }

    /// The grid of 50 ms puts the first sample less than 300 ms after the
    /// start when the logger adds no time. The test therefore does not
    /// depend on the moment of its start.
    #[test]
    fn the_first_sample_of_a_logger_comes_after_the_time_that_the_processor_share_needs() {
        let scratch = Scratch::new("warm");
        let before = now_ms();
        let logger = started(&scratch.file());
        wait_for_a_sample(&logger);
        let first = logger
            .shared
            .store
            .lock()
            .unwrap()
            .history
            .range("cpu", i64::MIN, i64::MAX, u32::MAX)
            .first()
            .map(|(at, _)| *at)
            .expect("The store must hold a sample of the series cpu.");
        assert!(
            first - before >= 400,
            "The first sample came {} ms after the start. A read of the machine less than \
             200 ms after the first one gives the value 0 for the processor.",
            first - before
        );
    }

    #[test]
    fn a_logger_turns_on_the_sensors_and_the_interfaces() {
        let scratch = Scratch::new("flags");
        let logger = started(&scratch.file());
        assert!(
            logger.shared.sensors.load(Ordering::Relaxed),
            "No query asks a logger for a temperature, so the logger must ask."
        );
        assert!(
            logger.shared.interfaces.load(Ordering::Relaxed),
            "No query asks a logger for an interface, so the logger must ask."
        );
    }

    #[test]
    fn a_logger_reads_the_last_24_hours_of_the_file() {
        let scratch = Scratch::new("day");
        let path = scratch.file();
        let now = now_ms();
        let samples: Samples = [
            (now - 25 * HOUR_MS, 1.0),
            (now - 23 * HOUR_MS, 2.0),
            (now - 2_000, 3.0),
        ]
        .into_iter()
        .collect();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        file::write(KEY, &[("cpu", &samples)], fs::File::create(&path).unwrap()).unwrap();
        let logger = started(&path);
        assert_eq!(
            logger.restored(),
            2,
            "The logger must keep each sample of the last 24 hours, and no older sample."
        );
        assert!(logger.moved().is_none(), "The file is correct.");
    }

    #[test]
    fn a_logger_takes_no_file_that_another_program_writes() {
        let scratch = Scratch::new("second");
        let path = scratch.file();
        let first = started(&path);
        assert!(
            Logger::start_with(&path, KEY, HOUR, FAST_MS)
                .expect("The open must work.")
                .is_none(),
            "A second logger must not start while the first holds the file."
        );
        drop(first);
        assert!(
            Logger::start_with(&path, KEY, HOUR, FAST_MS)
                .expect("The open must work.")
                .is_some(),
            "A logger must start after the stop of the first one."
        );
    }

    #[test]
    fn a_logger_reads_the_request_of_a_dashboard_program() {
        let scratch = Scratch::new("request");
        let path = scratch.file();
        let logger = started(&path);
        assert!(!logger.asked(), "Nobody asks for the file.");
        let request = keeper::lock_file(&path, ".request").expect("The file must open.");
        flock(&request, FlockOperation::NonBlockingLockShared)
            .expect("The request lock must be free for a dashboard program.");
        assert!(
            logger.asked(),
            "The logger must read the request of a dashboard program."
        );
    }

    #[test]
    fn a_logger_returns_an_error_for_a_file_that_is_no_store_file_and_leaves_it() {
        let scratch = Scratch::new("text");
        let path = scratch.file();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "A note of a person.").unwrap();
        let error = Logger::start_with(&path, KEY, HOUR, FAST_MS)
            .expect_err("The path names no store file.")
            .to_string();
        assert!(error.contains("It is not a store file."), "{error}");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "A note of a person.",
            "The logger must change nothing at the path."
        );
    }

    #[test]
    fn a_logger_moves_a_file_that_it_cannot_read() {
        let scratch = Scratch::new("bad");
        let path = scratch.file();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // The file is a correct store file of another machine.
        let samples: Samples = [(now_ms() - 2_000, 3.0)].into_iter().collect();
        let other = fs::File::create(&path).unwrap();
        file::write("other-machine", &[("cpu", &samples)], other).unwrap();
        let logger = started(&path);
        assert!(
            logger.moved().is_some(),
            "The logger must report the file that it moved."
        );
        assert_eq!(logger.restored(), 0);
    }
}
