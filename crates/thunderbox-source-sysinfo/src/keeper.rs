//! The part that keeps the store file: the lock, the read at the start, and
//! the thread that writes the file.
//!
//! ADR 0185 in `docs/contributor/adr` records the rules of this module, and ADR
//! 0222 records the rules of a file that the module cannot use. The module
//! `file` holds the format. The module `days` reads the day files beside the
//! store file, as ADR 0231 states.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use rustix::fs::{FlockOperation, flock};
use thunderbox_core::now_ms;

use crate::collect::Shared;
use crate::days;
use crate::file;
use crate::history::Samples;

/// The time between two writes of the store file. A stop of the process that
/// writes no file therefore loses one minute of samples at most.
pub const SAVE_INTERVAL: Duration = Duration::from_secs(60);

/// The ends of the names that a damaged store file can take, in order.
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
    /// The data source holds the lock. It read the file, and a thread writes
    /// the file at each interval.
    Kept {
        /// The count of the samples of the file that the store kept.
        restored: usize,
        /// The fault of a store file that the data source could not use, and
        /// the path that the data source moved that file to. The data source
        /// then starts with the samples of the day files alone.
        moved: Option<(file::Fault, PathBuf)>,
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

/// The paths of one store file, and the lock that the data source holds.
#[derive(Debug)]
struct Paths {
    /// The store file.
    file: PathBuf,
    /// The temporary file that each write fills before the rename.
    temp: PathBuf,
    /// The key of this machine.
    key: String,
    /// The locks of the writer. The locks last as long as this value.
    _lock: Held,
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
    // The close of the file lets a lock that the try took go.
    matches!(
        try_lock(&file, FlockOperation::NonBlockingLockShared),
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
    fault: WriteFault,
    locks: LoggerLocks,
) -> (StoreFileState, Option<Keeper>) {
    open_with(shared, path, key, interval, fault, |_| Ok(Some(locks.0)))
}

impl Paths {
    /// Writes the store into the temporary file, and then renames that file
    /// over the store file.
    ///
    /// [`write_store`] states the part of the write that holds the lock of the
    /// store.
    ///
    /// # Errors
    ///
    /// This method returns an error when a step of the write returns one.
    fn save(&self, shared: &Shared) -> io::Result<()> {
        let temp = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&self.temp)?;
        write_store(shared, &self.key, BufWriter::new(&temp))?;
        // The data reaches the disk before the rename. A stop of the machine
        // then leaves the old file or the new file, and never a part.
        temp.sync_all()?;
        fs::rename(&self.temp, &self.file)
    }
}

/// Writes the store file of the store of `shared` into `out`.
///
/// The function holds the lock of the store only while it takes a snapshot
/// with [`crate::history::History::snapshot`]. The snapshot shares the blocks
/// of the store, so it copies no sample. The function then lets the lock go,
/// and it encodes the snapshot and runs gzip with no lock. The collector and
/// a query therefore wait for the snapshot alone. A sample that arrives
/// during the write goes into the next write. ADR 0187 in
/// `docs/contributor/adr` records the rule.
///
/// # Errors
///
/// This function returns an error when the writer returns one.
fn write_store(shared: &Shared, key: &str, out: impl Write) -> io::Result<()> {
    let snapshot = shared
        .store
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .history
        .snapshot();
    let series: Vec<(&str, &Samples)> = snapshot
        .iter()
        .map(|(name, samples)| (name.as_str(), samples))
        .collect();
    file::write(key, &series, out)
}

/// The thread that writes the store file.
///
/// A drop of this value stops the thread. The thread writes the file one last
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

/// The text of the last fault of a write, or `None` after a write that
/// worked.
pub type WriteFault = Arc<Mutex<Option<String>>>;

/// Opens the store file at `path` for the store of `shared`.
///
/// The function takes these steps:
///
/// 1. It makes the folder of the file, with the mode 0700, when the folder
///    does not exist.
/// 2. It opens the lock file beside the store file, and it takes the lock.
/// 3. It reads the store file. A file that does not exist gives no sample, and
///    an empty file gives none either. The function moves a store file that it
///    cannot use to a free name of [`BAD`]. For each other fault, it changes
///    nothing at the path and returns no keeper.
/// 4. It reads the day files of the history with [`days::read`], and it joins
///    their samples with the samples of the store file. It puts the result into
///    the store with [`crate::history::History::restore`]. The function changes
///    no day file.
/// 5. It starts the thread that writes the file each `interval`, and one last
///    time when the [`Keeper`] drops.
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
    fault: WriteFault,
) -> (StoreFileState, Option<Keeper>) {
    let locks = |path: &Path| take_for_dashboard(path, HANDOFF_LIMIT);
    open_with(shared, path, key, interval, fault, locks)
}

