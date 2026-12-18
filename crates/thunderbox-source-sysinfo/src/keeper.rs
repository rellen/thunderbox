//! The part that keeps the store file: the lock, the read at the start, and
//! the thread that writes the file.
//!
//! ADR 0185 in `docs/contributor/adr` records the rules of this module. The
//! module `file` holds the format.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use rustix::fs::{FlockOperation, flock};
use thunderbox_core::now_ms;

use crate::collect::Shared;
use crate::file;
use crate::history::Samples;

/// The time between two writes of the store file. A stop of the process that
/// writes no file therefore loses one minute of samples at most.
pub const SAVE_INTERVAL: Duration = Duration::from_secs(60);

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
fn beside(path: &Path, suffix: &str) -> PathBuf {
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
        /// The fault of a file that the data source could not read, and the
        /// path that the data source moved that file to. The data source
        /// then starts with no saved sample.
        moved: Option<(file::Fault, PathBuf)>,
    },
    /// Another program holds the lock of the file. The data source keeps no
    /// file.
    Locked,
    /// The data source cannot make the folder or the lock file. The text
    /// names the cause. The data source keeps no file.
    CannotWrite(String),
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
    /// The open lock file. The lock lasts as long as this value.
    _lock: LockFile,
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
/// 3. It reads the store file. A file that does not exist gives no sample. It
///    moves a file that it cannot read to the same name with `.bad` at the
///    end.
/// 4. It puts the samples of the file into the store with
///    [`crate::history::History::restore`].
/// 5. It starts the thread that writes the file each `interval`, and one last
///    time when the [`Keeper`] drops.
///
/// The function returns the keeper only for [`StoreFileState::Kept`].
pub fn open(
    shared: &Arc<Shared>,
    path: &Path,
    key: &str,
    interval: Duration,
    fault: WriteFault,
) -> (StoreFileState, Option<Keeper>) {
    let lock = match take_lock(path) {
        Ok(Some(lock)) => lock,
        Ok(None) => return (StoreFileState::Locked, None),
        Err(error) => return (StoreFileState::CannotWrite(error.to_string()), None),
    };
    let (saved, moved) = match read(path, key) {
        Ok(saved) => (saved, None),
        Err(fault) => {
            let bad = beside(path, ".bad");
            // A rename that fails leaves the file in its place. The next write
            // then replaces it.
            let _ = fs::rename(path, &bad);
            (Vec::new(), Some((fault, bad)))
        }
    };
    let restored = shared
        .store
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .history
        .restore(saved, now_ms());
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
            .spawn(move || run(&shared, &paths, &wait, interval, &fault))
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
/// The lock file has the name of the store file with `.lock` at the end. The
/// function never deletes it, because a delete would let a second program
/// lock a new file while the first program holds the old one.
///
/// # Errors
///
/// This function returns an error when it cannot make the folder or the lock
/// file. It also returns an error when the system refuses the lock for a
/// reason other than a lock of another program. It returns `Ok(None)` when
/// another program holds the lock.
fn take_lock(path: &Path) -> io::Result<Option<LockFile>> {
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(beside(path, ".lock"))?;
    match flock(&lock, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(Some(LockFile(lock))),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Reads the store file.
///
/// A file that does not exist gives no series.
///
/// # Errors
///
/// This function returns a [`file::Fault`] for a file that it cannot read.
fn read(path: &Path, key: &str) -> Result<Vec<file::Series>, file::Fault> {
    match fs::read(path) {
        Ok(bytes) => file::decode(&file::decompress(&bytes)?, key),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(file::Fault::Gzip(error.to_string())),
    }
}

/// Writes the file at each interval until the channel stops, and then one last
/// time.
fn run(
    shared: &Shared,
    paths: &Paths,
    stop: &Receiver<()>,
    interval: Duration,
    fault: &WriteFault,
) {
    loop {
        let last = !matches!(stop.recv_timeout(interval), Err(RecvTimeoutError::Timeout));
        let result = paths.save(shared);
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
    fn a_file_that_the_program_cannot_read_moves_to_the_name_with_bad() {
        let other_machine = file_of("other-machine", |_| {});
        let newer = file_of(KEY, |inner| inner[8] = 2);
        let magic = file_of(KEY, |inner| inner[0] = b'X');
        let whole = file_of(KEY, |_| {});
        let cut = &whole[..whole.len() - 4];
        for (name, bytes) in [
            ("machine", other_machine.as_slice()),
            ("version", newer.as_slice()),
            ("magic", magic.as_slice()),
            ("cut", cut),
            ("text", b"no gzip".as_slice()),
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
}
