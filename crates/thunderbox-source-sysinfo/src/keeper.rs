//! The part that keeps the samples on a disk: the lock, the read at the start,
//! and the thread that writes.
//!
//! An older release writes one store file. This release writes one file for each
//! UTC day beside it. At the start, it copies the samples of a store file into those
//! files. ADR 0232 and ADR 0233 in `docs/contributor/adr` record those
//! rules. ADR 0222 records the rules of a store file that the module cannot use.

use std::ffi::OsString;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use rustix::fs::{FlockOperation, flock};
use thunderbox_core::{Timestamp, now_ms};

use crate::collect::Shared;
use crate::day_files::{DayFault, DayFiles};
use crate::days::{self, Joined, day_of};
use crate::disk::{Disk, SystemDisk};
use crate::file;
use crate::gaps;
use crate::history::hole_between;
use crate::unsaved::Unsaved;

/// The time between two writes of a dashboard and of a logger. A stop of the
/// process that writes no file therefore loses one minute of samples at most.
pub const SAVE_INTERVAL: Duration = Duration::from_secs(60);

/// The ends of the names that a damaged store file and the copy of a damaged day
/// file can take, in order.
///
/// The count limits the room that damaged files take. ADR 0222 in
/// `docs/contributor/adr` records the rule.
const BAD: [&str; 5] = [".bad", ".bad.2", ".bad.3", ".bad.4", ".bad.5"];

/// The longest key of a machine, in bytes.
const MAX_KEY: usize = 64;

/// Returns the key of a machine from its host name.
///
/// The key keeps each ASCII letter, digit, `-`, `.`, and `_` of the name, and
/// it writes `_` for each other byte. It keeps the first 64 bytes. An empty
/// name gives the key `unknown`.
pub fn key_of(host: &[u8]) -> String {
    let key: String = host
        .iter()
        .take(MAX_KEY)
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_') {
                char::from(*byte)
            } else {
                '_'
            }
        })
        .collect();
    if key.is_empty() {
        "unknown".to_string()
    } else {
        key
    }
}

/// Returns the key of this machine.
///
/// The key comes from the host name that the kernel reports. The function
/// `key_of` of this module keeps the plain bytes of that name.
pub fn machine_key() -> String {
    key_of(rustix::system::uname().nodename().to_bytes())
}

/// Returns the name of the store file for the key of a machine.
///
/// The key of `build-01` gives the name `sysinfo-build-01.bin.gz`.
pub fn file_name(key: &str) -> String {
    format!("sysinfo-{key}.bin.gz")
}

/// Returns a path beside `path`, with `suffix` after its file name.
pub(crate) fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// What an open of the store file found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreFileState {
    /// The data source holds the lock. It read the files, and a thread writes the
    /// new samples at each interval.
    Kept {
        /// The count of the samples of the files that the store kept. The count
        /// holds no hole.
        restored: usize,
        /// The fault of a store file that the data source could not use, and
        /// the path that the data source moved that file to. The data source
        /// then starts with the samples of the day files alone.
        moved: Option<(file::Fault, PathBuf)>,
        /// The faults of the day files. Each other day is good.
        days: Vec<DayFault>,
    },
    /// Another program holds the lock of the file. The data source keeps no
    /// file.
    Locked,
    /// The data source cannot make the folder or the lock file. The text
    /// names the cause. The data source keeps no file.
    CannotWrite(String),
    /// The path names a file that is no store file, or something that is no
    /// file. The text names the cause. The data source changes nothing at the
    /// path, and it keeps no file.
    NotStoreFile(String),
    /// The system returned an error for the read of the file. The text names
    /// the cause. The file stays in its place, because it can be a good store
    /// file. The data source keeps no file.
    CannotRead(String),
    /// The data source cannot use the store file, and it cannot move that file.
    /// The file stays in its place, and the data source keeps no file.
    CannotMove {
        /// The fault of the store file.
        fault: file::Fault,
        /// The text that names the cause of the move that did not work.
        cause: String,
    },
}

/// The open lock file, which holds the lock of the store file.
///
/// A lock of `flock` belongs to the open file, and a copy of the descriptor
/// shares it. A child process gets a copy of each descriptor while the system
/// starts it, also of a descriptor that closes at `exec`. A close alone
/// then leaves the lock with the copy until the child closes it. The drop
/// therefore lets the lock go first, and that call frees the lock for each
/// copy. The next open in this program then finds the file free.
#[derive(Debug)]
struct LockFile(File);

impl Drop for LockFile {
    fn drop(&mut self) {
        // The file closes after this call in any case, so an error changes
        // nothing.
        let _ = flock(&self.0, FlockOperation::Unlock);
    }
}

/// The longest time that a dashboard program waits for a logger to let the
/// lock of the store file go.
///
/// A logger reads the request four times each second, and it then writes
/// the file one time. ADR 0219 in `docs/contributor/adr` records the value
/// and the measured time of that write.
pub const HANDOFF_LIMIT: Duration = Duration::from_secs(5);

/// The time between two tries of the lock while a dashboard program waits for
/// a logger.
const HANDOFF_STEP: Duration = Duration::from_millis(20);

/// The locks that the writer of the store file holds.
///
/// Each writer holds the lock of the store file, which is the lock of the
/// file `NAME.lock`. A logger also holds the logger lock, which is the
/// lock of the file `NAME.logger`. That lock tells a dashboard program that
/// the writer gives the store file to it. ADR 0219 in `docs/contributor/adr`
/// records the three locks.
///
/// The drop lets the lock of the store file go first, and the logger lock
/// after it. A dashboard program that finds the lock of the store file taken
/// by a logger therefore finds the logger lock taken too, and it waits.
struct Held {
    /// The lock of the store file.
    lock: Option<LockFile>,
    /// The logger lock, or `None` for a dashboard program.
    logger: Option<LockFile>,
    /// A function that a test runs between the two steps of the drop.
    #[cfg(test)]
    between: Option<Box<dyn FnOnce() + Send>>,
}

impl Held {
    /// Returns the locks of a dashboard program, which holds the lock of the
    /// store file alone.
    fn alone(lock: LockFile) -> Self {
        Self {
            lock: Some(lock),
            logger: None,
            #[cfg(test)]
            between: None,
        }
    }
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Held")
            .field("lock", &self.lock)
            .field("logger", &self.logger)
            .finish()
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        drop(self.lock.take());
        #[cfg(test)]
        if let Some(between) = self.between.take() {
            between();
        }
        drop(self.logger.take());
    }
}

/// The locks of the store file that a logger holds.
#[derive(Debug)]
pub struct LoggerLocks(Held);

/// The open file `NAME.request`, through which a logger reads whether a
/// dashboard program asks for the store file.
///
/// A dashboard program holds a shared lock on that file while it waits for
/// the lock of the store file. ADR 0219 in `docs/contributor/adr` records the
/// rule.
#[derive(Debug)]
pub struct Request(File);

impl Request {
    /// Returns `true` while a dashboard program asks for the store file.
    ///
    /// The method tries an exclusive lock on the file, and it lets that lock
    /// go at once. The try fails only while a dashboard program holds its
    /// shared lock. An error of the system counts as no request.
    pub fn asked(&self) -> bool {
        match try_lock(&self.0, FlockOperation::NonBlockingLockExclusive) {
            Ok(true) => {
                // The lock was only a test, so the method lets it go at once.
                // An unlock that fails leaves the lock until the file closes.
                let _ = flock(&self.0, FlockOperation::Unlock);
                false
            }
            Ok(false) => true,
            Err(_) => false,
        }
    }
}

