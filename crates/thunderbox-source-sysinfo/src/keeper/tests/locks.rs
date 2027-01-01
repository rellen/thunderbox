//! The tests of the three locks of the store file.
//!
//! ADR 0219 in `docs/contributor/adr` records the rules.

use super::*;

/// Takes a shared lock on the request file, as a dashboard program that
/// waits for a logger does.
pub fn ask(path: &Path) -> LockFile {
    let file = lock_file(path, ".request").expect("The request file must open.");
    assert!(
        try_lock(&file, FlockOperation::NonBlockingLockShared).expect("The lock must work."),
        "The request lock must be free for a dashboard program."
    );
    LockFile(file)
}

/// Returns `true` when the lock of the store file is free at this moment.
fn lock_is_free(path: &Path) -> bool {
    let file = lock_file(path, ".lock").expect("The lock file must open.");
    // The close of the file lets the lock go.
    try_lock(&file, FlockOperation::NonBlockingLockExclusive).expect("The lock must work.")
}

/// The limit of a wait that must end by itself.
const LONG: Duration = Duration::from_secs(10);

#[test]
fn a_logger_takes_the_locks_of_a_free_file_and_a_second_logger_takes_none() {
    let scratch = Scratch::new("logger-two");
    let path = scratch.file();
    let first = take_for_logger(&path).expect("The folder must be made.");
    assert!(first.is_some(), "A logger must take a free file.");
    assert!(
        take_for_logger(&path)
            .expect("The open must work.")
            .is_none(),
        "A second logger must take no lock while the first holds the file."
    );
    assert!(
        !lock_is_free(&path),
        "The logger must hold the lock of the store file."
    );
    drop(first);
    assert!(
        take_for_logger(&path)
            .expect("The open must work.")
            .is_some(),
        "A logger must take the file after the first one let it go."
    );
}

#[test]
fn a_logger_reads_a_request_only_while_a_dashboard_program_asks() {
    let scratch = Scratch::new("logger-asked");
    let path = scratch.file();
    let (_locks, request) = take_for_logger(&path)
        .expect("The folder must be made.")
        .expect("A logger must take a free file.");
    assert!(!request.asked(), "Nobody asks for a new file.");
    let asks = ask(&path);
    assert!(
        request.asked(),
        "The logger must read the request of a dashboard program."
    );
    drop(asks);
    assert!(
        !request.asked(),
        "The request must end with the lock of the dashboard program."
    );
    drop(ask(&path));
}

#[test]
fn a_logger_takes_no_lock_while_a_dashboard_program_asks() {
    let scratch = Scratch::new("logger-waits");
    let path = scratch.file();
    let asks = ask(&path);
    assert!(
        take_for_logger(&path)
            .expect("The open must work.")
            .is_none(),
        "A logger must leave the file to the dashboard program that asks."
    );
    assert!(
        lock_is_free(&path) && !logger_holds(&path),
        "A logger that takes no file must hold no lock."
    );
    drop(asks);
    assert!(
        take_for_logger(&path)
            .expect("The open must work.")
            .is_some(),
        "A logger must take the file after the request ended."
    );
}

#[test]
fn a_logger_does_not_take_a_lock_that_a_dashboard_program_holds() {
    let scratch = Scratch::new("logger-late");
    let path = scratch.file();
    let dashboard = take_for_dashboard(&path, HOUR)
        .expect("The folder must be made.")
        .expect("A new file must take the lock.");
    assert!(
        take_for_logger(&path)
            .expect("The open must work.")
            .is_none(),
        "A logger must not take the lock of a dashboard program."
    );
    assert!(
        !logger_holds(&path),
        "A logger that takes no file must let the logger lock go."
    );
    drop(dashboard);
}

#[test]
fn a_dashboard_program_sees_the_logger_lock_only_while_a_logger_holds_it() {
    let scratch = Scratch::new("logger-mark");
    let path = scratch.file();
    assert!(
        !logger_holds(&path),
        "A folder that does not exist holds no logger."
    );
    let logger = take_for_logger(&path)
        .expect("The folder must be made.")
        .expect("A logger must take a free file.");
    assert!(logger_holds(&path), "The logger must hold its lock.");
    assert!(
        logger_holds(&path),
        "The test of the lock must not change the lock."
    );
    drop(logger);
    assert!(
        !logger_holds(&path),
        "The drop must let the logger lock go."
    );
}

/// Runs `take_for_dashboard` on a thread, and returns its result.
///
/// # Panics
///
/// Panics when the function does not return within [`LONG`]. A test then
/// fails at once, and it does not wait for the limit of time of the test.
fn dashboard_within(path: &Path, limit: Duration) -> Option<Held> {
    let (send, receive) = mpsc::channel();
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let _ = send.send(take_for_dashboard(&path, limit));
    });
    receive
        .recv_timeout(LONG)
        .expect("The function must return, and it waits for a lock.")
        .expect("The open must work.")
}

/// The limit of one hour shows that the function did not wait.
#[test]
fn a_dashboard_program_does_not_wait_for_a_lock_that_no_logger_holds() {
    let scratch = Scratch::new("no-wait");
    let path = scratch.file();
    let first = take_for_dashboard(&path, HOUR)
        .expect("The folder must be made.")
        .expect("A new file must take the lock.");
    assert!(
        dashboard_within(&path, HOUR).is_none(),
        "A second dashboard program must keep no file."
    );
    assert!(
        !beside(&path, ".logger").exists(),
        "The read of the logger lock must make no file."
    );
    drop(first);
}

