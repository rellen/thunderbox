//! A test of the rule for a second signal.
//!
//! The rule says that a second signal of the same kind ends the process at
//! once, even when the draw loop never reads its flags. The test needs a process
//! that hangs. It therefore starts a copy of its own binary, and that copy
//! registers the handlers of the program and then sleeps. The copy never reads
//! a flag, as a program that hangs inside its exit does not.

#![cfg(unix)]
#![allow(
    dead_code,
    reason = "The test uses a part of the module of the program."
)]

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

#[path = "../src/stop.rs"]
mod stop;

/// The variable that tells the copy to hang, in place of the test to run.
const HANG: &str = "THUNDERBOX_TEST_HANG_AFTER_REGISTER";

/// The longest time that the test waits for the process to end.
const LIMIT: Duration = Duration::from_secs(10);

/// The copy of the test binary. It registers the handlers, and it then sleeps.
///
/// Run as a test, it returns at once, because the variable is not set.
#[test]
fn the_copy_that_hangs() {
    if std::env::var_os(HANG).is_none() {
        return;
    }
    let _signals = stop::Signals::register().expect("The copy must register the handlers.");
    println!("registered");
    loop {
        thread::sleep(Duration::from_secs(1));
    }
}

/// Waits until the child ends, or until the limit, and returns its code.
fn code_within(child: &mut std::process::Child, limit: Duration) -> Option<Option<i32>> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Some(status) = child
            .try_wait()
            .expect("The test must be able to wait for the copy.")
        {
            return Some(status.code());
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}

#[test]
fn a_second_signal_of_the_same_kind_ends_a_process_that_never_reads_its_flags() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    let mut child = Command::new(std::env::current_exe().expect("The test must find itself."))
        .args([
            "--exact",
            "the_copy_that_hangs",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(HANG, "1")
        .stdout(Stdio::piped())
        .spawn()
        .expect("The test must be able to start the copy.");
    // The copy writes a line when it has registered the handlers.
    let mut lines = BufReader::new(child.stdout.take().expect("The copy must have an output."));
    let mut line = String::new();
    loop {
        line.clear();
        let count = lines
            .read_line(&mut line)
            .expect("The test must read the output.");
        assert_ne!(count, 0, "The copy must write a line before it ends.");
        if line.contains("registered") {
            break;
        }
    }
    let pid = rustix::process::Pid::from_child(&child);
    rustix::process::kill_process(pid, rustix::process::Signal::TERM)
        .expect("The test must be able to send the first signal.");
    assert_eq!(
        code_within(&mut child, Duration::from_secs(1)),
        None,
        "The first signal only sets a flag, so the copy must still run."
    );
    rustix::process::kill_process(pid, rustix::process::Signal::TERM)
        .expect("The test must be able to send the second signal.");
    let ended = code_within(&mut child, LIMIT);
    if ended.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    assert_eq!(
        ended,
        Some(Some(143)),
        "The second signal must end the copy with 128 plus 15."
    );
}