/// Makes the folder of the store file, and opens the lock file beside the
/// store file whose name ends in `suffix`.
///
/// The function makes the folder with the mode 0700 and the file with the
/// mode 0600, when they do not exist. No function deletes a lock file. A
/// delete would let a second program lock a new file while the first program
/// holds the old one.
///
/// # Errors
///
/// This function returns an error when it cannot make the folder, or when it
/// cannot open or make the file.
pub(crate) fn lock_file(path: &Path, suffix: &str) -> io::Result<File> {
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(beside(path, suffix))
}

/// Tries one lock on a lock file, and does not wait for it.
///
/// # Errors
///
/// This function returns an error when the system refuses the lock for a
/// reason other than a lock of another program. It returns `Ok(false)` when
/// a lock of another program stops this one.
fn try_lock(file: &File, operation: FlockOperation) -> io::Result<bool> {
    match flock(file, operation) {
        Ok(()) => Ok(true),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Returns `true` while a logger holds the logger lock of the store file.
///
/// The function tries a shared lock on the file `NAME.logger`, and it lets
/// that lock go at once. The try fails only while a logger holds its
/// exclusive lock. A file that does not exist, and an error of the system,
/// count as no logger.
fn logger_holds(path: &Path) -> bool {
    // The open makes no file, so a machine with no logger gets no file.
    let Ok(file) = File::open(beside(path, ".logger")) else {
        return false;
    };
    is_taken(LockFile(file))
}

/// Returns `true` while another open file holds an exclusive lock on this lock file.
///
/// The function tries a shared lock. The drop of the file lets that lock go for each
/// copy of the descriptor, as [`LockFile`] states. A close alone would leave the lock
/// with a child process that starts at that moment.
fn is_taken(file: LockFile) -> bool {
    matches!(
        try_lock(&file.0, FlockOperation::NonBlockingLockShared),
        Ok(false)
    )
}

/// Takes the lock of the store file for a dashboard program, and asks a
/// logger for it.
///
/// The function takes a free lock at once with [`take_lock`], and it then
/// touches no other file. When another program holds the lock, the function
/// takes these steps until one of them ends it:
///
/// 1. It takes a shared lock on the file `NAME.request`. A logger reads
///    that lock as a request. It then writes the store file, and it lets the
///    lock of the store file go.
/// 2. It reads whether a logger holds the file `NAME.logger`.
/// 3. It tries the lock of the store file, and it returns a lock that it
///    takes.
/// 4. It returns `Ok(None)` when step 2 found no logger while the request
///    stands. The other program is then a dashboard program, which keeps the
///    lock. A logger takes the logger lock first, and it then takes no
///    lock while a request stands. A logger therefore cannot take the lock
///    of the store file between step 2 and step 3.
/// 5. It returns `Ok(None)` after `limit`.
/// 6. It waits 20 ms.
///
/// The function lets the request go before it returns. ADR 0219 in
/// `docs/contributor/adr` records the rules.
///
/// # Errors
///
/// This function returns an error when it cannot make the folder or a lock
/// file. It also returns an error when the system refuses a lock for a
/// reason other than a lock of another program. It returns `Ok(None)` when
/// another program keeps the lock.
fn take_for_dashboard(path: &Path, limit: Duration) -> io::Result<Option<Held>> {
    if let Some(lock) = take_lock(path)? {
        return Ok(Some(Held::alone(lock)));
    }
    let start = std::time::Instant::now();
    // A logger holds the request file for a moment while it reads the
    // request, so the function tries the shared lock at each step.
    let mut pending = Some(lock_file(path, ".request")?);
    // The drop of this value lets the request go on each way out.
    let mut asks: Option<LockFile> = None;
    loop {
        if let Some(request) = pending.take() {
            if try_lock(&request, FlockOperation::NonBlockingLockShared)? {
                asks = Some(LockFile(request));
            } else {
                pending = Some(request);
            }
        }
        let gives = logger_holds(path);
        if let Some(lock) = take_lock(path)? {
            return Ok(Some(Held::alone(lock)));
        }
        if (!gives && asks.is_some()) || start.elapsed() >= limit {
            return Ok(None);
        }
        std::thread::sleep(HANDOFF_STEP);
    }
}

/// Takes the locks of the store file for a logger.
///
/// The function takes three steps, and a step that fails lets each lock go:
///
/// 1. It takes the logger lock. A second logger stops here. It therefore
///    never touches the request file, and the first logger reads no false
///    request.
/// 2. It reads the request. A logger takes no lock while a dashboard
///    program asks.
/// 3. It takes the lock of the store file.
///
/// # Errors
///
/// This function returns an error when it cannot make the folder or a lock
/// file. It also returns an error when the system refuses a lock for a reason
/// other than a lock of another program. It returns `Ok(None)` while another
/// program writes the store file, and while a dashboard program asks for it.
pub fn take_for_logger(path: &Path) -> io::Result<Option<(LoggerLocks, Request)>> {
    let logger = lock_file(path, ".logger")?;
    if !try_lock(&logger, FlockOperation::NonBlockingLockExclusive)? {
        return Ok(None);
    }
    let logger = LockFile(logger);
    let request = Request(lock_file(path, ".request")?);
    if request.asked() {
        return Ok(None);
    }
    let Some(lock) = take_lock(path)? else {
        return Ok(None);
    };
    let held = Held {
        lock: Some(lock),
        logger: Some(logger),
        #[cfg(test)]
        between: None,
    };
    Ok(Some((LoggerLocks(held), request)))
}

/// Opens the store file at `path` for the store of `shared`, as a logger
/// does.
///
/// `locks` holds the locks that [`take_for_logger`] returned. The function
/// takes the steps of [`open`] after the lock, and the thread that writes
/// the file keeps the locks until the [`Keeper`] drops.
pub fn open_for_logger(
    shared: &Arc<Shared>,
    path: &Path,
    key: &str,
    interval: Duration,
    report: SharedReport,
    locks: LoggerLocks,
) -> (StoreFileState, Option<Keeper>) {
    open_with(shared, path, key, interval, report, |_| Ok(Some(locks.0)))
}

/// Writes the new samples of the store of `shared` into the day files.
///
/// The function holds the lock of the store only while it takes the queue of the
/// new samples. The encode, gzip, and the wait for the disk hold no lock, so the
/// collector and a query wait for none of them. ADR 0187 in
/// `docs/contributor/adr` records the rule.
///
/// # Errors
///
/// This function returns an error when the write of a day returns one.
pub(crate) fn save(
    shared: &Shared,
    files: &mut DayFiles<impl Disk>,
    now: Timestamp,
) -> io::Result<()> {
    let mut store = shared.store.lock().unwrap_or_else(PoisonError::into_inner);
    let new = store.unsaved.as_mut().map(Unsaved::take);
    drop(store);
    files.save(new.unwrap_or_default(), now)
}

/// The thread that writes the day files.
///
/// A drop of this value stops the thread. The thread writes one last
/// time, and the drop waits until it ends.
#[derive(Debug)]
pub struct Keeper {
    /// The sender of the channel that stops the thread.
    stop: Option<Sender<()>>,
    /// The handle of the thread.
    thread: Option<JoinHandle<()>>,
}

impl Drop for Keeper {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            // A thread that panicked ended as well, so the result changes
            // nothing.
            let _ = thread.join();
        }
    }
}

/// What the writes of a keeper reported.
#[derive(Debug, Default)]
pub struct Report {
    /// The text of the fault of the last write, or `None` after a write that
    /// worked.
    pub fault: Option<String>,
    /// The damage of the day files that the writes found. It holds no damage that
    /// the open reported.
    pub days: Vec<DayFault>,
}

/// The report of the writes, which the thread of the keeper changes and its owner
/// reads.
pub type SharedReport = Arc<Mutex<Report>>;

/// Locks a report. A thread that panicked leaves the report as it was.
pub fn lock_report(report: &Mutex<Report>) -> MutexGuard<'_, Report> {
    report.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the store file at `path` for the store of `shared`.