/// Opens the store file as [`open`] does, with the locks that `locks`
/// returns for the path.
fn open_with(
    shared: &Arc<Shared>,
    path: &Path,
    key: &str,
    interval: Duration,
    fault: WriteFault,
    locks: impl FnOnce(&Path) -> io::Result<Option<Held>>,
) -> (StoreFileState, Option<Keeper>) {
    let lock = match locks(path) {
        Ok(Some(lock)) => lock,
        Ok(None) => return (StoreFileState::Locked, None),
        Err(error) => return (StoreFileState::CannotWrite(error.to_string()), None),
    };
    // An early return leaves the path as it is, because only the thread of the
    // keeper writes there.
    let (saved, moved) = match read(path, key) {
        Ok(Found::Samples(saved)) => (saved, None),
        Ok(Found::Damaged(fault)) => match move_aside(path) {
            Ok(bad) => (Vec::new(), Some((fault, bad))),
            Err(error) => {
                let cause = error.to_string();
                return (StoreFileState::CannotMove { fault, cause }, None);
            }
        },
        Ok(Found::NoStore(cause)) => {
            return (StoreFileState::NotStoreFile(cause.to_string()), None);
        }
        Err(error) => return (StoreFileState::CannotRead(error.to_string()), None),
    };
    let now = now_ms();
    let keep_ms = shared
        .store
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .history
        .keep_ms();
    let saved = days::join(saved, days::read(path, key, now - keep_ms, now));
    let restored = shared
        .store
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .history
        .restore(saved, now);
    let paths = Paths {
        file: path.to_path_buf(),
        temp: beside(path, ".tmp"),
        key: key.to_string(),
        _lock: lock,
    };
    let (stop, wait) = mpsc::channel();
    let thread = {
        let shared = Arc::clone(shared);
        std::thread::Builder::new()
            .name("thunderbox-store-file".into())
            .spawn(move || run(|| paths.save(&shared), &wait, interval, &fault))
    };
    match thread {
        Ok(thread) => (
            StoreFileState::Kept { restored, moved },
            Some(Keeper {
                stop: Some(stop),
                thread: Some(thread),
            }),
        ),
        Err(error) => (StoreFileState::CannotWrite(error.to_string()), None),
    }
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
    /// The samples of the store file. A path with no file and an empty file
    /// give no series.
    Samples(Vec<file::Series>),
    /// A store file that this program cannot use.
    Damaged(file::Fault),
    /// Something that is no store file. The text names the cause.
    NoStore(&'static str),
}

/// Reads the store file.
///
/// The function reads a regular file alone. A read of a pipe could wait
/// for ever.
///
/// # Errors
///
/// This function returns an error when the system returns one, except for a file
/// that does not exist.
fn read(path: &Path, key: &str) -> io::Result<Found> {
    let about = match fs::metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Found::Samples(Vec::new()));
        }
        about => about?,
    };
    if !about.is_file() {
        return Ok(Found::NoStore(
            "The path names a folder, a pipe, or a device, and not a file.",
        ));
    }
    // An empty file holds no byte that a write could destroy.
    if about.len() == 0 {
        return Ok(Found::Samples(Vec::new()));
    }
    if !file::starts_as_store(File::open(path)?)? {
        return Ok(Found::NoStore(
            "The content of the file does not start as a store file does.",
        ));
    }
    let bytes = fs::read(path)?;
    let samples = file::decompress(&bytes).and_then(|inner| file::decode(&inner, key));
    Ok(samples.map_or_else(Found::Damaged, Found::Samples))
}