#[test]
fn a_dashboard_program_that_takes_a_free_lock_makes_no_other_file() {
    let scratch = Scratch::new("free");
    let path = scratch.file();
    let lock = take_for_dashboard(&path, HOUR)
        .expect("The folder must be made.")
        .expect("A new file must take the lock.");
    for suffix in [".request", ".logger"] {
        assert!(
            !beside(&path, suffix).exists(),
            "A machine with no logger must get no file with {suffix} at the end."
        );
    }
    drop(lock);
}

/// A sleep never ends early, so the test does not depend on a race.
#[test]
fn a_dashboard_program_that_cannot_ask_waits_for_the_whole_limit() {
    let scratch = Scratch::new("cannot-ask");
    let path = scratch.file();
    let first = take_for_dashboard(&path, HOUR)
        .expect("The folder must be made.")
        .expect("A new file must take the lock.");
    // A logger holds the request file in this way while it reads the
    // request.
    let request = lock_file(&path, ".request").expect("The request file must open.");
    assert!(
        try_lock(&request, FlockOperation::NonBlockingLockExclusive).expect("The lock must work.")
    );
    let limit = Duration::from_millis(80);
    let start = Instant::now();
    let second = dashboard_within(&path, limit);
    assert!(second.is_none(), "The first program keeps the lock.");
    assert!(
        start.elapsed() >= limit,
        "Without its request, the program cannot know that no logger takes the lock. \
         It must wait for the whole limit, and it waited {:?}.",
        start.elapsed()
    );
    drop((first, LockFile(request)));
}

#[test]
fn a_dashboard_program_waits_until_the_logger_lets_the_lock_go() {
    let scratch = Scratch::new("handoff");
    let path = scratch.file();
    let (locks, request) = take_for_logger(&path)
        .expect("The folder must be made.")
        .expect("A logger must take a free file.");
    // The thread does what the loop of a logger does: it reads the
    // request, and it then lets the locks go.
    let logger = std::thread::spawn(move || {
        let start = Instant::now();
        while !request.asked() && start.elapsed() < LONG {
            std::thread::sleep(Duration::from_millis(1));
        }
        let asked = request.asked();
        drop(locks);
        asked
    });
    let lock = take_for_dashboard(&path, HOUR).expect("The open must work.");
    let asked = logger.join().expect("The thread must end.");
    assert!(asked, "The dashboard program must ask for the file.");
    assert!(
        lock.is_some(),
        "The dashboard program must take the lock that the logger let go."
    );
    let request = Request(lock_file(&path, ".request").expect("The file must open."));
    assert!(
        !request.asked(),
        "A dashboard program that holds the lock must ask no more."
    );
}

#[test]
fn a_dashboard_program_that_waits_longer_than_the_limit_keeps_no_file() {
    let scratch = Scratch::new("handoff-limit");
    let path = scratch.file();
    let (locks, request) = take_for_logger(&path)
        .expect("The folder must be made.")
        .expect("A logger must take a free file.");
    let lock = dashboard_within(&path, Duration::from_millis(60));
    assert!(
        lock.is_none(),
        "A logger that keeps the lock must leave the dashboard program with no file."
    );
    assert!(
        !request.asked(),
        "A dashboard program that stops the wait must ask no more."
    );
    drop(locks);
}

#[test]
fn the_drop_of_a_logger_lets_the_lock_of_the_store_file_go_before_the_logger_lock() {
    let scratch = Scratch::new("order");
    let path = scratch.file();
    let (mut locks, _request) = take_for_logger(&path)
        .expect("The folder must be made.")
        .expect("A logger must take a free file.");
    let seen = Arc::new(Mutex::new(None));
    let (note, place) = (Arc::clone(&seen), path.clone());
    locks.0.between = Some(Box::new(move || {
        *note.lock().unwrap() = Some((lock_is_free(&place), logger_holds(&place)));
    }));
    drop(locks);
    assert_eq!(
        *seen.lock().unwrap(),
        Some((true, true)),
        "Between the two steps, the lock of the store file must be free, and the \
         logger lock must be taken."
    );
    assert!(!logger_holds(&path), "The drop must let both locks go.");
}

#[test]
fn a_dashboard_program_reads_the_file_that_the_logger_wrote_for_it() {
    let scratch = Scratch::new("handoff-file");
    let path = scratch.file();
    let now = now_ms();
    let recorded = shared_with(&[now - 2_000, now - 1_000]);
    let (locks, request) = take_for_logger(&path)
        .expect("The folder must be made.")
        .expect("A logger must take a free file.");
    let (opened, keeper) =
        open_for_logger(&recorded, &path, KEY, HOUR, SharedReport::default(), locks);
    assert_eq!(
        opened,
        StoreFileState::Kept {
            restored: 0,
            moved: None,
            days: Vec::new(),
        }
    );
    assert!(
        day_files_of(&path).is_empty(),
        "The logger wrote no file before the request."
    );
    let logger = std::thread::spawn(move || {
        let start = Instant::now();
        while !request.asked() && start.elapsed() < LONG {
            std::thread::sleep(Duration::from_millis(1));
        }
        // The drop writes the file, and it then lets the locks go.
        drop(keeper);
    });
    let dashboard = Arc::new(Shared::new(History::new()));
    let (opened, keeper) = open(&dashboard, &path, KEY, HOUR, SharedReport::default());
    logger.join().expect("The thread must end.");
    assert_eq!(
        opened,
        StoreFileState::Kept {
            restored: 2,
            moved: None,
            days: Vec::new(),
        },
        "The dashboard program must read the samples that the logger saved for it."
    );
    drop(keeper);
}