///
/// The function takes these steps:
///
/// 1. It makes the folder of the file, with the mode 0700, when the folder
///    does not exist.
/// 2. It opens the lock file beside the store file, and it takes the lock.
/// 3. It reads the store file of an older release, copies its samples into the
///    day files, and reads the day files of the history. [`prepare`] states the
///    rules.
/// 4. It starts the thread that writes the new samples each `interval`, and one
///    last time when the [`Keeper`] drops.
///
/// The function returns the keeper only for [`StoreFileState::Kept`].
///
/// When a logger holds the lock, step 2 asks for the file, and it waits up
/// to [`HANDOFF_LIMIT`]. [`take_for_dashboard`] states the rules.
pub fn open(
    shared: &Arc<Shared>,
    path: &Path,
    key: &str,
    interval: Duration,
    report: SharedReport,
) -> (StoreFileState, Option<Keeper>) {
    let locks = |path: &Path| take_for_dashboard(path, HANDOFF_LIMIT);
    open_with(shared, path, key, interval, report, locks)
}

/// Opens the store file as [`open`] does, with the locks that `locks`
/// returns for the path.
fn open_with(
    shared: &Arc<Shared>,
    path: &Path,
    key: &str,
    interval: Duration,
    report: SharedReport,
    locks: impl FnOnce(&Path) -> io::Result<Option<Held>>,
) -> (StoreFileState, Option<Keeper>) {
    let lock = match locks(path) {
        Ok(Some(lock)) => lock,
        Ok(None) => return (StoreFileState::Locked, None),
        Err(error) => return (StoreFileState::CannotWrite(error.to_string()), None),
    };
    let opened = prepare(SystemDisk, shared, path, key, now_ms());
    let (kept, mut files) = match opened {
        Ok(opened) => opened,
        Err(state) => return (state, None),
    };
    let (stop, wait) = mpsc::channel();
    let known = match &kept {
        StoreFileState::Kept { days, .. } => days.clone(),
        _ => Vec::new(),
    };
    let thread = {
        let shared = Arc::clone(shared);
        std::thread::Builder::new()
            .name("thunderbox-store-file".into())
            .spawn(move || {
                // The thread holds the lock until its last write.
                let _lock = lock;
                let write = || {
                    let result = save(&shared, &mut files, now_ms());
                    let mut report = lock_report(&report);
                    for fault in files.take_faults() {
                        // Damage that the program could not copy stays in the file,
                        // so a later write can find it again.
                        if !known.contains(&fault) && !report.days.contains(&fault) {
                            report.days.push(fault);
                        }
                    }
                    result
                };
                run(write, &wait, interval, &report);
                // No thread empties the queue from now on.
                forget_unsaved(&shared);
            })
    };
    match thread {
        Ok(thread) => (
            kept,
            Some(Keeper {
                stop: Some(stop),
                thread: Some(thread),
            }),
        ),
        Err(error) => {
            forget_unsaved(shared);
            (StoreFileState::CannotWrite(error.to_string()), None)
        }
    }
}

/// Lets the store of `shared` keep no queue of new samples.
fn forget_unsaved(shared: &Shared) {
    let mut store = shared.store.lock().unwrap_or_else(PoisonError::into_inner);
    store.unsaved = None;
}

/// Reads the samples of the earlier runs into the store of `shared`, and returns
/// the day files for the writes.
///
/// The caller holds the lock of the store file. `now` is the present moment of
/// the wall clock. The function takes these steps:
///
/// 1. It reads the store file. A file that does not exist gives no sample, and an
///    empty file gives none either. The function moves a store file that it cannot
///    use to a free name of [`BAD`]. For each other fault, it changes nothing at
///    the path and returns the state.
/// 2. It copies the samples of the store file into the day files with
///    [`DayFiles::import`].
/// 3. It reads the day files of the history. It joins their samples with those of
///    a store file that stayed in its place.
/// 4. It puts the samples into the store with
///    [`crate::history::History::restore`], and it starts the queue of the new
///    samples. It adds a hole to each gap inside a run, which an older release left.
///    [`gaps::holes_of`] states the rule. No file gets those holes.
/// 5. It deletes the files that are too old.
///
/// # Errors
///
/// This function returns the state of an open that keeps no file.
pub(crate) fn prepare<D: Disk>(
    disk: D,
    shared: &Shared,
    path: &Path,
    key: &str,
    now: Timestamp,
) -> Result<(StoreFileState, DayFiles<D>), StoreFileState> {
    let (old, moved) = match read(&disk, path, key) {
        Ok(Found::Samples(saved)) => (saved, None),
        Ok(Found::Damaged(fault)) => match move_aside(&disk, path) {
            Ok(bad) => (None, Some((fault, bad))),
            Err(error) => {
                let cause = error.to_string();
                return Err(StoreFileState::CannotMove { fault, cause });
            }
        },
        Ok(Found::NoStore(cause)) => return Err(StoreFileState::NotStoreFile(cause.to_string())),
        Err(error) => return Err(StoreFileState::CannotRead(error.to_string())),
    };
    let mut files = DayFiles::new(disk, path, key);
    let mut faults = Vec::new();
    // The conversion frees each vector as soon as it took its samples.
    let old = old.map(|saved| {
        let series = saved.into_iter();
        series
            .map(|(name, samples)| (name, samples.into_iter().collect()))
            .collect::<Joined>()
    });
    let old = old.filter(|saved| !files.import(saved, &mut faults));
    let lock = || shared.store.lock().unwrap_or_else(PoisonError::into_inner);
    let keep_ms = lock().history.keep_ms();
    let mut saved = files.read(now.saturating_sub(keep_ms), now, &mut faults);
    if let Some(old) = old {
        // The history alone counts here, so `restore` drops each other sample.
        saved.samples = days::join(&old, &saved.samples);
    }
    let mut unsaved = Unsaved::new(files.has_older(day_of(now)));
    let mut store = lock();
    let taken = store.history.snapshot();
    for (name, (last, is_hole)) in &saved.newest {
        let first = taken.iter().find(|(own, _)| own == name);
        let next = first
            .and_then(|(_, samples)| samples.front())
            .map_or(now, |(at, _)| at);
        match hole_between(*last, next).filter(|_| !is_hole) {
            Some(hole) => unsaved.add_hole(name, hole),
            None => unsaved.know(name),
        }
    }
    for (name, samples) in &taken {
        for (at, value) in samples.iter() {
            unsaved.add(name, at, value);
        }
    }
    let clock = saved.samples.get(gaps::CLOCK);
    let holes: Arc<[gaps::Hole]> = clock.map_or_else(Vec::new, gaps::holes_of).into();
    let series = saved.samples.into_iter();
    let restored = store.history.restore(
        series.map(|(name, samples)| (name, gaps::with_holes(samples, Arc::clone(&holes)))),
        now,
    );
    store.unsaved = Some(unsaved);
    drop(store);
    files.delete_old(now);
    let state = StoreFileState::Kept {
        restored,
        moved,
        days: faults,
    };
    Ok((state, files))
}