/// Moves the store file to the first name of [`BAD`] that holds no file, and
/// returns the new path.
///
/// # Errors
///
/// This function returns an error when the system refuses the move, and when
/// each name holds a file. The store file then stays in its place.
fn move_aside(path: &Path) -> io::Result<PathBuf> {
    for suffix in BAD {
        let bad = beside(path, suffix);
        match fs::symlink_metadata(&bad) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::rename(path, &bad)?;
                return Ok(bad);
            }
            Err(error) => return Err(error),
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
    save: impl Fn() -> io::Result<()>,
    stop: &Receiver<()>,
    interval: Duration,
    fault: &WriteFault,
) {
    loop {
        let last = !matches!(stop.recv_timeout(interval), Err(RecvTimeoutError::Timeout));
        // A panic can leave a part of the temporary file alone, and the next
        // write starts that file again.
        let result = catch_unwind(AssertUnwindSafe(&save))
            .unwrap_or_else(|_| Err(io::Error::other("The write of the file panicked.")));
        *fault.lock().unwrap_or_else(PoisonError::into_inner) =
            result.err().map(|error| error.to_string());
        if last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::History;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    mod locks;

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
        open(shared, path, KEY, interval, WriteFault::default())
    }

    const HOUR: Duration = Duration::from_secs(3600);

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
                moved: None
            },
            "A folder that does not exist must give an empty file."
        );
        drop(keeper);
        assert!(scratch.file().exists(), "The drop must write the file.");

        let second = Arc::new(Shared::new(History::new()));
        let (opened, _keeper) = open_at(&second, &scratch.file(), HOUR);
        assert_eq!(
            opened,
            StoreFileState::Kept {
                restored: 2,
                moved: None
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
        while !scratch.file().exists() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            scratch.file().exists(),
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
            file::decode(
                &file::decompress(&fs::read(scratch.file()).unwrap()).unwrap(),
                KEY
            )
            .is_ok(),
            "The next write must replace the file that the program could not read."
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
                        moved: Some(_)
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
            let day = days::file_of(path, *at);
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
    fn an_open_joins_the_store_file_with_the_day_files_and_changes_no_day_file() {
        let scratch = Scratch::new("days");
        let path = scratch.file();
        let now = now_ms();
        // 20 hours ago, 10 hours ago, and now lie in two UTC days or in one.
        let hour = 3_600_000;
        let of_days = [now - 20 * hour, now - 10 * hour, now - 3_000];
        let files = write_days(&path, &of_days);
        let of_store = shared_with(&[now - 3_000, now - 2_000]);
        write_store(&of_store, KEY, File::create(&path).unwrap()).unwrap();

        let shared = empty_store(24);
        let (opened, keeper) = open_at(&shared, &path, HOUR);
        assert_eq!(
            opened,
            StoreFileState::Kept {
                restored: 4,
                moved: None
            },
            "A moment of both files must count once."
        );
        let all = [of_days[0], of_days[1], now - 3_000, now - 2_000];
        assert_eq!(moments_of(&shared), all);
        drop(keeper);
        for (file, bytes) in &files {
            assert_eq!(
                &fs::read(file).unwrap(),
                bytes,
                "A day file must not change."
            );
        }
        let saved = file::decompress(&fs::read(&path).unwrap()).unwrap();
        let saved = file::decode(&saved, KEY).unwrap();
        let in_file = saved[0].1.iter().filter(|(_, value)| !value.is_nan());
        assert_eq!(
            in_file.map(|(at, _)| *at).collect::<Vec<_>>(),
            all,
            "The program must still write the whole store into the store file."
        );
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
                    moved: Some(_)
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
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        write_store(&of_store, KEY, File::create(&path).unwrap()).unwrap();
        let newer = file_of(KEY, |inner| inner[8] = 2);
        for at in moments {
            fs::write(days::file_of(&path, at), &newer).unwrap();
        }
        let before = names_beside(&scratch);
        let shared = empty_store(1);
        let (opened, keeper) = open_at(&shared, &path, HOUR);
        assert_eq!(
            opened,
            StoreFileState::Kept {
                restored: 2,
                moved: None
            }
        );
        assert_eq!(moments_of(&shared), moments);
        drop(keeper);
        for at in moments {
            assert_eq!(fs::read(days::file_of(&path, at)).unwrap(), newer);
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
    fn an_empty_file_gives_no_sample_and_the_next_write_replaces_it() {
        let scratch = Scratch::new("empty");
        let (opened, keeper) = open_over(&scratch, b"");
        assert_eq!(
            opened,
            StoreFileState::Kept {
                restored: 0,
                moved: None
            }
        );
        drop(keeper);
        assert!(fs::read(scratch.file()).unwrap().len() > 2);
        assert!(!beside(&scratch.file(), ".bad").exists());
    }

    #[test]
    fn a_write_leaves_no_temporary_file_and_keeps_the_file_private() {
        let scratch = Scratch::new("mode");
        let shared = shared_with(&[now_ms()]);
        let (_, keeper) = open_at(&shared, &scratch.file(), HOUR);
        drop(keeper);
        assert!(
            !beside(&scratch.file(), ".tmp").exists(),
            "The rename must leave no temporary file."
        );
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            mode(&scratch.file()),
            0o600,
            "Only the owner may read the file."
        );
        assert_eq!(
            mode(scratch.file().parent().unwrap()),
            0o700,
            "Only the owner may read the folder that the program made."
        );
    }

    /// A writer that checks the lock of the store at each write. At its first
    /// write it adds a sample to the store, as the collector can do during a
    /// write of the file.
    struct Watcher<'a> {
        shared: &'a Shared,
        bytes: Vec<u8>,
        writes: usize,
        locked: usize,
        added: bool,
    }

    impl Write for Watcher<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes += 1;
            match self.shared.store.try_lock() {
                Ok(mut store) if !self.added => {
                    store.history.push("cpu", LATE, -1.0);
                    self.added = true;
                }
                Ok(_) => {}
                Err(_) => self.locked += 1,
            }
            self.bytes.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The moment of the sample that arrives during the write.
    const LATE: i64 = 1_700_000_100_000;

    #[test]
    fn the_write_holds_the_lock_of_the_store_only_to_take_the_snapshot() {
        let moments: Vec<i64> = (0..3_000).map(|i| LATE - 3_000_000 + i * 1000).collect();
        let shared = shared_with(&moments);
        let before = cpu_of(&shared);
        let mut watcher = Watcher {
            shared: &shared,
            bytes: Vec::new(),
            writes: 0,
            locked: 0,
            added: false,
        };
        write_store(&shared, KEY, &mut watcher).unwrap();
        assert!(
            watcher.writes > 0,
            "The write must give bytes to the writer."
        );
        assert_eq!(
            watcher.locked, 0,
            "The encode and gzip must run while the lock of the store is free."
        );
        assert!(
            watcher.added,
            "The test must add a sample during the write."
        );

        let saved = file::decode(&file::decompress(&watcher.bytes).unwrap(), KEY).unwrap();
        let bits = |samples: &[(i64, f64)]| -> Vec<(i64, u64)> {
            samples.iter().map(|(at, v)| (*at, v.to_bits())).collect()
        };
        assert_eq!(
            bits(&saved[0].1),
            bits(&before),
            "The file must hold the store of the moment of the snapshot, with each bit."
        );
        assert_eq!(
            cpu_of(&shared).last(),
            Some(&(LATE, -1.0)),
            "A sample that arrives during the write must stay in the store for the next write."
        );
    }

    #[test]
    fn a_write_that_fails_reports_its_fault() {
        let scratch = Scratch::new("fault");
        let shared = shared_with(&[now_ms()]);
        let fault = WriteFault::default();
        let (_, keeper) = open(&shared, &scratch.file(), KEY, HOUR, Arc::clone(&fault));
        // A folder at the place of the temporary file stops the write.
        fs::create_dir_all(beside(&scratch.file(), ".tmp")).unwrap();
        drop(keeper);
        assert!(
            fault.lock().unwrap().is_some(),
            "A write that fails must leave the text of its fault."
        );
    }

    #[test]
    fn a_panic_of_a_write_is_a_fault_and_the_next_write_tries_again() {
        let fault = WriteFault::default();
        let writes = std::cell::Cell::new(0);
        let (stop, wait) = mpsc::channel();
        let stop = std::cell::RefCell::new(Some(stop));
        let save = || {
            writes.set(writes.get() + 1);
            match writes.get() {
                1 => panic!("The first write of the test panics."),
                2 => assert_eq!(
                    fault.lock().unwrap().as_deref(),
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
        run(save, &wait, Duration::from_millis(1), &fault);
        assert_eq!(writes.get(), 3, "A panic must not end the writes.");
        assert_eq!(
            *fault.lock().unwrap(),
            None,
            "A write that works must remove the fault."
        );
    }
}