/// Makes the folder of the store file, and takes the lock of the file.
///
/// The lock file has the name of the store file with `.lock` at the end.
/// [`lock_file`] states why no function deletes a lock file.
///
/// # Errors
///
/// This function returns an error when it cannot make the folder or the lock
/// file. It also returns an error when the system refuses the lock for a
/// reason other than a lock of another program. It returns `Ok(None)` when
/// another program holds the lock.
fn take_lock(path: &Path) -> io::Result<Option<LockFile>> {
    let lock = lock_file(path, ".lock")?;
    match flock(&lock, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(Some(LockFile(lock))),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// What a read of the path of the store file found.
enum Found {
    /// The samples of the store file, or `None` for a path with no file and for
    /// an empty file.
    Samples(Option<Vec<file::Series>>),
    /// A store file that this program cannot use.
    Damaged(file::Fault),
    /// Something that is no store file. The text names the cause.
    NoStore(&'static str),
}

/// The count of the bytes that decide whether a file is a store file.
const HEAD: u64 = 4096;

/// Reads the store file.
///
/// The function reads a regular file alone. A read of a pipe could wait
/// for ever.
///
/// # Errors
///
/// This function returns an error when the system returns one, except for a file
/// that does not exist.
fn read(disk: &impl Disk, path: &Path, key: &str) -> io::Result<Found> {
    let Some(about) = disk.about(path)? else {
        return Ok(Found::Samples(None));
    };
    if !about.is_file {
        return Ok(Found::NoStore(
            "The path names a folder, a pipe, or a device, and not a file.",
        ));
    }
    // An empty file holds no sample.
    if about.length == 0 {
        return Ok(Found::Samples(None));
    }
    if !file::starts_as_store(disk.read(path, HEAD)?.as_slice())? {
        return Ok(Found::NoStore(
            "The content of the file does not start as a store file does.",
        ));
    }
    let bytes = disk.read(path, u64::MAX)?;
    let samples = file::decompress(&bytes).and_then(|inner| file::decode(&inner, key));
    Ok(samples.map_or_else(Found::Damaged, |samples| Found::Samples(Some(samples))))
}

/// Moves the store file to a name of [`free_bad_name`], and returns the new path.
///
/// # Errors
///
/// This function returns an error when the system refuses the move, and when
/// each name holds a file. The store file then stays in its place.
fn move_aside(disk: &impl Disk, path: &Path) -> io::Result<PathBuf> {
    let bad = free_bad_name(disk, path)?;
    disk.rename(path, &bad)?;
    Ok(bad)
}

/// Returns the first path of [`BAD`] beside the store file that names nothing.
///
/// # Errors
///
/// This function returns an error when each name holds a file, and when the system
/// returns one.
pub(crate) fn free_bad_name(disk: &impl Disk, path: &Path) -> io::Result<PathBuf> {
    for suffix in BAD {
        let bad = beside(path, suffix);
        if disk.is_free(&bad)? {
            return Ok(bad);
        }
    }
    Err(io::Error::other(
        "Five older files with .bad in their names stand beside it already.",
    ))
}

/// Calls `save` at each interval until the channel stops, and then one last
/// time.
///
/// A panic of `save` counts as a write that returned an error. The thread then
/// lives on, so the next write tries again.
fn run(
    mut save: impl FnMut() -> io::Result<()>,
    stop: &Receiver<()>,
    interval: Duration,
    report: &SharedReport,
) {
    loop {
        let last = !matches!(stop.recv_timeout(interval), Err(RecvTimeoutError::Timeout));
        // A panic can leave a part of a chunk, and the next write reads the file
        // again.
        let result = catch_unwind(AssertUnwindSafe(&mut save))
            .unwrap_or_else(|_| Err(io::Error::other("The write of the file panicked.")));
        lock_report(report).fault = result.err().map(|error| error.to_string());
        if last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{History, Samples};
    use crate::test_disk::Machine;
    use std::collections::BTreeMap;
    use std::fs;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    mod locks;
    mod model;

    const KEY: &str = "test-machine";

    /// A folder for one test under the temporary folder of the system. The
    /// folder leaves when the value drops.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("thunderbox-keeper-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }

        /// The store file in a folder that does not exist yet.
        fn file(&self) -> PathBuf {
            self.0.join("state").join("thunderbox").join(file_name(KEY))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Returns a shared store of one hour that holds one sample of `cpu` at
    /// each of the moments.
    fn shared_with(moments: &[i64]) -> Arc<Shared> {
        let shared = Arc::new(Shared::new(History::new()));
        {
            let mut store = shared.store.lock().unwrap();
            for at in moments {
                store.history.push("cpu", *at, *at as f64);
            }
        }
        shared
    }

    /// Returns the samples of `cpu` of a store.
    fn cpu_of(shared: &Shared) -> Vec<(i64, f64)> {
        shared
            .store
            .lock()
            .unwrap()
            .history
            .range("cpu", i64::MIN, i64::MAX, u32::MAX)
    }

    fn open_at(
        shared: &Arc<Shared>,
        path: &Path,
        interval: Duration,
    ) -> (StoreFileState, Option<Keeper>) {
        open(shared, path, KEY, interval, SharedReport::default())
    }

    const HOUR: Duration = Duration::from_secs(3600);

    /// Returns the day files beside the store file, in order.
    fn day_files_of(path: &Path) -> Vec<PathBuf> {
        let folder = path.parent().unwrap();
        let mut files: Vec<PathBuf> = fs::read_dir(folder)
            .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
            .unwrap_or_default();
        files.retain(|file| days::day_of_name(path, file.file_name().unwrap()).is_some());
        files.sort();
        files
    }

    /// Writes the store file of an older release, with the samples of `shared`.
    fn write_old(path: &Path, shared: &Shared) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let snapshot = shared.store.lock().unwrap().history.snapshot();
        let series: Vec<(&str, &Samples)> = snapshot
            .iter()
            .map(|(name, samples)| (name.as_str(), samples))
            .collect();
        file::write(KEY, &series, File::create(path).unwrap()).unwrap();
    }

    /// Puts a folder at the place of each day file that a write can need, so each
    /// write returns an error.
    fn stop_the_writes(path: &Path) {
        let today = day_of(now_ms());
        for day in [today - 1, today, today + 1] {
            fs::create_dir_all(days::file_of(path, day)).unwrap();
        }
    }

    #[test]
    fn the_key_keeps_the_plain_bytes_of_the_host_name() {
        assert_eq!(key_of(b"build-01.example_lan"), "build-01.example_lan");
        assert_eq!(key_of(b"a b/c\xc3\xa4"), "a_b_c__");
        assert_eq!(key_of(b""), "unknown");
        assert_eq!(key_of(&[b'x'; 100]).len(), 64);
    }

    #[test]
    fn the_name_of_the_file_holds_the_key() {
        assert_eq!(file_name("build-01"), "sysinfo-build-01.bin.gz");
    }

    #[test]
    fn the_key_of_this_machine_is_never_empty() {
        assert!(!machine_key().is_empty());
    }

    #[test]
    fn a_drop_writes_the_file_that_the_next_open_reads() {
        let scratch = Scratch::new("drop");
        let now = now_ms();
        let first = shared_with(&[now - 2_000, now - 1_000]);
        let (opened, keeper) = open_at(&first, &scratch.file(), HOUR);
        assert_eq!(
            opened,
            StoreFileState::Kept {
                restored: 0,
                moved: None,
                days: Vec::new(),
            },
            "A folder that does not exist must give an empty file."
        );
        drop(keeper);
        assert!(!scratch.file().exists(), "Only an older release writes it.");
        assert!(
            !day_files_of(&scratch.file()).is_empty(),
            "The drop must write the samples."
        );

        let second = Arc::new(Shared::new(History::new()));
        let (opened, _keeper) = open_at(&second, &scratch.file(), HOUR);
        assert_eq!(
            opened,
            StoreFileState::Kept {
                restored: 2,
                moved: None,
                days: Vec::new(),
            }
        );
        let samples = cpu_of(&second);
        assert_eq!(
            samples[..2],
            [
                (now - 2_000, (now - 2_000) as f64),
                (now - 1_000, (now - 1_000) as f64)
            ],
            "The second open must read the samples of the first."
        );
    }

    #[test]
    fn the_thread_writes_the_file_at_each_interval() {
        let scratch = Scratch::new("interval");
        let shared = shared_with(&[now_ms()]);
        let (_, keeper) = open_at(&shared, &scratch.file(), Duration::from_millis(20));
        let start = Instant::now();
        while day_files_of(&scratch.file()).is_empty() && start.elapsed() < Duration::from_secs(10)
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            !day_files_of(&scratch.file()).is_empty(),
            "The thread must write the file before the drop."
        );
        drop(keeper);
    }

    /// A copy of the descriptor stands for the copy that a child process gets
    /// while the system starts it. The copy shares the lock of the open file.
    #[test]
    fn the_drop_of_the_lock_file_lets_the_lock_go_while_a_copy_of_it_is_open() {
        let scratch = Scratch::new("copy");
        let path = scratch.file();
        let lock = take_lock(&path)
            .expect("The folder must be made.")
            .expect("A new file must take the lock.");
        let copy = lock.0.try_clone().expect("The descriptor must copy.");
        assert!(
            take_lock(&path).expect("The open must work.").is_none(),
            "The lock must stop a second open while the first holds it."
        );
        drop(lock);
        assert!(
            take_lock(&path).expect("The open must work.").is_some(),
            "The drop must let the lock go, also while a copy stays open."
        );
        drop(copy);
    }

    #[test]
    fn a_read_of_the_logger_lock_lets_it_go_while_a_copy_of_the_file_is_open() {
        let scratch = Scratch::new("read-copy");
        let path = scratch.file();
        let file = lock_file(&path, ".logger").expect("The file must open.");
        let copy = file.try_clone().expect("The descriptor must copy.");
        assert!(!is_taken(LockFile(file)), "No program holds the lock.");
        assert!(
            take_for_logger(&path)
                .expect("The open must work.")
                .is_some(),
            "The read must not stop a logger, also while a copy stays open."
        );
        drop(copy);
    }

    #[test]
    fn a_second_open_of_one_file_finds_the_lock() {
        let scratch = Scratch::new("lock");
        let shared = shared_with(&[]);
        let (_, keeper) = open_at(&shared, &scratch.file(), HOUR);
        assert!(keeper.is_some());
        let other = shared_with(&[]);
        let (opened, second) = open_at(&other, &scratch.file(), HOUR);
        assert_eq!(
            opened,
            StoreFileState::Locked,
            "A second open must find the lock."
        );
        assert!(second.is_none(), "A second open must start no thread.");
        drop(keeper);
        let (opened, third) = open_at(&other, &scratch.file(), HOUR);
        assert!(
            matches!(opened, StoreFileState::Kept { .. }),
            "An open after the drop must take the lock. {opened:?}"
        );
        drop(third);
    }

    #[test]
    fn a_folder_that_the_program_cannot_make_gives_no_file() {
        let scratch = Scratch::new("folder");
        fs::create_dir_all(&scratch.0).unwrap();
        // A plain file stands where the folder must be.
        fs::write(scratch.0.join("state"), b"x").unwrap();
        let shared = shared_with(&[]);
        let (opened, keeper) = open_at(&shared, &scratch.file(), HOUR);
        assert!(
            matches!(opened, StoreFileState::CannotWrite(_)),
            "A folder that the program cannot make must give no file. {opened:?}"
        );
        assert!(keeper.is_none());
    }

    /// Writes `bytes` as the store file, opens it, and returns what the open
    /// found and the content of the moved file.
    fn open_bad(name: &str, bytes: &[u8]) -> (StoreFileState, Option<Vec<u8>>, Arc<Shared>) {
        let scratch = Scratch::new(name);
        fs::create_dir_all(scratch.file().parent().unwrap()).unwrap();
        fs::write(scratch.file(), bytes).unwrap();
        let shared = shared_with(&[now_ms()]);
        let (opened, keeper) = open_at(&shared, &scratch.file(), HOUR);
        let moved = fs::read(beside(&scratch.file(), ".bad")).ok();
        drop(keeper);
        assert!(
            !scratch.file().exists() && !day_files_of(&scratch.file()).is_empty(),
            "The program must still save its samples."
        );
        (opened, moved, shared)
    }

    /// Returns a store file of one sample, with the key `key`.
    fn file_of(key: &str, edit: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
        let samples: Samples = [(now_ms(), 1.0)].into_iter().collect();
        let mut inner = file::encode(key, &[("cpu", &samples)]);
        edit(&mut inner);
        let mut out = Vec::new();
        file::compress(&inner, &mut out).unwrap();
        out
    }

    #[test]
    fn a_store_file_that_the_program_cannot_use_moves_to_the_name_with_bad() {
        let other_machine = file_of("other-machine", |_| {});
        let newer = file_of(KEY, |inner| inner[8] = 2);
        let whole = file_of(KEY, |_| {});
        let cut = &whole[..whole.len() - 4];
        for (name, bytes) in [
            ("machine", other_machine.as_slice()),
            ("version", newer.as_slice()),
            ("cut", cut),
            ("start", &whole[..12]),
        ] {
            let (opened, moved, shared) = open_bad(name, bytes);
            assert!(
                matches!(
                    opened,
                    StoreFileState::Kept {
                        restored: 0,
                        moved: Some(_),
                        ..
                    }
                ),
                "The case {name} must keep the file and move the old one. {opened:?}"
            );
            assert_eq!(
                moved.as_deref(),
                Some(bytes),
                "The case {name} must keep each byte of the old file."
            );
            assert_eq!(
                cpu_of(&shared).len(),
                1,
                "The case {name} must start with the samples of this run alone."
            );
        }
    }

    /// Writes one sample of `cpu` for each moment into the day files of a store
    /// file, with one chunk for each sample. It returns the files and their
    /// content.
    fn write_days(path: &Path, moments: &[i64]) -> Vec<(PathBuf, Vec<u8>)> {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
        for at in moments {
            let samples: Samples = [(*at, *at as f64)].into_iter().collect();
            let mut chunk = Vec::new();
            file::write(KEY, &[("cpu", &samples)], &mut chunk).unwrap();
            let day = days::file_of(path, day_of(*at));
            match files.iter_mut().find(|(file, _)| *file == day) {
                Some((_, bytes)) => bytes.append(&mut chunk),
                None => files.push((day, chunk)),
            }
        }
        for (file, bytes) in &files {
            fs::write(file, bytes).unwrap();
        }
        files
    }

    /// Returns the moments of the samples of `cpu` that are no hole.
    fn moments_of(shared: &Shared) -> Vec<i64> {
        let samples = cpu_of(shared).into_iter();
        samples
            .filter(|(_, value)| !value.is_nan())
            .map(|(at, _)| at)
            .collect()
    }

    /// Returns a shared store of `hours` hours that holds no sample.
    fn empty_store(hours: i64) -> Arc<Shared> {
        Arc::new(Shared::new(History::with_duration(hours * 3_600_000)))
    }

    #[test]
    fn an_open_copies_the_store_file_into_the_day_files_and_shows_both() {
        let scratch = Scratch::new("days");
        let path = scratch.file();
        let now = now_ms();
        // 20 hours ago, 10 hours ago, and now lie in two UTC days or in one.
        let hour = 3_600_000;
        let of_days = [now - 20 * hour, now - 10 * hour, now - 3_000];
        write_days(&path, &of_days);
        write_old(&path, &shared_with(&[now - 3_000, now - 2_000]));
        let all = [of_days[0], of_days[1], now - 3_000, now - 2_000];
        // The second open finds no store file, and the same samples.
        for _ in 0..2 {
            let shared = empty_store(24);
            let (opened, keeper) = open_at(&shared, &path, HOUR);
            assert_eq!(
                opened,
                StoreFileState::Kept {
                    restored: 4,
                    moved: None,
                    days: Vec::new(),
                },
                "A moment of both files must count once."
            );
            assert_eq!(moments_of(&shared), all);
            drop(keeper);
            assert!(!path.exists() && beside(&path, ".imported").exists());
        }
    }

    /// Returns the moments of `cpu` in the file of the day of `now`. A hole has
    /// its sign changed.
    fn in_file(machine: &Machine, now: Timestamp) -> Vec<Timestamp> {
        let day = day_of(now);
        let path = days::file_of(Path::new("/state/a"), day);
        let bytes = machine.get(&path).unwrap_or_default();
        let moments = day * days::DAY_MS..(day + 1) * days::DAY_MS;
        let scan = days::scan(&bytes, KEY, &moments, 0, file::Limits::default());
        let samples = scan.samples.get("cpu").into_iter().flat_map(Samples::iter);
        let sign = |(at, value): (i64, f64)| if value.is_nan() { -at } else { at };
        samples.map(sign).collect()
    }

    /// Noon of 2026-12-31 in UTC.
    const NOON: Timestamp = 1_798_718_400_000;

    /// Runs a program of this release from `now`, which takes the samples of
    /// `cpu` and then stops. `before` holds the samples that it took before the
    /// open.
    fn run_once(machine: &Machine, now: Timestamp, before: &[i64], after: &[i64]) -> Arc<Shared> {
        let shared = shared_with(before);
        let path = Path::new("/state/a");
        let (_, mut files) = prepare(machine.program(), &shared, path, KEY, now).unwrap();
        let mut staging = History::new();
        for at in after {
            staging.push("cpu", *at, 1.0);
            shared.store.lock().unwrap().take_from(&mut staging);
        }
        save(&shared, &mut files, now).unwrap();
        shared
    }

    #[test]
    fn a_hole_separates_the_samples_of_two_runs_in_the_file() {
        let machine = Machine::default();
        run_once(&machine, NOON, &[], &[NOON + 1_000]);
        assert_eq!(in_file(&machine, NOON), [NOON + 1_000]);
        // The second run takes its first sample after the open.
        let second = NOON + 11_000;
        run_once(&machine, second, &[], &[second + 1_000]);
        let two = [NOON + 1_000, -(NOON + 6_000), second + 1_000];
        assert_eq!(in_file(&machine, NOON), two);
        // The third run takes its first sample before the open.
        let third = NOON + 32_000;
        run_once(&machine, third, &[third - 10_000], &[third]);
        let three = [-(NOON + 17_000), third - 10_000, third];
        assert_eq!(in_file(&machine, NOON), [&two[..], &three].concat());
    }

    #[test]
    fn a_run_with_no_sample_adds_one_hole_at_most() {
        let machine = Machine::default();
        run_once(&machine, NOON, &[], &[NOON]);
        for minute in 1..4 {
            run_once(&machine, NOON + minute * 60_000, &[], &[]);
        }
        assert_eq!(in_file(&machine, NOON), [NOON, -(NOON + 30_000)]);
    }

    #[test]
    fn a_run_on_a_later_day_starts_its_file_with_a_hole() {
        let machine = Machine::default();
        run_once(&machine, NOON, &[], &[NOON]);
        let later = NOON + 3 * days::DAY_MS;
        run_once(&machine, later, &[], &[later]);
        assert_eq!(
            in_file(&machine, later),
            [-(later - days::DAY_MS / 2), later]
        );
    }

    #[test]
    fn a_start_shows_a_hole_for_a_sleep_that_an_older_release_saved_with_none() {
        let machine = Machine::default();
        let second = 1_000;
        let sleep = 600 * second;
        let run = |from: i64| (0..40).map(move |index| from + index * second);
        let (first, second_part) = (NOON, NOON + 39 * second + sleep);
        let old: Vec<i64> = run(first).chain(run(second_part)).collect();
        let cpu: Samples = old.iter().map(|at| (*at, 1.0)).collect();
        // This network interface came after the sleep.
        let late: Samples = run(second_part).map(|at| (at, 1.0)).collect();
        let mut bytes = Vec::new();
        file::write(KEY, &[("cpu", &cpu), ("late", &late)], &mut bytes).unwrap();
        let path = Path::new("/state/a");
        let file = days::file_of(path, day_of(NOON));
        machine.put(&file, &bytes);
        let now = old[old.len() - 1] + second;
        let shared = Arc::new(Shared::new(History::with_duration(86_400_000)));
        let (state, _) = prepare(machine.program(), &shared, path, KEY, now).unwrap();
        assert!(
            matches!(state, StoreFileState::Kept { restored: 120, .. }),
            "The count must hold no hole. {state:?}"
        );
        let holes = |name: &str| -> Vec<i64> {
            let store = shared.store.lock().unwrap();
            let samples = store.history.samples(name).unwrap().iter();
            let holes = samples.filter(|(_, value)| value.is_nan());
            holes.map(|(at, _)| at).collect()
        };
        let of_run = now - second / 2;
        assert_eq!(holes("cpu"), [NOON + 39 * second + sleep / 2, of_run]);
        assert_eq!(holes("late"), [of_run]);
        assert_eq!(
            machine.get(&file).unwrap(),
            bytes,
            "The start must not change the file."
        );
    }

    #[test]
    fn a_sleep_gives_the_file_one_hole_and_the_next_start_adds_none() {
        let machine = Machine::default();
        let shared = shared_with(&[]);
        let path = Path::new("/state/a");
        let (_, mut files) = prepare(machine.program(), &shared, path, KEY, NOON).unwrap();
        let moments = [NOON, NOON + 1_000, NOON + 601_000, NOON + 602_000];
        let mut staging = History::new();
        for (index, at) in moments.into_iter().enumerate() {
            staging.push("cpu", at, 1.0);
            let mut store = shared.store.lock().unwrap();
            store.add(&mut staging, at, Some(1_000));
            drop(store);
            // The write before the sleep saves the first samples.
            if index == 1 {
                save(&shared, &mut files, at).unwrap();
            }
        }
        let now = NOON + 603_000;
        save(&shared, &mut files, now).unwrap();
        let expected = [
            NOON,
            NOON + 1_000,
            -(NOON + 301_000),
            NOON + 601_000,
            now - 1_000,
        ];
        assert_eq!(in_file(&machine, NOON), expected);
        let next = run_once(&machine, now, &[], &[]);
        let holes = cpu_of(&next)
            .into_iter()
            .filter(|(_, value)| value.is_nan());
        let holes: Vec<i64> = holes.map(|(at, _)| at).collect();
        assert_eq!(holes, [NOON + 301_000, now - 500]);
    }

    #[test]
    fn the_hole_of_a_sleep_hides_no_saved_sample() {
        let machine = Machine::default();
        let shared = shared_with(&[]);
        let path = Path::new("/state/a");
        // An earlier run saved this sample, and the clock then moved back.
        let saved = NOON + 60_000;
        run_once(&machine, saved, &[], &[saved]);
        let (_, mut files) = prepare(machine.program(), &shared, path, KEY, NOON).unwrap();
        let mut staging = History::new();
        for at in [NOON, NOON + 1_000, NOON + 601_000] {
            staging.push("cpu", at, 1.0);
            let mut store = shared.store.lock().unwrap();
            store.add(&mut staging, at, Some(1_000));
        }
        save(&shared, &mut files, NOON + 602_000).unwrap();
        let moments = in_file(&machine, NOON);
        assert!(moments.contains(&saved), "{moments:?}");
        assert!(moments.contains(&-(NOON + 301_000)), "{moments:?}");
    }

    #[test]
    fn a_keeper_that_stopped_leaves_no_queue() {
        let scratch = Scratch::new("queue");
        let shared = shared_with(&[now_ms()]);
        let has_queue = || shared.store.lock().unwrap().unsaved.is_some();
        assert!(!has_queue(), "A store with no keeper needs no queue.");
        let (_, keeper) = open_at(&shared, &scratch.file(), HOUR);
        assert!(has_queue());
        drop(keeper);
        assert!(!has_queue(), "No thread empties the queue any more.");
    }

    #[test]
    fn a_start_keeps_the_8_newest_day_files() {
        let machine = Machine::default();
        for day in 0..9 {
            let at = NOON + day * days::DAY_MS;
            let moments: Samples = [(at, 1.0)].into_iter().collect();
            let mut bytes = Vec::new();
            file::write(KEY, &[("cpu", &moments)], &mut bytes).unwrap();
            machine.put(&days::file_of(Path::new("/state/a"), day_of(at)), &bytes);
        }
        run_once(&machine, NOON + 8 * days::DAY_MS, &[], &[]);
        let oldest = days::file_of(Path::new("/state/a"), day_of(NOON));
        assert_eq!(machine.get(&oldest), None);
        assert_eq!(machine.paths().len(), 8);
    }

    #[test]
    fn a_store_of_one_hour_takes_one_hour_of_the_day_files() {
        let scratch = Scratch::new("days-hour");
        let now = now_ms();
        write_days(&scratch.file(), &[now - 2 * 3_600_000, now - 1_000]);
        let shared = empty_store(1);
        let (_, _keeper) = open_at(&shared, &scratch.file(), HOUR);
        assert_eq!(moments_of(&shared), [now - 1_000]);
    }

    #[test]
    fn a_damaged_store_file_leaves_the_samples_of_the_day_files() {
        let scratch = Scratch::new("days-bad");
        let now = now_ms();
        write_days(&scratch.file(), &[now - 1_000]);
        let whole = file_of(KEY, |_| {});
        fs::write(scratch.file(), &whole[..whole.len() - 4]).unwrap();
        let shared = empty_store(1);
        let (opened, _keeper) = open_at(&shared, &scratch.file(), HOUR);
        assert!(
            matches!(
                opened,
                StoreFileState::Kept {
                    restored: 1,
                    moved: Some(_),
                    ..
                }
            ),
            "{opened:?}"
        );
        assert_eq!(moments_of(&shared), [now - 1_000]);
    }

    /// The store file of an older program can hold samples of a day whose file
    /// is already in a higher version of the format.
    #[test]
    fn a_day_file_of_a_higher_version_stays_and_the_samples_of_the_store_file_count_once() {
        let scratch = Scratch::new("days-newer");
        let path = scratch.file();
        let now = now_ms();
        let moments = [now - 3_000, now - 2_000];
        let of_store = shared_with(&moments);
        write_old(&path, &of_store);
        let newer = file_of(KEY, |inner| inner[8] = 2);
        for at in moments {
            fs::write(days::file_of(&path, day_of(at)), &newer).unwrap();
        }
        let before = names_beside(&scratch);
        let shared = empty_store(1);
        let (opened, keeper) = open_at(&shared, &path, HOUR);
        assert!(
            matches!(
                &opened,
                StoreFileState::Kept {
                    restored: 2,
                    moved: None,
                    days,
                } if matches!(days[0], DayFault::NotCopied { .. })
            ),
            "{opened:?}"
        );
        assert_eq!(moments_of(&shared), moments);
        drop(keeper);
        for at in moments {
            let file = days::file_of(&path, day_of(at));
            assert_eq!(fs::read(file).unwrap(), newer);
        }
        let mut after = names_beside(&scratch);
        after.retain(|name| !name.ends_with(".lock"));
        assert_eq!(after, before, "The program must move no day file.");
    }

    /// Writes `bytes` at the path of the store file, and opens the path.
    fn open_over(scratch: &Scratch, bytes: &[u8]) -> (StoreFileState, Option<Keeper>) {
        fs::create_dir_all(scratch.file().parent().unwrap()).unwrap();
        fs::write(scratch.file(), bytes).unwrap();
        open_at(&shared_with(&[now_ms()]), &scratch.file(), HOUR)
    }

    /// Returns the names of the files beside the store file, in order.
    fn names_beside(scratch: &Scratch) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(scratch.file().parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_that_is_no_store_file_stays_as_it_is() {
        let name = file_name(KEY);
        let mut other = Vec::new();
        file::compress(b"a page of text", &mut other).unwrap();
        let mut short = Vec::new();
        file::compress(b"TBY", &mut short).unwrap();
        for (case, bytes) in [
            ("text", b"title = \"board\"\n".as_slice()),
            ("one-byte", b"\x1f".as_slice()),
            ("other-gzip", other.as_slice()),
            ("short-gzip", short.as_slice()),
            ("plain-store", b"TBXSTORE\x01\x00".as_slice()),
        ] {
            let scratch = Scratch::new(case);
            let (opened, keeper) = open_over(&scratch, bytes);
            assert!(
                matches!(opened, StoreFileState::NotStoreFile(_)) && keeper.is_none(),
                "The case {case} must start no thread that writes. {opened:?}"
            );
            assert_eq!(
                fs::read(scratch.file()).unwrap(),
                bytes,
                "The case {case} must leave each byte of the file."
            );
            assert_eq!(
                names_beside(&scratch),
                [name.clone(), format!("{name}.lock")],
                "The case {case} must move no file."
            );
        }
    }

    #[test]
    fn a_folder_at_the_path_stays_in_its_place() {
        let scratch = Scratch::new("is-folder");
        fs::create_dir_all(scratch.file().join("inner")).unwrap();
        let (opened, keeper) = open_at(&shared_with(&[now_ms()]), &scratch.file(), HOUR);
        assert!(
            matches!(opened, StoreFileState::NotStoreFile(_)) && keeper.is_none(),
            "A folder must get no store. {opened:?}"
        );
        assert!(
            scratch.file().join("inner").is_dir(),
            "The folder must stay in its place."
        );
    }

    #[test]
    fn a_fault_of_the_system_during_the_read_leaves_the_file_in_its_place() {
        // A symbolic link to its own path gives an error of the system that is
        // not "not found", for each account.
        let scratch = Scratch::new("loop");
        fs::create_dir_all(scratch.file().parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(scratch.file(), scratch.file()).unwrap();
        let (opened, keeper) = open_at(&shared_with(&[now_ms()]), &scratch.file(), HOUR);
        assert!(
            matches!(opened, StoreFileState::CannotRead(_)) && keeper.is_none(),
            "The run must save nothing. {opened:?}"
        );
        assert!(
            fs::symlink_metadata(scratch.file()).is_ok(),
            "The program must not move a file that it could not read."
        );

        // A good store file that the account cannot read.
        let scratch = Scratch::new("no-read");
        let good = file_of(KEY, |_| {});
        fs::create_dir_all(scratch.file().parent().unwrap()).unwrap();
        fs::write(scratch.file(), &good).unwrap();
        let mode = |mode| fs::set_permissions(scratch.file(), fs::Permissions::from_mode(mode));
        mode(0o000).unwrap();
        if fs::read(scratch.file()).is_ok() {
            // The account root reads each file, so this part tests nothing.
            return;
        }
        let (opened, keeper) = open_at(&shared_with(&[now_ms()]), &scratch.file(), HOUR);
        assert!(
            matches!(opened, StoreFileState::CannotRead(_)) && keeper.is_none(),
            "The run must save nothing. {opened:?}"
        );
        mode(0o600).unwrap();
        assert_eq!(
            fs::read(scratch.file()).unwrap(),
            good,
            "The good store file must stay in its place."
        );
    }

    #[test]
    fn a_damaged_store_file_never_replaces_an_older_one() {
        let scratch = Scratch::new("older");
        let whole = file_of(KEY, |_| {});
        let cut = &whole[..whole.len() - 4];
        fs::create_dir_all(scratch.file().parent().unwrap()).unwrap();
        let older = beside(&scratch.file(), ".bad");
        fs::write(&older, b"older").unwrap();
        let (_, keeper) = open_over(&scratch, cut);
        drop(keeper);
        assert_eq!(
            fs::read(&older).unwrap(),
            b"older",
            "The older file must keep its bytes."
        );
        assert_eq!(
            fs::read(beside(&scratch.file(), ".bad.2")).unwrap(),
            cut,
            "The damaged file must take the next free name."
        );
    }

    /// The names for a copy are not free, so the damage stays in the file, and each
    /// read of the file finds it again.
    #[test]
    fn damage_that_stays_in_a_day_file_gives_one_report() {
        for is_known in [true, false] {
            let scratch = Scratch::new(if is_known { "known" } else { "new" });
            let path = scratch.file();
            let now = now_ms();
            let (file, whole) = write_days(&path, &[now]).remove(0);
            for suffix in [".bad", ".bad.2", ".bad.3", ".bad.4", ".bad.5"] {
                fs::write(beside(&path, suffix), suffix).unwrap();
            }
            if is_known {
                fs::write(&file, [&b"damage"[..], &whole].concat()).unwrap();
            }
            let fault = DayFault::Damaged {
                file: file.clone(),
                copy: None,
            };
            let shared = shared_with(&[]);
            let report = SharedReport::default();
            let interval = Duration::from_millis(20);
            let (opened, keeper) = open(&shared, &path, KEY, interval, Arc::clone(&report));
            let StoreFileState::Kept { days, .. } = opened else {
                panic!("The open must keep the file. {opened:?}");
            };
            assert_eq!(days.contains(&fault), is_known);
            for step in 1..=2 {
                // Another length makes the next write read the file again.
                let mut bytes = fs::read(&file).unwrap();
                bytes.extend(b"damage");
                fs::write(&file, &bytes).unwrap();
                let mut store = shared.store.lock().unwrap();
                store.unsaved.as_mut().unwrap().add("cpu", now + step, 1.0);
                drop(store);
                let start = Instant::now();
                while fs::metadata(&file).unwrap().len() == bytes.len() as u64 {
                    assert!(start.elapsed() < Duration::from_secs(10), "No write came.");
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            drop(keeper);
            let expected = if is_known { vec![] } else { vec![fault] };
            assert_eq!(lock_report(&report).days, expected);
        }
    }

    #[test]
    fn a_damaged_store_file_stays_when_each_name_for_it_holds_a_file() {
        let scratch = Scratch::new("full");
        let whole = file_of(KEY, |_| {});
        let cut = &whole[..whole.len() - 4];
        fs::create_dir_all(scratch.file().parent().unwrap()).unwrap();
        for suffix in [".bad", ".bad.2", ".bad.3", ".bad.4", ".bad.5"] {
            fs::write(beside(&scratch.file(), suffix), suffix).unwrap();
        }
        let before = names_beside(&scratch).len();
        let (opened, keeper) = open_over(&scratch, cut);
        assert!(
            matches!(opened, StoreFileState::CannotMove { .. }) && keeper.is_none(),
            "The run must save nothing. {opened:?}"
        );
        assert_eq!(fs::read(scratch.file()).unwrap(), cut);
        assert_eq!(
            names_beside(&scratch).len(),
            before + 2,
            "Only the store file and the lock file may join the five files."
        );
        for suffix in [".bad", ".bad.2", ".bad.3", ".bad.4", ".bad.5"] {
            assert_eq!(
                fs::read(beside(&scratch.file(), suffix)).unwrap(),
                suffix.as_bytes()
            );
        }
    }

    #[test]
    fn an_empty_file_gives_no_sample_and_stays() {
        let scratch = Scratch::new("empty");
        let (opened, keeper) = open_over(&scratch, b"");
        assert_eq!(
            opened,
            StoreFileState::Kept {
                restored: 0,
                moved: None,
                days: Vec::new(),
            }
        );
        drop(keeper);
        assert_eq!(fs::read(scratch.file()).unwrap(), b"");
        assert!(!day_files_of(&scratch.file()).is_empty());
        assert!(!beside(&scratch.file(), ".bad").exists());
    }

    #[test]
    fn a_write_and_an_import_keep_the_files_private() {
        let scratch = Scratch::new("mode");
        let (_, keeper) = open_at(&shared_with(&[]), &scratch.file(), HOUR);
        drop(keeper);
        // The import writes the file of 2 days ago, and a write makes the other.
        let now = now_ms();
        write_old(&scratch.file(), &shared_with(&[now - 2 * days::DAY_MS]));
        let (_, keeper) = open_at(&shared_with(&[now]), &scratch.file(), HOUR);
        drop(keeper);
        assert!(
            !beside(&scratch.file(), ".tmp").exists(),
            "The rename must leave no temporary file."
        );
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let files = day_files_of(&scratch.file());
        assert_eq!(files.len(), 2);
        for file in files {
            assert_eq!(mode(&file), 0o600, "Only the owner may read the file.");
        }
        assert_eq!(
            mode(scratch.file().parent().unwrap()),
            0o700,
            "Only the owner may read the folder that the program made."
        );
    }

    #[test]
    fn the_write_holds_the_lock_of_the_store_only_to_take_the_new_samples() {
        let machine = Machine::default();
        let disk = machine.program();
        let shared = shared_with(&[NOON]);
        let path = Path::new("/state/a");
        let (_, mut files) = prepare(disk.clone(), &shared, path, KEY, NOON).unwrap();
        let steps = std::rc::Rc::new(std::cell::Cell::new(0));
        disk.watch({
            let (shared, steps) = (Arc::clone(&shared), std::rc::Rc::clone(&steps));
            move || {
                steps.set(steps.get() + 1);
                let mut store = shared.store.try_lock().expect("The lock must be free.");
                // The collector can add a sample at each step of a write.
                let mut staging = History::new();
                staging.push("cpu", NOON + steps.get() * 1_000, 1.0);
                store.take_from(&mut staging);
            }
        });
        save(&shared, &mut files, NOON).unwrap();
        assert!(steps.get() > 3, "The write must take some steps.");
        assert_eq!(in_file(&machine, NOON), [NOON]);
        let count = steps.get();
        save(&shared, &mut files, NOON).unwrap();
        let moments: Vec<i64> = (0..=count).map(|step| NOON + step * 1_000).collect();
        assert_eq!(
            in_file(&machine, NOON),
            moments,
            "The next write must save each sample that arrived during the first."
        );
    }

    #[test]
    fn a_write_that_fails_reports_its_fault() {
        let scratch = Scratch::new("fault");
        let shared = shared_with(&[now_ms()]);
        let report = SharedReport::default();
        let (_, keeper) = open(&shared, &scratch.file(), KEY, HOUR, Arc::clone(&report));
        stop_the_writes(&scratch.file());
        drop(keeper);
        assert!(
            lock_report(&report).fault.is_some(),
            "A write that fails must leave the text of its fault."
        );
    }

    #[test]
    fn a_panic_of_a_write_is_a_fault_and_the_next_write_tries_again() {
        let report = SharedReport::default();
        let writes = std::cell::Cell::new(0);
        let (stop, wait) = mpsc::channel();
        let stop = std::cell::RefCell::new(Some(stop));
        let save = || {
            writes.set(writes.get() + 1);
            match writes.get() {
                1 => panic!("The first write of the test panics."),
                2 => assert_eq!(
                    lock_report(&report).fault.as_deref(),
                    Some("The write of the file panicked."),
                    "The panic must leave its text."
                ),
                _ => {}
            }
            if writes.get() == 2 {
                // The third write is the last one.
                stop.borrow_mut().take();
            }
            Ok(())
        };
        run(save, &wait, Duration::from_millis(1), &report);
        assert_eq!(writes.get(), 3, "A panic must not end the writes.");
        assert_eq!(
            lock_report(&report).fault,
            None,
            "A write that works must remove the fault."
        );
    }
}
