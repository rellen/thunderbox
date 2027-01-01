//! Tests that run the program itself.
//!
//! These tests check what a person, or another program, sees on the output.
//! Each test starts the program through `run_with_limit` or through `Screen`.
//! Each of the two ways stops the program within `LIMIT`, so a fault of the
//! program cannot hold the test for ever.

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use rustix::fs::{Mode, OFlags};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};

/// The longest time that a test lets the program run.
const LIMIT: Duration = Duration::from_secs(30);

/// The keys that stop the program. The key `q` opens the dialog that asks the
/// person to confirm, and the key `y` confirms. ADR 0156 in
/// `docs/contributor/adr` records the rule.
const QUIT_KEYS: &[u8] = b"qy";

/// The question of the dialog, as `crates/thunderbox/src/dialog.rs` writes it.
const QUESTION: &str = "Do you want to quit thunderbox?";

/// The longest time that a test waits for the frame of one key. The program
/// draws the frame of a key in about 100 milliseconds. Another program can
/// load the machine, so the limit is wide.
const KEY_WAIT: Duration = Duration::from_secs(10);

/// Returns the program thunderbox that cargo built for this test.
///
/// The command reads no input. The program starts in a new session, and that
/// session holds no terminal of its own. `Screen::launch` can then give the
/// session a pseudo-terminal of the test.
fn program() -> Command {
    with_test_settings(Command::new(env!("CARGO_BIN_EXE_thunderbox")))
}

/// Returns the program floc that cargo built for this test, with the settings
/// of [`program`].
///
/// floc reads the same variables as thunderbox, so the same settings keep
/// the store file out of the home folder. ADR 0203 in `docs/contributor/adr`
/// records the rule.
fn floc() -> Command {
    with_test_settings(Command::new(env!("CARGO_BIN_EXE_floc")))
}

/// Gives a command of a program of this package the settings of each test.
fn with_test_settings(mut command: Command) -> Command {
    command.stdin(Stdio::null());
    // No test may write the store file into the home folder of the person who
    // runs the tests. The variable THUNDERBOX_NO_STORE turns the file off. The
    // home folder of the child is a folder under the temporary folder. A fault
    // of that rule therefore writes nothing into the real home folder. A
    // test of the store file sets its own variables after this function.
    // ADR 0185 in `docs/contributor/adr` records the rule.
    command
        .env("THUNDERBOX_NO_STORE", "1")
        .env(
            "HOME",
            std::env::temp_dir().join("thunderbox-cli-test-home"),
        )
        .env_remove("XDG_STATE_HOME")
        .env_remove("THUNDERBOX_STORE_FILE")
        .env_remove("THUNDERBOX_STATE_DIR");
    // The child then holds no terminal of its own. A fault of the program
    // therefore cannot put the terminal of the person who runs the tests in
    // raw mode.
    //
    // SAFETY: The function `setsid` is safe to call after a fork. The closure
    // allocates no memory.
    unsafe {
        command.pre_exec(|| {
            rustix::process::setsid()?;
            Ok(())
        });
    }
    command
}

/// Returns the path of the dashboard that reads the data source testdata.
fn dashboard() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../dashboards/rows.toml")
}

/// Reads a stream to its end in a thread of its own, and returns the thread.
///
/// The thread returns an empty vector when the stream is not there.
fn read_to_end<R: Read + Send + 'static>(stream: Option<R>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            let _ = stream.read_to_end(&mut bytes);
        }
        bytes
    })
}

/// Runs the command, and returns what the program wrote.
///
/// The function reads each piped stream in a thread of its own. It stops the
/// program when the program runs longer than `LIMIT`, and it then panics.
///
/// # Panics
///
/// Panics when the program does not start, or when the program runs longer
/// than `LIMIT`.
fn run_with_limit(mut command: Command) -> Output {
    let mut child = command
        .spawn()
        .expect("The test must be able to run the program.");
    // A command holds the descriptors of its streams until the test drops it.
    // An open copy of the slave keeps the master of a pseudo-terminal from its
    // end, and the reader of the master then waits for ever.
    drop(command);

    let stdout = read_to_end(child.stdout.take());
    let stderr = read_to_end(child.stderr.take());

    let start = Instant::now();
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .expect("The test must be able to ask for the state of the program.")
        {
            break status;
        }
        if start.elapsed() >= LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "The program ran longer than {} seconds, so the test stopped it.",
                LIMIT.as_secs()
            );
        }
        thread::sleep(Duration::from_millis(20));
    };
    Output {
        status,
        stdout: stdout.join().expect("The reader of the output must end."),
        stderr: stderr.join().expect("The reader of the errors must end."),
    }
}

#[test]
fn a_dashboard_that_is_not_there_writes_nothing_to_the_output() {
    let mut command = program();
    command
        .arg("/no/such/dashboard.toml")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    assert!(!out.status.success(), "The program must report the fault.");
    assert!(
        out.stdout.is_empty(),
        "The program must send no control sequence to a program that reads its \
         output. It sent {:?}.",
        String::from_utf8_lossy(&out.stdout)
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("dashboard.toml"),
        "The message must name the file. {message}"
    );
}

#[test]
fn a_dashboard_that_holds_a_fault_writes_nothing_to_the_output() {
    let directory = std::env::temp_dir().join("thunderbox-cli-test");
    std::fs::create_dir_all(&directory).expect("The test must be able to make a directory.");
    let path = directory.join("broken.toml");
    std::fs::write(&path, "title = \"\"\n").expect("The test must be able to write a file.");

    let mut command = program();
    command
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    assert!(!out.status.success(), "The program must report the fault.");
    assert!(
        out.stdout.is_empty(),
        "The program must send no control sequence. It sent {:?}.",
        String::from_utf8_lossy(&out.stdout)
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_help_option_writes_the_text_to_the_output() {
    let mut command = program();
    command
        .arg("--help")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Usage"), "The text is wrong. {text}");
    assert!(
        !text.contains('\u{1b}'),
        "The text must hold no control sequence."
    );
}

#[test]
fn the_version_option_writes_the_version_to_the_output() {
    let mut command = program();
    command
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("thunderbox "), "The text is wrong. {text}");
}

/// Checks that the program refuses to draw when no stream is a terminal.
#[test]
fn the_program_returns_1_when_no_stream_is_a_terminal() {
    let mut command = program();
    command
        .arg(dashboard())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    assert_eq!(
        out.status.code(),
        Some(1),
        "The program must return the code 1."
    );
    assert!(
        out.stdout.is_empty(),
        "The program must write nothing to the output. It wrote {:?}.",
        String::from_utf8_lossy(&out.stdout)
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("only on a terminal"),
        "The message must state the reason. {message}"
    );
}

/// Checks that the program refuses to draw into a file when the input is a
/// terminal.
///
/// This test exists because the test with no terminal is not enough. A program
/// that checks the input alone, or the error output alone, passes that test.
/// Here the input and the error output are a terminal, and the output is a
/// file. Only a check of the output passes this test. A program with a wrong
/// check puts the terminal in raw mode, draws into the file, and waits for a
/// key.
#[test]
fn the_program_returns_1_when_the_output_is_a_file_and_the_input_is_a_terminal() {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)
        .expect("The test must be able to open a pseudo-terminal.");
    grantpt(&master).expect("The test must be able to grant the slave.");
    unlockpt(&master).expect("The test must be able to unlock the slave.");
    let name = ptsname(&master, Vec::new()).expect("The test must be able to name the slave.");
    // The flag `CLOEXEC` closes this copy of the slave in each other program
    // that starts. Another test can start a program at the same moment, and
    // that program would otherwise hold the slave open. The master would then
    // reach no end within the limit below. The program of this test still gets
    // the slave, because its standard streams are new copies.
    let slave = rustix::fs::open(
        name.as_c_str(),
        OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .expect("The test must be able to open the slave.");
    let slave_for_errors = slave
        .try_clone()
        .expect("The test must be able to copy the slave.");

    let path = std::env::temp_dir().join(format!(
        "thunderbox-cli-test-output-{}.txt",
        std::process::id()
    ));
    let file = std::fs::File::create(&path).expect("The test must be able to make a file.");

    let mut command = program();
    command
        .arg(dashboard())
        .stdin(Stdio::from(slave))
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(slave_for_errors));

    // The thread reads the master until the master reaches its end. The
    // function `run_with_limit` drops every copy of the slave in this process.
    let (sender, receiver) = mpsc::channel();
    let mut master = std::fs::File::from(master);
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 1024];
        loop {
            match master.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => bytes.extend_from_slice(&buffer[..count]),
            }
        }
        let _ = sender.send(bytes);
    });

    let out = run_with_limit(command);
    let terminal = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("The master of the pseudo-terminal must reach its end.");
    let written = std::fs::metadata(&path).map(|data| data.len());
    let _ = std::fs::remove_file(&path);

    assert_eq!(
        out.status.code(),
        Some(1),
        "The program must return the code 1."
    );
    assert_eq!(
        written.expect("The test must be able to read the file."),
        0,
        "The program must write nothing to the file."
    );
    let message = String::from_utf8_lossy(&terminal);
    assert!(
        message.contains("only on a terminal"),
        "The message must state the reason. {message:?}"
    );
}

/// Runs the program with the arguments, pipes both output streams, and returns
/// what the program wrote.
fn run_with_arguments<I, S>(arguments: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut command = program();
    command
        .args(arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    run_with_limit(command)
}

/// Checks that an option that the program does not know returns the code 1.
///
/// The message must name the option, and it must name `thunderbox --help`.
#[test]
fn an_unknown_option_returns_1_and_names_the_option() {
    let out = run_with_arguments(["--colour"]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "The program must return the code 1."
    );
    assert!(
        out.stdout.is_empty(),
        "The program must write nothing to the output. It wrote {:?}.",
        String::from_utf8_lossy(&out.stdout)
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("--colour"),
        "The message must name the option. {message}"
    );
    assert!(
        message.contains("thunderbox --help"),
        "The message must name the option --help. {message}"
    );
}

/// Checks that the two dashes end the options.
///
/// The program then reads the next argument as a file name. It loads the
/// dashboard, and it stops at the check of the terminal.
#[test]
fn a_file_name_after_two_dashes_reaches_the_program() {
    let out = run_with_arguments(["--", dashboard()]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "The program must return the code 1."
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("only on a terminal"),
        "The program must load the dashboard and then check the terminal. {message}"
    );
    assert!(
        !message.contains("cannot read --"),
        "The program must not read the two dashes as a file name. {message}"
    );
}

/// Checks that a second file name returns the code 1.
///
/// The message must name the second file.
#[test]
fn a_second_file_returns_1_and_names_that_file() {
    let out = run_with_arguments(["/no/a.toml", "/no/b.toml"]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "The program must return the code 1."
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("/no/b.toml"),
        "The message must name the second file. {message}"
    );
}

/// Checks that a file name that is not text reaches the file system.
///
/// The program must not panic. It tries to read the file, and it returns an
/// error because the file is not there.
#[cfg(unix)]
#[test]
fn a_name_that_is_not_text_reaches_the_file_system() {
    use std::os::unix::ffi::OsStringExt;

    let name = std::ffi::OsString::from_vec(b"/no/bad\xFF.toml".to_vec());
    let out = run_with_arguments([name]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "The program must return the code 1, and not the code of a panic."
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("cannot read"),
        "The program must try to read the file. {message}"
    );
    assert!(
        !message.contains("panicked"),
        "The program must not panic. {message}"
    );
}

/// Checks that a write fault of the version text returns the code 1.
///
/// The device `/dev/full` fails each write with the error that the disk is
/// full.
#[cfg(target_os = "linux")]
#[test]
fn the_version_to_a_full_device_returns_1() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("The test must be able to open the full device.");
    let mut command = program();
    command
        .arg("--version")
        .stdout(Stdio::from(full))
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    assert_eq!(
        out.status.code(),
        Some(1),
        "The program must return the code 1."
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("cannot write"),
        "The message must state the fault. {message}"
    );
    assert!(
        !message.contains("panicked"),
        "The program must not panic. {message}"
    );
}

/// Checks that a closed pipe is not a fault.
///
/// The test closes the read end of the pipe before the program starts. A
/// program that treats the closed pipe as a fault returns the code 1.
#[test]
fn the_help_into_a_closed_pipe_returns_0() {
    let (reader, writer) = std::io::pipe().expect("The test must be able to make a pipe.");
    drop(reader);
    let mut command = program();
    command
        .arg("--help")
        .stdout(Stdio::from(writer))
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    assert_eq!(
        out.status.code(),
        Some(0),
        "The program must return the code 0."
    );
    assert!(
        out.stderr.is_empty(),
        "The program must write no error. It wrote {:?}.",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Runs the program on a dashboard file that holds `text`, and returns what
/// the program wrote.
///
/// The `name` parameter names the file. Each test uses its own name, so two
/// tests that run together never share a file.
fn run_on_dashboard(name: &str, text: &str) -> std::process::Output {
    let directory = std::env::temp_dir().join("thunderbox-cli-test");
    std::fs::create_dir_all(&directory).expect("The test must be able to make a directory.");
    let path = directory.join(name);
    std::fs::write(&path, text).expect("The test must be able to write a file.");
    let out = program()
        .arg(&path)
        .output()
        .expect("The test must be able to run the program.");
    let _ = std::fs::remove_file(&path);
    out
}

/// Checks that the program refused a dashboard with a message, and that it did
/// not panic. Returns the message.
///
/// The code 101 is the code that Rust gives to a panic.
fn refused_with_a_message(out: &std::process::Output) -> String {
    let message = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        !out.status.success(),
        "The program must report the fault. {message}"
    );
    assert_ne!(
        out.status.code(),
        Some(101),
        "The program panicked. {message}"
    );
    assert!(
        out.stdout.is_empty(),
        "The program must send no control sequence. It sent {:?}.",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        !message.contains("panicked"),
        "The message is the text of a panic. {message}"
    );
    message
}

#[test]
fn a_refresh_duration_that_does_not_fit_gets_an_error_and_no_panic() {
    let out = run_on_dashboard(
        "refresh-too-large.toml",
        "title = \"x\"\nrefresh = \"20000000000w\"\n",
    );
    let message = refused_with_a_message(&out);
    assert!(
        message.contains("20000000000w"),
        "The message must name the text. {message}"
    );
}

#[test]
fn a_start_that_does_not_fit_gets_an_error_and_no_panic() {
    let out = run_on_dashboard(
        "from-too-large.toml",
        "title = \"x\"\n[time]\nfrom = \"now-20000000000w\"\nto = \"now\"\n",
    );
    let message = refused_with_a_message(&out);
    assert!(
        message.contains("20000000000w"),
        "The message must name the text. {message}"
    );
}

#[test]
fn a_range_that_is_too_wide_gets_an_error_that_names_the_limit() {
    let out = run_on_dashboard(
        "range-too-wide.toml",
        "title = \"x\"\n[time]\nfrom = \"now-3651d\"\nto = \"now\"\n",
    );
    let message = refused_with_a_message(&out);
    assert!(
        message.contains("3650 days"),
        "The message must name the limit. {message}"
    );
}

/// The bytes that the backend of ratatui writes at the end of each draw.
///
/// A frame that wrote no cell holds this sequence, a hidden cursor, and the two
/// sequences of a synchronized update, and nothing else. The test therefore
/// counts a frame with this sequence, also when the frame changed no cell.
///
/// `scripts/measure.py` holds the same bytes in its own constant of the same
/// name. The test `the_two_copies_of_the_end_of_a_frame_hold_the_same_bytes` in
/// `crates/xtask/src/end_of_frame.rs` reads both copies, and it returns an
/// error when they differ. Keep the form of the line below: the bytes stand
/// between two double quotes, as printable characters and escapes of the form
/// `\xNN`.
const END_OF_FRAME: &[u8] = b"\x1b[39m\x1b[49m\x1b[59m\x1b[0m";

/// The sequence that starts a synchronized update of the terminal.
const START_OF_UPDATE: &[u8] = b"\x1b[?2026h";

/// The sequence that ends a synchronized update of the terminal.
const END_OF_UPDATE: &[u8] = b"\x1b[?2026l";

/// Returns the positions where `needle` starts inside `haystack`.
fn positions(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    haystack
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(position, _)| position)
        .collect()
}

/// Checks that each end of a frame lies inside a synchronized update, and
/// returns the number of starts and the number of ends.
///
/// # Panics
///
/// Panics when a start follows a start, when an end follows an end, or when an
/// end of a frame lies outside an update.
fn check_updates(bytes: &[u8]) -> (usize, usize) {
    #[derive(PartialEq)]
    enum Mark {
        Start,
        End,
        Frame,
    }
    let mut marks: Vec<(usize, Mark)> = Vec::new();
    marks.extend(
        positions(bytes, START_OF_UPDATE)
            .into_iter()
            .map(|p| (p, Mark::Start)),
    );
    marks.extend(
        positions(bytes, END_OF_UPDATE)
            .into_iter()
            .map(|p| (p, Mark::End)),
    );
    marks.extend(
        positions(bytes, END_OF_FRAME)
            .into_iter()
            .map(|p| (p, Mark::Frame)),
    );
    marks.sort_by_key(|(position, _)| *position);
    let mut open = false;
    let (mut starts, mut ends) = (0, 0);
    for (position, mark) in marks {
        match mark {
            Mark::Start => {
                assert!(!open, "A start at byte {position} follows a start.");
                open = true;
                starts += 1;
            }
            Mark::End => {
                assert!(open, "An end at byte {position} follows an end.");
                open = false;
                ends += 1;
            }
            Mark::Frame => assert!(
                open,
                "The end of a frame at byte {position} lies outside an update."
            ),
        }
    }
    (starts, ends)
}

/// A dashboard that never refreshes, so no new answer changes its screen.
///
/// The status row reports the age of the numbers after `OLD_NUMBERS`, which is
/// 5 seconds, so the screen then changes once each second with no key. A test
/// that uses this dashboard must end before the program has run for 5 seconds.
const QUIET_DASHBOARD: &str = r#"
title = "quiet"

[source.test]
kind = "testdata"

[[panel]]
title = "ramp"
kind = "stat"
grid = { x = 0, y = 0, w = 12, h = 4 }
[[panel.target]]
source = "test"
expr = "ramp"

[[panel]]
title = "sine"
kind = "stat"
grid = { x = 12, y = 0, w = 12, h = 4 }
[[panel.target]]
source = "test"
expr = "sine"
"#;

/// States whether a new size of the pseudo-terminal sends the signal
/// `SIGWINCH` to the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signal {
    /// The pseudo-terminal is the terminal of the session of the program, so
    /// the kernel sends the signal.
    Sent,
    /// The session of the program holds no terminal, so no signal arrives.
    NotSent,
}

/// A program that runs in a pseudo-terminal, and the bytes that it wrote.
struct Screen {
    child: std::process::Child,
    master: std::fs::File,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Screen {
    /// Starts the program on the dashboard file, in a pseudo-terminal of the
    /// size that the arguments give.
    ///
    /// # Panics
    ///
    /// Panics when the test cannot open the pseudo-terminal or run the program.
    fn start(dashboard: &std::path::Path, columns: u16, rows: u16) -> Self {
        Self::start_with(dashboard, columns, rows, &[])
    }

    /// Starts the program as [`Screen::start`] does, with these variables in
    /// the environment of the program.
    ///
    /// A test of the local time sets the variable `TZ` here. The program then
    /// reads a zone that the test invents, and it does not read the zone of
    /// the machine that runs the test.
    ///
    /// # Panics
    ///
    /// Panics when the test cannot open the pseudo-terminal or run the program.
    fn start_with(
        dashboard: &std::path::Path,
        columns: u16,
        rows: u16,
        variables: &[(&str, &str)],
    ) -> Self {
        Self::launch(dashboard, columns, rows, variables, Signal::Sent)
    }

    /// Starts the program as [`Screen::start`] does, in a pseudo-terminal that
    /// sends no signal `SIGWINCH`.
    ///
    /// # Panics
    ///
    /// Panics when the test cannot open the pseudo-terminal or run the program.
    fn start_with_no_signal(dashboard: &std::path::Path, columns: u16, rows: u16) -> Self {
        Self::launch(dashboard, columns, rows, &[], Signal::NotSent)
    }

    /// Starts the program in a pseudo-terminal. The argument `signal` states
    /// whether a new size of the pseudo-terminal sends the signal `SIGWINCH`
    /// to the program.
    ///
    /// # Panics
    ///
    /// Panics when the test cannot open the pseudo-terminal or run the program.
    fn launch(
        dashboard: &std::path::Path,
        columns: u16,
        rows: u16,
        variables: &[(&str, &str)],
        signal: Signal,
    ) -> Self {
        let mut command = program();
        command.arg(dashboard).envs(variables.iter().copied());
        Self::launch_command(command, columns, rows, signal)
    }

    /// Starts a program with no file, in a pseudo-terminal of the size that
    /// the arguments give.
    ///
    /// The command is [`program`] or [`floc`], with the variables of the test.
    /// The program then shows the dashboard inside it.
    ///
    /// # Panics
    ///
    /// Panics when the test cannot open the pseudo-terminal or run the program.
    fn start_command(command: Command, columns: u16, rows: u16) -> Self {
        Self::launch_command(command, columns, rows, Signal::Sent)
    }

    /// Starts the command in a pseudo-terminal, as [`Screen::launch`] does.
    ///
    /// # Panics
    ///
    /// Panics when the test cannot open the pseudo-terminal or run the program.
    fn launch_command(mut command: Command, columns: u16, rows: u16, signal: Signal) -> Self {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)
            .expect("The test must be able to open a pseudo-terminal.");
        grantpt(&master).expect("The test must be able to grant the slave.");
        unlockpt(&master).expect("The test must be able to unlock the slave.");
        let name = ptsname(&master, Vec::new()).expect("The test must be able to name the slave.");
        let slave = rustix::fs::open(
            name.as_c_str(),
            OFlags::RDWR | OFlags::NOCTTY,
            Mode::empty(),
        )
        .expect("The test must be able to open the slave.");
        // The test sets the size before the program starts. The program reads
        // the size one time at its start, and the signal SIGWINCH gives it
        // each later size.
        set_size(&slave, columns, rows);
        let for_output = slave
            .try_clone()
            .expect("The test must be able to copy the slave.");
        let for_errors = slave
            .try_clone()
            .expect("The test must be able to copy the slave.");

        command
            .stdin(Stdio::from(slave))
            .stdout(Stdio::from(for_output))
            .stderr(Stdio::from(for_errors));
        if signal == Signal::Sent {
            // The kernel sends SIGWINCH to the session of a terminal when the
            // size of that terminal changes. The pseudo-terminal therefore
            // becomes the terminal of the new session of the program. A shell
            // gives its own terminal to a program that a person starts in the
            // same way. ADR 0196 in `docs/contributor/adr` records the rule.
            //
            // SAFETY: The call `ioctl` is safe to call after a fork. The
            // closure allocates no memory. The command sets the input to the
            // slave before it runs this closure, so the descriptor 0 is open.
            unsafe {
                command.pre_exec(|| {
                    rustix::process::ioctl_tiocsctty(std::os::fd::BorrowedFd::borrow_raw(0))?;
                    Ok(())
                });
            }
        }
        let child = command
            .spawn()
            .expect("The test must be able to run the program.");
        // The command holds the descriptors of the slave until the test drops
        // it. An open copy of the slave keeps the master from its end.
        drop(command);

        let master = std::fs::File::from(master);
        let written = Arc::new(Mutex::new(Vec::new()));
        let mut reader = master
            .try_clone()
            .expect("The test must be able to copy the master.");
        let sink = Arc::clone(&written);
        thread::spawn(move || {
            let mut buffer = [0_u8; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => sink
                        .lock()
                        .expect("The reader must be able to lock the output.")
                        .extend_from_slice(&buffer[..count]),
                }
            }
        });
        Self {
            child,
            master,
            written,
        }
    }

    /// Returns the number of frames that the program has drawn so far.
    fn frames(&self) -> usize {
        let written = self
            .written
            .lock()
            .expect("The test must be able to lock the output.");
        written
            .windows(END_OF_FRAME.len())
            .filter(|window| *window == END_OF_FRAME)
            .count()
    }

    /// Returns a copy of the bytes that the program wrote so far.
    fn bytes(&self) -> Vec<u8> {
        self.written
            .lock()
            .expect("The test must be able to lock the output.")
            .clone()
    }

    /// Sends the keys of [`QUIT_KEYS`], waits until the program ends, and
    /// returns every byte that it wrote.
    ///
    /// One write sends the key `q` and the key `y` together. The program then
    /// reads both keys in one wake, and it stops before it draws the dialog. A
    /// test that counts the frames therefore counts no frame of the dialog.
    ///
    /// # Panics
    ///
    /// Panics when the program does not end, or when it ends with an error.
    fn stop(&mut self) -> Vec<u8> {
        self.type_bytes(QUIT_KEYS);
        let start = Instant::now();
        loop {
            if let Some(status) = self
                .child
                .try_wait()
                .expect("The test must be able to wait for the program.")
            {
                assert!(status.success(), "The program must end without an error.");
                break;
            }
            assert!(
                start.elapsed() < LIMIT,
                "The program must stop after q and y."
            );
            thread::sleep(Duration::from_millis(20));
        }
        // The reader thread may still hold the last bytes of the pipe.
        thread::sleep(Duration::from_millis(300));
        self.bytes()
    }

    /// Sends bytes to the program, as a keyboard does.
    fn type_bytes(&mut self, bytes: &[u8]) {
        self.master
            .write_all(bytes)
            .expect("The test must be able to write to the master.");
    }

    /// Waits until the program has drawn more than `before` frames, and returns
    /// `true` when that happens within `limit`.
    fn draws_more_than(&self, before: usize, limit: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            if self.frames() > before {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        self.frames() > before
    }

    /// Waits until the clock of the title bar draws a frame, and returns the
    /// number of frames at that moment.
    ///
    /// The title bar shows the time now, so every dashboard draws one frame
    /// each second. The next frame of the clock then comes about one second
    /// later. A test that sends a key right after this call can therefore read
    /// each frame that follows within 700 milliseconds as the frame of the
    /// key.
    ///
    /// # Panics
    ///
    /// Panics when the program draws no frame for the clock.
    fn after_a_tick(&self) -> usize {
        let settled = self.frames_after_start(Duration::from_millis(500));
        assert!(
            self.draws_more_than(settled, Duration::from_millis(2500)),
            "The clock must draw a frame each second."
        );
        self.frames()
    }

    /// Returns the text of the screen, one string for each row.
    ///
    /// The function reads the bytes that the program wrote, and it follows
    /// the cursor moves of the draw. It holds no emulator. It ignores every
    /// other control sequence, and it counts each character as one cell.
    fn rows(&self, columns: usize, rows: usize) -> Vec<String> {
        let bytes = self.bytes();
        let text = String::from_utf8_lossy(&bytes);
        let mut grid = vec![vec![' '; columns]; rows];
        let (mut row, mut column) = (0_usize, 0_usize);
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\x1b' {
                if row < rows && column < columns {
                    grid[row][column] = c;
                }
                column += 1;
                continue;
            }
            if chars.next_if_eq(&'[').is_none() {
                chars.next();
                continue;
            }
            let mut parameters = String::new();
            let mut last = ' ';
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    last = next;
                    break;
                }
                parameters.push(next);
            }
            match last {
                'H' => {
                    let mut numbers = parameters
                        .split(';')
                        .map(|part| part.parse::<usize>().unwrap_or(1).max(1));
                    row = numbers.next().unwrap_or(1) - 1;
                    column = numbers.next().unwrap_or(1) - 1;
                }
                'J' if parameters == "2" => grid.iter_mut().for_each(|r| r.fill(' ')),
                _ => {}
            }
        }
        grid.into_iter().map(|r| r.into_iter().collect()).collect()
    }

    /// Waits until the program has drawn its first frames and then drawn
    /// nothing for `quiet`, and returns the number of frames.
    ///
    /// # Panics
    ///
    /// Panics when the program draws nothing, or when it never stops for `quiet`
    /// without a new frame.
    fn frames_after_start(&self, quiet: Duration) -> usize {
        let start = Instant::now();
        let mut count = 0;
        let mut since = Instant::now();
        while start.elapsed() < LIMIT {
            let now = self.frames();
            if now != count {
                count = now;
                since = Instant::now();
            } else if count > 0 && since.elapsed() >= quiet {
                return count;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("The program drew {count} frames and never stood still for {quiet:?}.");
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Sets the size of a pseudo-terminal.
fn set_size(terminal: impl std::os::fd::AsFd, columns: u16, rows: u16) {
    tcsetwinsize(
        terminal,
        Winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        },
    )
    .expect("The test must be able to set the size.");
}

/// Writes the text of a dashboard to a file that only this test uses, and
/// returns the path.
fn write_dashboard(name: &str, text: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join("thunderbox-cli-test");
    std::fs::create_dir_all(&directory).expect("The test must be able to make a directory.");
    let path = directory.join(name);
    std::fs::write(&path, text).expect("The test must be able to write a file.");
    path
}

/// A dashboard that refreshes each second changes its numbers once each
/// second, and the time now of the title bar changes once each second. The
/// program draws a frame only when the screen can change. ADR 0094 records
/// that rule. A program that draws a frame on each wake draws about ten frames
/// each second, and it fails this test.
///
/// The limit below is three frames each second, and a margin of two. On a
/// quick machine the program draws about one frame each second, because
/// ADR 0136 puts the new second and the new numbers into one frame. ADR 0136
/// records that count as a measurement. A slow machine can answer after the
/// hold of 100 milliseconds. The snapshot that reports the set of queries and
/// the answer can then each cost a frame, and the time now costs one more. The
/// limit allows that case, so the test does not fail on a slow machine. The
/// test `the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame`
/// holds the rule of ADR 0136.
///
/// The key `Tab` at the end must draw a frame of its own, before the frame of
/// the next second. The limit of 400 milliseconds is about 23 times the
/// longest delay of a key that ADR 0094 measured.
#[test]
fn an_idle_dashboard_that_refreshes_each_second_draws_no_more_than_three_frames_each_second_and_one_more_for_a_key()
 {
    let mut screen = Screen::start(std::path::Path::new(dashboard_variables()), 110, 32);
    thread::sleep(Duration::from_secs(1));
    let before = screen.frames();
    let seconds = 5;
    thread::sleep(Duration::from_secs(seconds));
    let frames = screen.frames() - before;
    let limit = usize::try_from(3 * seconds + 2).expect("The limit must fit the number type.");
    assert!(
        frames >= 3,
        "The dashboard refreshes each second, so the screen must change. The \
         program drew {frames} frames in {seconds} seconds."
    );
    assert!(
        frames <= limit,
        "The program drew {frames} frames in {seconds} seconds. The limit is {limit}."
    );
    // The test waits for the frame of the next second, and then for 500
    // milliseconds. The key therefore arrives between two whole seconds.
    let ticked = screen.frames();
    assert!(
        screen.draws_more_than(ticked, Duration::from_millis(2500)),
        "The program must draw a frame each second."
    );
    thread::sleep(Duration::from_millis(500));
    let settled = screen.frames();
    screen.type_bytes(b"\t");
    assert!(
        screen.draws_more_than(settled, Duration::from_millis(400)),
        "The key Tab moves the selection, so the program must draw a frame at once."
    );
    screen.stop();
}

/// Returns the rows that each cursor move of `frame` names. A row counts from
/// 1, as the cursor moves of a terminal count it.
///
/// A cursor move is the sequence `ESC [ row ; column H`. The backend of
/// ratatui moves the cursor before each run of cells that it writes, so the
/// result holds each row that the frame writes.
fn rows_of_frame(frame: &[u8]) -> std::collections::BTreeSet<usize> {
    let mut rows = std::collections::BTreeSet::new();
    for start in positions(frame, b"\x1b[") {
        let rest = &frame[start + 2..];
        let row_digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        let after = &rest[row_digits..];
        let column_digits = after
            .iter()
            .skip(1)
            .take_while(|b| b.is_ascii_digit())
            .count();
        let is_move = row_digits > 0
            && after.first() == Some(&b';')
            && column_digits > 0
            && after.get(1 + column_digits) == Some(&b'H');
        if is_move {
            let row = std::str::from_utf8(&rest[..row_digits])
                .expect("Digits are text.")
                .parse::<usize>()
                .expect("The digits must fit the number type.");
            rows.insert(row);
        }
    }
    rows
}

/// Returns the rows that each whole frame of `bytes` writes, one set for each
/// frame.
///
/// The function splits `bytes` at each end of a frame. It drops the part
/// before the first end, because that frame can start before `bytes` starts.
/// It drops the part after the last end, because that frame has not ended.
fn rows_of_each_frame(bytes: &[u8]) -> Vec<std::collections::BTreeSet<usize>> {
    positions(bytes, END_OF_FRAME)
        .windows(2)
        .map(|pair| rows_of_frame(&bytes[pair[0] + END_OF_FRAME.len()..pair[1]]))
        .collect()
}

/// A refresh of one second starts on the whole second, and the time now of
/// the title bar changes at the same moment. The program holds the frame of
/// the new second until the answer arrives. The new second and the new
/// numbers therefore reach the screen in one frame. ADR 0136 in
/// `docs/contributor/adr` records the rule.
///
/// The test reads the rows that each frame writes. Row 1 holds the title bar,
/// and the rows between the first row and the last row hold the panels. About
/// six frames change the title bar in the six seconds of the test. The test
/// asks that two of them also change a panel. A slow machine can therefore let
/// four answers come after the hold of 100 milliseconds, and it still passes.
///
/// The test reads no time of a frame. ADR 0136 records the time from the whole
/// second to the frame as a measurement, because a slow machine changes that
/// time.
#[test]
fn the_new_second_and_the_new_numbers_reach_the_screen_in_one_frame() {
    let rows = 32;
    let screen = Screen::start(std::path::Path::new(dashboard_variables()), 110, rows);
    // The first frames belong to the start of the program.
    thread::sleep(Duration::from_millis(1500));
    let from = screen.bytes().len();
    thread::sleep(Duration::from_secs(6));
    let frames = rows_of_each_frame(&screen.bytes()[from..]);
    let panels = 2..usize::from(rows);
    let clock: Vec<_> = frames
        .iter()
        .filter(|written| written.contains(&1))
        .collect();
    let both = clock
        .iter()
        .filter(|written| written.iter().any(|row| panels.contains(row)))
        .count();
    assert!(
        clock.len() >= 3,
        "The time now changes each second, so at least three frames must change the title \
         bar. The program drew {} such frames in 6 seconds.",
        clock.len()
    );
    assert!(
        both >= 2,
        "{both} of the {} frames that changed the title bar also changed a panel. The \
         limit is 2.",
        clock.len()
    );
}

/// Returns the path of the dashboard that refreshes each second and declares
/// a variable.
fn dashboard_variables() -> &'static str {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../dashboards/variables.toml"
    )
}

/// A dashboard that never refreshes still draws the clock of the title bar. It
/// draws one frame each second, and a wake between two seconds draws nothing.
#[test]
fn a_dashboard_that_never_refreshes_draws_one_frame_each_second_while_nobody_acts() {
    let path = write_dashboard("quiet-idle.toml", QUIET_DASHBOARD);
    let screen = Screen::start(&path, 80, 24);
    let ticked = screen.after_a_tick();
    thread::sleep(Duration::from_millis(500));
    assert_eq!(
        screen.frames(),
        ticked,
        "A wake inside the second of the last frame must draw no frame."
    );
    let seconds = 3;
    thread::sleep(Duration::from_secs(seconds));
    let _ = std::fs::remove_file(&path);
    let frames = screen.frames() - ticked;
    assert!(
        (2..=4).contains(&frames),
        "The clock must draw one frame each second. The program drew {frames} frames in \
         {seconds} seconds."
    );
}

#[test]
fn a_key_reaches_the_screen_at_once() {
    let path = write_dashboard("quiet-key.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    let started = screen.after_a_tick();
    // The key Tab moves the selection. It starts no set of queries, so it
    // changes no snapshot, and only the event can draw the frame. The next
    // frame of the clock comes about one second after the last one.
    screen.type_bytes(b"\t");
    let _ = std::fs::remove_file(&path);
    assert!(
        screen.draws_more_than(started, Duration::from_millis(700)),
        "The key Tab moves the selection, so the program must draw a frame."
    );
}

#[test]
fn a_new_size_of_the_terminal_reaches_the_screen_at_once() {
    let path = write_dashboard("quiet-size.toml", QUIET_DASHBOARD);
    let screen = Screen::start(&path, 80, 24);
    let started = screen.after_a_tick();
    set_size(&screen.master, 100, 30);
    let _ = std::fs::remove_file(&path);
    assert!(
        screen.draws_more_than(started, Duration::from_millis(700)),
        "A new size of the terminal must draw a frame."
    );
}

/// A terminal that is not the terminal of the session of the program sends no
/// signal `SIGWINCH`, so no resize event arrives. The draw of ratatui still
/// reads the size for each frame, and the clock of the title bar draws a frame
/// each second. The frame of the next second therefore takes the new size. ADR
/// 0196 in `docs/contributor/adr` records the rule.
#[test]
fn a_new_size_with_no_signal_reaches_the_screen_with_the_frame_of_the_next_second() {
    let path = write_dashboard("quiet-size-no-signal.toml", QUIET_DASHBOARD);
    let screen = Screen::start_with_no_signal(&path, 80, 24);
    let started = screen.after_a_tick();
    set_size(&screen.master, 100, 30);
    let _ = std::fs::remove_file(&path);
    assert!(
        screen.draws_more_than(started, Duration::from_millis(1500)),
        "The clock must draw the frame of the next second."
    );
    thread::sleep(Duration::from_millis(200));
    let rows = screen.rows(100, 30);
    assert!(
        rows[29].contains("quit"),
        "The status row must move to the last row of the new size. {rows:?}"
    );
    assert!(
        !rows[23].contains("quit"),
        "The old last row must hold no status row. {rows:?}"
    );
}

#[test]
fn a_burst_of_three_keys_costs_one_frame() {
    let path = write_dashboard("quiet-burst.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    let started = screen.after_a_tick();
    // One write puts the three keys into the queue of the terminal together.
    // The loop must read all three in one wake, and it must draw one frame for
    // them. A loop that reads one key on each wake draws three frames.
    screen.type_bytes(b"\t\t\t");
    let _ = std::fs::remove_file(&path);
    assert!(
        screen.draws_more_than(started, Duration::from_millis(700)),
        "The keys Tab move the selection, so the program must draw a frame."
    );
    thread::sleep(Duration::from_millis(200));
    assert_eq!(
        screen.frames() - started,
        1,
        "A burst of three keys must cost one frame."
    );
}

#[test]
fn each_frame_of_an_idle_dashboard_lies_inside_a_synchronized_update() {
    let mut screen = Screen::start(std::path::Path::new(dashboard_variables()), 110, 32);
    // The dashboard refreshes each second, so three seconds hold more frames.
    thread::sleep(Duration::from_secs(3));
    let bytes = screen.stop();
    let frames = positions(&bytes, END_OF_FRAME).len();
    let (starts, ends) = check_updates(&bytes);
    assert!(frames >= 3, "The program drew {frames} frames.");
    assert!(
        starts >= frames,
        "Each frame needs a start. {starts} < {frames}."
    );
    assert_eq!(starts, ends, "Each start needs an end.");
}

#[test]
fn the_frame_of_a_burst_of_three_keys_lies_inside_a_synchronized_update() {
    let path = write_dashboard("quiet-burst-sync.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    let started = screen.after_a_tick();
    screen.type_bytes(b"\t\t\t");
    let _ = std::fs::remove_file(&path);
    assert!(
        screen.draws_more_than(started, Duration::from_millis(700)),
        "The keys Tab move the selection, so the program must draw a frame."
    );
    let bytes = screen.stop();
    let (starts, ends) = check_updates(&bytes);
    assert_eq!(starts, started + 1, "Each frame needs one start.");
    assert_eq!(starts, ends, "Each start needs an end.");
}

#[test]
fn a_dashboard_that_never_refreshes_writes_a_start_of_an_update_only_for_a_frame() {
    let path = write_dashboard("quiet-sync.toml", QUIET_DASHBOARD);
    let screen = Screen::start(&path, 80, 24);
    screen.after_a_tick();
    let before = positions(&screen.bytes(), START_OF_UPDATE).len();
    thread::sleep(Duration::from_millis(500));
    assert!(
        before > 0,
        "The first frames must hold a start of an update."
    );
    assert_eq!(
        positions(&screen.bytes(), START_OF_UPDATE).len(),
        before,
        "A wake that draws no frame must write no start of an update."
    );
    let drawn = screen.frames();
    assert!(
        screen.draws_more_than(drawn, Duration::from_millis(2500)),
        "The clock must draw a frame each second."
    );
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        positions(&screen.bytes(), START_OF_UPDATE).len(),
        before + 1,
        "The frame of the clock must write one start of an update."
    );
}

/// The title bar stands in the first row of the screen. The first panel starts
/// one row lower, and the status row stays in the last row.
#[test]
fn the_title_bar_is_the_first_row_and_the_first_panel_starts_one_row_lower() {
    let path = write_dashboard("quiet-bar.toml", QUIET_DASHBOARD);
    let screen = Screen::start(&path, 80, 24);
    screen.after_a_tick();
    let _ = std::fs::remove_file(&path);
    let rows = screen.rows(80, 24);
    assert!(
        rows[0].starts_with("quiet  now-5m to now  no refresh"),
        "The first row must hold the title bar. Row: {:?}",
        rows[0]
    );
    assert!(
        rows[0].trim_end().ends_with(" UTC"),
        "The time now must stand at the right end. Row: {:?}",
        rows[0]
    );
    assert!(
        !rows[0].contains('╭'),
        "The first row must hold no panel. Row: {:?}",
        rows[0]
    );
    assert!(
        rows[1].starts_with('╭'),
        "The first panel must start in the second row. Row: {:?}",
        rows[1]
    );
    assert!(
        rows[23].starts_with("q/esc quit"),
        "The status row must stay in the last row. Row: {:?}",
        rows[23]
    );
}

/// Returns the first row of the screen of a dashboard in a terminal of 80
/// columns and 24 rows.
///
/// The text `QUIET_DASHBOARD` holds the dashboard, and `fields` adds lines to
/// it after the title.
fn first_row_with(name: &str, fields: &str) -> String {
    let text = QUIET_DASHBOARD.replacen(
        "title = \"quiet\"\n",
        &format!("title = \"quiet\"\n{fields}\n"),
        1,
    );
    let path = write_dashboard(name, &text);
    let screen = Screen::start(&path, 80, 24);
    screen.after_a_tick();
    let _ = std::fs::remove_file(&path);
    screen.rows(80, 24).remove(0)
}

/// A dashboard with `title_padding = "corners"` draws a line through its title
/// bar, and the field `title_bar_line = "none"` takes the line away. ADR 0124
/// in `docs/contributor/adr` records the rule.
#[test]
fn the_title_padding_corners_draw_a_line_through_the_title_bar_and_the_field_none_takes_it_away() {
    let with_line = first_row_with("bar-line.toml", "title_padding = \"corners\"");
    assert!(
        with_line.starts_with("─╮quiet╭─╮now-5m to now╭─"),
        "The first row must hold the line. Row: {with_line:?}"
    );
    assert!(
        with_line.contains('╮') && with_line.contains('╭'),
        "Row: {with_line:?}"
    );
    assert!(
        with_line.trim_end().ends_with("UTC╭─"),
        "The line must end the row. Row: {with_line:?}"
    );
    let without = first_row_with(
        "bar-no-line.toml",
        "title_padding = \"corners\"\ntitle_bar_line = \"none\"",
    );
    assert!(
        without.starts_with("quiet  now-5m to now"),
        "The row must hold the plain bar. Row: {without:?}"
    );
    assert!(
        !without.contains('╮') && !without.contains('╭') && !without.contains('─'),
        "The row must hold no line. Row: {without:?}"
    );
}

/// A dashboard that reads this machine. Its title bar shows the load average,
/// and its status row shows the footprint of the program.
///
/// The dashboard refreshes each second, so its numbers never become 5 seconds
/// old. For a dashboard with no refresh, the program adds the sentence
/// `The numbers are 5 seconds old.` to the status row 5 seconds after the
/// first answer. That sentence takes the room of the footprint at 160 columns
/// and at 119 columns. A slow machine can take 5 seconds before a test reads
/// the screen, and the test then fails.
const MACHINE_DASHBOARD: &str = r#"
title = "machine"
refresh = "1s"

[source.machine]
kind = "sysinfo"

[[panel]]
title = "cpu"
kind = "stat"
grid = { x = 0, y = 0, w = 24, h = 4 }
[[panel.target]]
source = "machine"
expr = "cpu"
"#;

/// The label that starts the footprint of the program in the status row.
const FOOTPRINT_LABEL: &str = "thunderbox footprint:";

/// A dashboard with a data source of the kind `sysinfo` shows the load average
/// in its title bar. The share of the processor and the memory of the program
/// stand in the status row, after the label of the footprint. The footprint
/// ends at the last cell of the row. The test checks the form of each part and
/// not its value. ADR 0127 in `docs/contributor/adr` records the rule.
#[test]
fn a_dashboard_that_reads_this_machine_shows_the_load_average_in_the_first_row_and_the_footprint_in_the_last_row()
 {
    let path = write_dashboard("machine-bar.toml", MACHINE_DASHBOARD);
    let screen = Screen::start(&path, 160, 24);
    screen.after_a_tick();
    let _ = std::fs::remove_file(&path);
    let rows = screen.rows(160, 24);
    let first: Vec<&str> = rows[0].split_whitespace().collect();
    assert!(
        first.contains(&"load"),
        "The first row must hold the load average. Row: {:?}",
        rows[0]
    );
    for word in ["cpu", "mem"] {
        assert!(
            !first.contains(&word),
            "The first row must not hold `{word}`. Row: {:?}",
            rows[0]
        );
    }
    assert!(
        rows[0].trim_end().ends_with(" UTC"),
        "The time now must stay at the right end. Row: {:?}",
        rows[0]
    );

    let last = &rows[23];
    assert!(
        last.contains("q/esc quit"),
        "The status text must stay in the last row. Row: {last:?}"
    );
    let (before, footprint) = last
        .split_once(FOOTPRINT_LABEL)
        .unwrap_or_else(|| panic!("The last row must hold the label. Row: {last:?}"));
    assert!(
        before.ends_with("  "),
        "Two spaces must stand before the footprint. Row: {last:?}"
    );
    assert!(
        !last.contains("machine footprint"),
        "The label must not name the title of the dashboard. Row: {last:?}"
    );
    let words: Vec<&str> = footprint.split_whitespace().collect();
    assert_eq!(words.len(), 4, "The footprint holds two values. {last:?}");
    assert_eq!(words[0], "cpu", "Row: {last:?}");
    assert!(
        words[1].ends_with('%'),
        "The share must end with a percent sign. Row: {last:?}"
    );
    assert_eq!(words[2], "mem", "Row: {last:?}");
    assert!(
        footprint.contains(&format!("{}  mem", words[1])),
        "Two spaces must stand between the two values. Row: {last:?}"
    );
    assert!(
        !last.ends_with(' '),
        "The footprint must end at the last cell of the row. Row: {last:?}"
    );
}

/// A terminal of 119 columns holds the list of the keys, the hint of the full
/// screen, and two spaces. It holds the short form of the footprint, and it
/// does not hold the label. The short form ends at the last cell of the row.
/// The test checks the form of each part and not its value. ADR 0133 in
/// `docs/contributor/adr` records the rule.
///
/// The short form of the invented values `cpu  17%  mem  32Mi` needs 114
/// columns. The values of this machine can take more cells than the invented
/// values, so the test keeps 5 spare cells.
#[test]
fn a_terminal_of_119_columns_shows_the_short_form_of_the_footprint_with_no_label() {
    let path = write_dashboard("machine-short.toml", MACHINE_DASHBOARD);
    let screen = Screen::start(&path, 119, 24);
    screen.after_a_tick();
    let _ = std::fs::remove_file(&path);
    let rows = screen.rows(119, 24);
    let last = &rows[23];
    assert!(
        last.starts_with("q/esc quit"),
        "The list of the keys must stay. Row: {last:?}"
    );
    for word in ["thunderbox", "footprint"] {
        assert!(
            !last.contains(word),
            "The short form must hold no `{word}`. Row: {last:?}"
        );
    }
    let (before, values) = last
        .split_once("cpu ")
        .unwrap_or_else(|| panic!("The last row must hold the share. Row: {last:?}"));
    assert!(
        before.ends_with("  "),
        "Two spaces must stand before the short form. Row: {last:?}"
    );
    let words: Vec<&str> = values.split_whitespace().collect();
    assert_eq!(words.len(), 3, "The short form holds two values. {last:?}");
    assert!(
        words[0].ends_with('%'),
        "The share must end with a percent sign. Row: {last:?}"
    );
    assert_eq!(words[1], "mem", "Row: {last:?}");
    assert!(
        values.contains(&format!("{}  mem", words[0])),
        "Two spaces must stand between the two values. Row: {last:?}"
    );
    assert!(
        !last.ends_with(' '),
        "The short form must end at the last cell of the row. Row: {last:?}"
    );
}

/// A dashboard that reads no data source of the kind `sysinfo` shows no load
/// average and no footprint.
#[test]
fn a_dashboard_that_reads_test_data_alone_shows_no_load_average_and_no_footprint() {
    let path = write_dashboard("quiet-no-usage.toml", QUIET_DASHBOARD);
    let screen = Screen::start(&path, 160, 24);
    screen.after_a_tick();
    let _ = std::fs::remove_file(&path);
    let rows = screen.rows(160, 24);
    for word in ["load", "cpu", "mem"] {
        assert!(
            !rows[0].split_whitespace().any(|w| w == word),
            "The first row must not hold `{word}`. Row: {:?}",
            rows[0]
        );
    }
    assert!(
        rows[23].contains("q/esc quit"),
        "The status text must stay in the last row. Row: {:?}",
        rows[23]
    );
    for word in ["thunderbox", "footprint", "cpu", "mem"] {
        assert!(
            !rows[23].contains(word),
            "The last row must not hold `{word}`. Row: {:?}",
            rows[23]
        );
    }
}

/// A screen of four rows holds no title bar. Three rows hold the panels, and
/// one row holds the status row.
#[test]
fn a_screen_of_four_rows_holds_no_title_bar() {
    let path = write_dashboard("quiet-short.toml", QUIET_DASHBOARD);
    let screen = Screen::start(&path, 80, 4);
    screen.after_a_tick();
    let _ = std::fs::remove_file(&path);
    let rows = screen.rows(80, 4);
    assert!(
        rows[0].starts_with('╭'),
        "The panels start in the first row. {rows:?}"
    );
    assert!(!rows.iter().any(|row| row.contains("UTC")), "{rows:?}");
}

/// Returns `true` when a row of the screen holds this title of a panel.
///
/// The title stands in the top border of the panel. The function reads each
/// row of the screen, so it finds the title wherever the panel starts.
fn shows_title(rows: &[String], title: &str) -> bool {
    rows.iter().any(|row| row.contains(title))
}

/// The key `z` shows the selected panel on the whole area of the panels. The
/// screen then holds the title of that panel and no other title. The key `Esc`
/// shows every panel again, and the program still runs. The status row names
/// the key `z` in the dashboard, and it names the key `Esc` first on the full
/// screen. ADR 0139 in `docs/contributor/adr` records the rule.
#[test]
fn the_key_z_shows_one_panel_title_and_esc_shows_every_title_again() {
    let path = write_dashboard("quiet-full.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 100, 24);
    let started = screen.after_a_tick();
    let rows = screen.rows(100, 24);
    assert!(
        shows_title(&rows, "ramp") && shows_title(&rows, "sine"),
        "{rows:?}"
    );
    assert!(
        rows[23].starts_with("q/esc quit") && rows[23].trim_end().ends_with("z full screen"),
        "The status row of the dashboard must name the key z. {rows:?}"
    );

    screen.type_bytes(b"z");
    assert!(
        screen.draws_more_than(started, Duration::from_millis(700)),
        "The key z must draw a frame."
    );
    thread::sleep(Duration::from_millis(200));
    let rows = screen.rows(100, 24);
    assert!(
        shows_title(&rows, "ramp"),
        "The selected panel must stay. {rows:?}"
    );
    assert!(
        !shows_title(&rows, "sine"),
        "The full screen must show no other panel. {rows:?}"
    );
    assert!(
        rows[1].starts_with('╭') && rows[1].trim_end().ends_with('╮'),
        "The panel must fill the width of the area. {rows:?}"
    );
    assert!(
        rows[23].starts_with("esc back  q quit") && !rows[23].contains("z full screen"),
        "The status row of the full screen must name the key Esc first. {rows:?}"
    );

    let shown = screen.frames();
    screen.type_bytes(b"\x1b");
    assert!(
        screen.draws_more_than(shown, Duration::from_millis(700)),
        "The key Esc must draw a frame."
    );
    thread::sleep(Duration::from_millis(200));
    let rows = screen.rows(100, 24);
    let _ = std::fs::remove_file(&path);
    assert!(
        shows_title(&rows, "ramp") && shows_title(&rows, "sine"),
        "The key Esc must show every panel again. {rows:?}"
    );
    assert!(
        rows[23].starts_with("q/esc quit") && rows[23].trim_end().ends_with("z full screen"),
        "The status row of the dashboard must return. {rows:?}"
    );
    assert!(
        screen
            .child
            .try_wait()
            .expect("The test must be able to ask about the program.")
            .is_none(),
        "The key Esc on the full screen must not stop the program."
    );
    screen.stop();
}

/// A text of the variable `TZ` for a zone that nobody uses. The standard time
/// is 10 hours ahead of Coordinated Universal Time (UTC). The daylight saving
/// time is 11 hours ahead. It starts on the first Sunday of October, and it
/// ends on the first Sunday of April. The text names no file, so the test
/// needs no zone file of the machine.
const TWO_OFFSETS: &str = "AAA-10BBB,M10.1.0,M4.1.0/3";

/// Returns the text of a dashboard that holds a chart and a table panel, for
/// a held range of two minutes that starts at `from`. The argument `line` is
/// one more line of the top level of the file.
fn held_dashboard(line: &str, from: i64) -> String {
    format!(
        r#"
title = "zone"
{line}

[time]
from = "{from}"
to = "{to}"

[source.test]
kind = "testdata"

[[panel]]
title = "wave"
kind = "timeseries"
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "rows"
kind = "table"
grid = {{ x = 12, y = 0, w = 12, h = 8 }}
[[panel.target]]
source = "test"
expr = "sine"
"#,
        to = from + 120_000
    )
}

/// The moment 00:00:00 UTC on 2026-01-15, in milliseconds. The zone of
/// [`TWO_OFFSETS`] is 11 hours ahead at that moment.
const IN_JANUARY: i64 = 1_768_435_200_000;

/// The moment 00:00:00 UTC on 2026-07-15, in milliseconds. The zone of
/// [`TWO_OFFSETS`] is 10 hours ahead at that moment.
const IN_JULY: i64 = 1_784_073_600_000;

/// Starts the program on a held dashboard with the variable `TZ`, and returns
/// the rows of a screen of 150 cells by 12 rows.
fn held_screen(name: &str, line: &str, from: i64, zone: &str) -> Vec<String> {
    let path = write_dashboard(name, &held_dashboard(line, from));
    let screen = Screen::start_with(&path, 150, 12, &[("TZ", zone)]);
    screen.after_a_tick();
    let _ = std::fs::remove_file(&path);
    screen.rows(150, 12)
}

/// The way from the file to the screen, for a dashboard that states
/// `clock = "local"`. Each time of day of the screen is a local time: the
/// range of the title bar, the labels of the chart, the time column of the
/// table, and the sentence of the status row.
#[test]
fn a_local_dashboard_draws_each_time_of_day_in_the_zone_of_the_variable_tz() {
    let rows = held_screen(
        "zone-january.toml",
        "clock = \"local\"",
        IN_JANUARY,
        TWO_OFFSETS,
    );
    assert!(
        rows[0].starts_with("zone  11:00:00 to 11:02:00 +11:00  no refresh"),
        "The title bar must name the range in local time. Row: {:?}",
        rows[0]
    );
    let panels = rows[1..11].join("\n");
    for label in ["11:00:00", "11:01:00", "11:02:00"] {
        assert!(
            panels.contains(label),
            "The panels must hold the local time {label}.\n{panels}"
        );
    }
    assert!(
        !panels.contains("00:00:00") && !panels.contains("00:01:"),
        "No panel holds a time of UTC.\n{panels}"
    );
    assert!(
        rows[11].starts_with(
            "The panels hold 11:00:00 to 11:02:00 +11:00. Press f to follow the clock behind, or 0 to return."
        ),
        "The status row must name the window in local time. Row: {:?}",
        rows[11]
    );
    let now = rows[0].trim_end();
    assert!(
        now.ends_with(" +11:00") || now.ends_with(" +10:00"),
        "The time now must name the offset of this moment. Row: {:?}",
        rows[0]
    );
}

/// A moment of July takes the offset of July, in the same zone.
#[test]
fn a_local_dashboard_gives_a_moment_of_another_season_its_own_offset() {
    let rows = held_screen("zone-july.toml", "clock = \"local\"", IN_JULY, TWO_OFFSETS);
    assert!(
        rows[0].starts_with("zone  10:00:00 to 10:02:00 +10:00  no refresh"),
        "The title bar must take the offset of July. Row: {:?}",
        rows[0]
    );
    assert!(
        rows[11].starts_with("The panels hold 10:00:00 to 10:02:00 +10:00."),
        "The status row must take the offset of July. Row: {:?}",
        rows[11]
    );
}

/// A zone with one offset gives the time now a text that the test knows.
#[test]
fn the_time_now_of_a_local_dashboard_names_the_offset_of_the_zone() {
    for (zone, offset) in [
        ("XXX-11", " +11:00"),
        ("XXX3:30", " -03:30"),
        ("XXX0", " +00:00"),
    ] {
        let rows = held_screen("zone-fixed.toml", "clock = \"local\"", IN_JANUARY, zone);
        assert!(
            rows[0].trim_end().ends_with(offset),
            "The zone {zone} must give the offset{offset}. Row: {:?}",
            rows[0]
        );
        assert!(
            !rows.iter().any(|row| row.contains("UTC")),
            "A local dashboard names no time of UTC. {rows:?}"
        );
    }
}

/// A dashboard that states no clock, and a dashboard that states
/// `clock = "utc"`, do not read the variable `TZ`.
#[test]
fn a_dashboard_of_utc_draws_utc_in_every_zone() {
    for (name, line) in [("zone-none.toml", ""), ("zone-utc.toml", "clock = \"utc\"")] {
        let rows = held_screen(name, line, IN_JANUARY, TWO_OFFSETS);
        assert!(
            rows[0].starts_with("zone  00:00:00 to 00:02:00 UTC  no refresh"),
            "The title bar must name the range in UTC. Row: {:?}",
            rows[0]
        );
        assert!(
            rows[0].trim_end().ends_with(" UTC"),
            "The time now must name UTC. Row: {:?}",
            rows[0]
        );
        let panels = rows[1..11].join("\n");
        for label in ["00:00:00", "00:01:00", "00:02:00"] {
            assert!(
                panels.contains(label),
                "The panels must hold the time {label} of UTC.\n{panels}"
            );
        }
        assert!(
            rows[11].starts_with("The panels hold 00:00:00 to 00:02:00 UTC."),
            "The status row must name the window in UTC. Row: {:?}",
            rows[11]
        );
        assert!(
            !rows
                .iter()
                .any(|row| row.contains("+11:00") || row.contains("11:00:00")),
            "A dashboard of UTC holds no local time. {rows:?}"
        );
    }
}

/// The key `z` shows the chart of a local dashboard on the whole area of the
/// panels. The title bar, the labels of the chart, and the status row then
/// each name the local time. The status row names the key `Esc` after the
/// sentence of the held window. ADR 0139 in `docs/contributor/adr` records the
/// full screen.
#[test]
fn the_full_screen_of_a_local_dashboard_draws_each_time_of_day_in_the_zone_of_the_variable_tz() {
    let path = write_dashboard(
        "zone-full.toml",
        &held_dashboard("clock = \"local\"", IN_JANUARY),
    );
    let mut screen = Screen::start_with(&path, 200, 12, &[("TZ", TWO_OFFSETS)]);
    let started = screen.after_a_tick();
    screen.type_bytes(b"z");
    assert!(
        screen.draws_more_than(started, Duration::from_millis(700)),
        "The key z must draw a frame."
    );
    thread::sleep(Duration::from_millis(200));
    let rows = screen.rows(200, 12);
    let _ = std::fs::remove_file(&path);
    assert!(
        rows[0].starts_with("zone  11:00:00 to 11:02:00 +11:00  no refresh"),
        "The title bar must name the range in local time. Row: {:?}",
        rows[0]
    );
    let panels = rows[1..11].join("\n");
    // The list of the keys holds the word "arrows", so the test reads the
    // corner before each title.
    assert!(
        panels.contains("╭wave") && !panels.contains("╭rows"),
        "The full screen must show the chart alone.\n{panels}"
    );
    for label in ["11:00:00", "11:01:00", "11:02:00"] {
        assert!(
            panels.contains(label),
            "The chart must hold the local time {label}.\n{panels}"
        );
    }
    assert!(
        !panels.contains("00:00:00") && !panels.contains("00:02:00"),
        "The chart holds no time of UTC.\n{panels}"
    );
    assert!(
        rows[11].starts_with(
            "The panels hold 11:00:00 to 11:02:00 +11:00. Press f to follow the clock behind, or 0 to return.    esc back  q quit"
        ),
        "The status row must name the window in local time, and then the key Esc. Row: {:?}",
        rows[11]
    );
    screen.stop();
}

/// The sequence that leaves the alternate screen. The function
/// `ratatui::restore` writes it.
const LEAVE_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049l";

/// The sequence that shows the cursor. The program writes it when it drops
/// its terminal, after the call of `ratatui::restore`.
const SHOW_CURSOR: &[u8] = b"\x1b[?25h";

impl Screen {
    /// Sends a signal to the program, as the command `kill` does.
    ///
    /// # Panics
    ///
    /// Panics when the test cannot send the signal.
    fn send(&self, signal: rustix::process::Signal) {
        let pid = rustix::process::Pid::from_child(&self.child);
        rustix::process::kill_process(pid, signal)
            .expect("The test must be able to send the signal.");
    }

    /// Waits until the program ends, and returns its status and every byte that
    /// it wrote.
    ///
    /// # Panics
    ///
    /// Panics when the program does not end within `LIMIT`.
    fn ends(&mut self) -> (std::process::ExitStatus, Vec<u8>) {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self
                .child
                .try_wait()
                .expect("The test must be able to wait for the program.")
            {
                break status;
            }
            assert!(
                start.elapsed() < LIMIT,
                "The program must end after the signal."
            );
            thread::sleep(Duration::from_millis(20));
        };
        // The reader thread can still hold the last bytes of the pipe.
        thread::sleep(Duration::from_millis(300));
        (status, self.bytes())
    }
}

/// Starts the program, waits for its first frame, sends the signal, and
/// returns the status and the bytes of the program after it ends.
fn end_with_signal(
    name: &str,
    signal: rustix::process::Signal,
) -> (std::process::ExitStatus, Vec<u8>) {
    let path = write_dashboard(name, QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The program must draw a first frame."
    );
    screen.send(signal);
    let ended = screen.ends();
    let _ = std::fs::remove_file(&path);
    ended
}

/// Checks that the output ends with the restore of the terminal.
fn assert_restored(bytes: &[u8]) {
    let mut expected = LEAVE_ALTERNATE_SCREEN.to_vec();
    expected.extend_from_slice(SHOW_CURSOR);
    assert!(
        bytes.ends_with(&expected),
        "The output must end with the sequence that leaves the alternate screen and the \
         sequence that shows the cursor. The last bytes are {:?}.",
        String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(40)..])
    );
}

/// The key `q` and the key `y` of the dialog are the way that a person ends
/// the program. The test fixes the bytes that the signals must also write.
#[test]
fn the_key_q_ends_the_output_with_the_restore_of_the_terminal() {
    let path = write_dashboard("quit-restore.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The program must draw a first frame."
    );
    let bytes = screen.stop();
    let _ = std::fs::remove_file(&path);
    assert_restored(&bytes);
}

#[test]
fn the_signal_term_restores_the_terminal_and_returns_143() {
    let (status, bytes) = end_with_signal("term-restore.toml", rustix::process::Signal::TERM);
    assert_eq!(
        status.code(),
        Some(143),
        "The program must return 128 plus 15 and not end by the signal itself."
    );
    assert_restored(&bytes);
}

#[test]
fn the_signal_hup_restores_the_terminal_and_returns_129() {
    let (status, bytes) = end_with_signal("hup-restore.toml", rustix::process::Signal::HUP);
    assert_eq!(
        status.code(),
        Some(129),
        "The program must return 128 plus 1 and not end by the signal itself."
    );
    assert_restored(&bytes);
}

#[test]
fn the_signal_int_restores_the_terminal_and_returns_130() {
    let (status, bytes) = end_with_signal("int-restore.toml", rustix::process::Signal::INT);
    assert_eq!(
        status.code(),
        Some(130),
        "The program must return 128 plus 2 and not end by the signal itself."
    );
    assert_restored(&bytes);
}

#[test]
fn the_signal_quit_restores_the_terminal_and_returns_131() {
    let (status, bytes) =
        end_with_signal("quit-signal-restore.toml", rustix::process::Signal::QUIT);
    assert_eq!(
        status.code(),
        Some(131),
        "The program must return 128 plus 3 and not end by the signal itself."
    );
    assert_restored(&bytes);
}

/// Returns `true` while the program runs.
fn runs(screen: &mut Screen) -> bool {
    screen
        .child
        .try_wait()
        .expect("The test must be able to ask about the program.")
        .is_none()
}

/// Returns the cells of the dialog on a screen of 80 by 24 cells.
///
/// The title bar takes the first row, and the status row takes the last row.
/// The area of the panels therefore holds 22 rows from the row 1. The dialog of 35
/// by 4 cells then starts at the column 22 of the row 10.
fn dialog_cells(rows: &[String]) -> Vec<String> {
    rows[10..14]
        .iter()
        .map(|row| row.chars().skip(22).take(35).collect())
        .collect()
}

/// The key `q` opens the dialog in the middle of the area of the panels, and
/// the program still runs. The key `n` closes the dialog. The key `q` opens it
/// again, and the key `y` stops the program with the code 0. ADR 0156 in
/// `docs/contributor/adr` records the rules.
#[test]
fn the_key_q_opens_the_dialog_n_closes_it_and_q_then_y_stops_the_program_with_the_code_0() {
    let path = write_dashboard("quiet-dialog.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    let started = screen.after_a_tick();
    screen.type_bytes(b"q");
    assert!(
        screen.draws_more_than(started, KEY_WAIT),
        "The key q must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let rows = screen.rows(80, 24);
    let border = "─".repeat(33);
    assert_eq!(
        dialog_cells(&rows),
        vec![
            format!("╭{border}╮"),
            "│ Do you want to quit thunderbox? │".to_string(),
            "│ Press y to quit, or n to stay.  │".to_string(),
            format!("╰{border}╯"),
        ],
        "The dialog must stand in the middle of the area of the panels. {rows:?}"
    );
    assert!(
        rows[23].starts_with("q/esc quit"),
        "The status row must stay. {rows:?}"
    );
    assert!(runs(&mut screen), "The key q must not stop the program.");

    let shown = screen.frames();
    screen.type_bytes(b"n");
    assert!(
        screen.draws_more_than(shown, KEY_WAIT),
        "The key n must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let rows = screen.rows(80, 24);
    assert!(
        !rows.iter().any(|row| row.contains(QUESTION)),
        "The key n must close the dialog. {rows:?}"
    );
    assert!(runs(&mut screen), "The key n must not stop the program.");

    let closed = screen.frames();
    screen.type_bytes(b"q");
    assert!(
        screen.draws_more_than(closed, KEY_WAIT),
        "The key q must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let rows = screen.rows(80, 24);
    let _ = std::fs::remove_file(&path);
    assert!(
        rows.iter().any(|row| row.contains(QUESTION)),
        "The key q must open the dialog again. {rows:?}"
    );
    screen.type_bytes(b"y");
    let (status, bytes) = screen.ends();
    assert_eq!(status.code(), Some(0), "The key y must return the code 0.");
    assert_restored(&bytes);
}

/// A terminal of 34 columns is too narrow for the dialog, which takes 35
/// cells. The status row then shows the short form of the question in place
/// of its own text. A terminal of 4 rows leaves 3 rows to the panels, which is
/// too low for the dialog. Its status row of 80 cells holds the complete
/// sentences.
#[test]
fn a_terminal_too_small_for_the_dialog_shows_the_question_in_the_status_row() {
    let path = write_dashboard("quiet-dialog-small.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 34, 24);
    let started = screen.after_a_tick();
    screen.type_bytes(b"q");
    assert!(
        screen.draws_more_than(started, KEY_WAIT),
        "The key q must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let rows = screen.rows(34, 24);
    assert_eq!(
        rows[23].trim_end(),
        "Quit thunderbox? y quit  n stay",
        "The status row must hold the short form. {rows:?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains("Do you want")),
        "The terminal must hold no dialog. {rows:?}"
    );

    let narrow = screen.frames();
    set_size(&screen.master, 80, 4);
    assert!(
        screen.draws_more_than(narrow, KEY_WAIT),
        "A new size must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let rows = screen.rows(80, 4);
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        rows[3].trim_end(),
        "Do you want to quit thunderbox? Press y to quit, or n to stay.",
        "The status row must hold the complete sentences. {rows:?}"
    );
    screen.type_bytes(b"y");
    let (status, _) = screen.ends();
    assert_eq!(status.code(), Some(0), "The key y must return the code 0.");
}

/// Opens the dialog on a short screen, and checks the last row of the screen.
/// That row must hold the complete sentences of the question. The key `y` must
/// then stop the program with the code 0.
fn the_last_row_holds_the_question(dashboard: &std::path::Path, columns: u16, rows: u16) {
    let mut screen = Screen::start(dashboard, columns, rows);
    let started = screen.after_a_tick();
    screen.type_bytes(b"q");
    assert!(
        screen.draws_more_than(started, KEY_WAIT),
        "The key q must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let shown = screen.rows(usize::from(columns), usize::from(rows));
    assert_eq!(
        shown[usize::from(rows) - 1].trim_end(),
        "Do you want to quit thunderbox? Press y to quit, or n to stay.",
        "The last row of a screen of {columns} by {rows} cells must hold the question. \
         {shown:?}"
    );
    screen.type_bytes(b"y");
    let (status, _) = screen.ends();
    assert_eq!(status.code(), Some(0), "The key y must return the code 0.");
}

/// The layout gives the panels three rows before it gives the status row one.
/// A screen of 3 rows therefore holds no status row. The question then takes
/// the last row of the screen, over the panels. A program that draws the
/// question into a status row of no height shows no question. The person then
/// cannot see why the keys do nothing. ADR 0156 in `docs/contributor/adr`
/// records the rule.
#[test]
fn a_screen_of_three_rows_shows_the_question_in_its_last_row() {
    let path = write_dashboard("quiet-dialog-three-rows.toml", QUIET_DASHBOARD);
    the_last_row_holds_the_question(&path, 80, 3);
    let _ = std::fs::remove_file(&path);
}

/// A dashboard that declares a variable takes one more row for the row of the
/// variables. A screen of 4 rows then holds no status row, and the question
/// takes the last row of the screen. ADR 0156 in `docs/contributor/adr`
/// records the rule.
#[test]
fn a_screen_of_four_rows_and_a_row_of_the_variables_shows_the_question_in_its_last_row() {
    the_last_row_holds_the_question(std::path::Path::new(dashboard_variables()), 100, 4);
}

/// A stop signal asks nothing. It stops the program while the dialog shows,
/// and the program returns 128 plus the number of the signal. ADR 0151 and
/// ADR 0156 in `docs/contributor/adr` record the rules.
#[test]
fn the_signal_term_stops_the_program_while_the_dialog_shows_and_returns_143() {
    let path = write_dashboard("dialog-term.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    let started = screen.after_a_tick();
    screen.type_bytes(b"q");
    assert!(
        screen.draws_more_than(started, KEY_WAIT),
        "The key q must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let _ = std::fs::remove_file(&path);
    assert!(
        screen.rows(80, 24).iter().any(|row| row.contains(QUESTION)),
        "The key q must open the dialog."
    );
    screen.send(rustix::process::Signal::TERM);
    let (status, bytes) = screen.ends();
    assert_eq!(
        status.code(),
        Some(143),
        "The program must return 128 plus 15."
    );
    assert_restored(&bytes);
}

/// Raw mode turns `Ctrl+C` into a key, so no signal comes from it. The key
/// stops the program at once, with no dialog, and the program returns 0. ADR
/// 0156 in `docs/contributor/adr` records the rule.
#[test]
fn the_key_control_c_stops_the_program_at_once_and_returns_0() {
    let path = write_dashboard("dialog-control-c.toml", QUIET_DASHBOARD);
    let mut screen = Screen::start(&path, 80, 24);
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The program must draw a first frame."
    );
    screen.type_bytes(b"\x03");
    let (status, bytes) = screen.ends();
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        status.code(),
        Some(0),
        "The key Ctrl+C must return the code 0."
    );
    assert!(
        !String::from_utf8_lossy(&bytes).contains(QUESTION),
        "The key Ctrl+C must open no dialog."
    );
    assert_restored(&bytes);
}

/// The queries still run while the dialog shows, so the panels behind it
/// still change. The dashboard refreshes each second. Row 1 holds the title
/// bar, row 2 holds the row of the variables, and row 32 holds the status
/// row. The rows between them hold the panels, and the dialog stands still in
/// the middle of them. A loop that stops its refresh while the dialog shows
/// changes no row of the panels. ADR 0156 in `docs/contributor/adr` records
/// the rule.
#[test]
fn the_queries_still_run_and_the_panels_still_change_while_the_dialog_shows() {
    let rows = 32;
    let mut screen = Screen::start(std::path::Path::new(dashboard_variables()), 110, rows);
    let started = screen.after_a_tick();
    screen.type_bytes(b"q");
    assert!(
        screen.draws_more_than(started, KEY_WAIT),
        "The key q must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let from = screen.bytes().len();
    thread::sleep(Duration::from_secs(4));
    let frames = rows_of_each_frame(&screen.bytes()[from..]);
    let panels = 3..usize::from(rows);
    let changed = frames
        .iter()
        .filter(|written| written.iter().any(|row| panels.contains(row)))
        .count();
    assert!(
        changed >= 2,
        "{changed} frames changed a panel in 4 seconds while the dialog showed. The limit \
         is 2."
    );
    assert!(
        screen
            .rows(110, usize::from(rows))
            .iter()
            .any(|row| row.contains(QUESTION)),
        "The dialog must still show."
    );
    screen.type_bytes(b"y");
    let (status, _) = screen.ends();
    assert_eq!(status.code(), Some(0), "The key y must return the code 0.");
}

/// A dashboard of a stat panel and a chart of the network that states
/// `group_by`. The data source testdata gives the chart three made-up
/// interfaces: `eth0`, `tun0`, and `wlan0`.
const GROUPS_DASHBOARD: &str = r#"
title = "groups"

[source.test]
kind = "testdata"

[[panel]]
title = "sine"
kind = "stat"
grid = { x = 0, y = 0, w = 12, h = 10 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
group_by = "interface"
grid = { x = 12, y = 0, w = 12, h = 10 }
[[panel.target]]
source = "test"
expr = "network.rx"
legend = "in"
[[panel.target]]
source = "test"
expr = "network.rx.interfaces"
legend = "in"
"#;

/// Sends the bytes of one or more keys, waits for the frame that they draw,
/// and returns the rows of the screen.
fn after_keys(screen: &mut Screen, bytes: &[u8], columns: usize, rows: usize) -> Vec<String> {
    let before = screen.frames();
    screen.type_bytes(bytes);
    assert!(
        screen.draws_more_than(before, Duration::from_millis(700)),
        "The keys {bytes:?} must draw a frame."
    );
    thread::sleep(Duration::from_millis(200));
    screen.rows(columns, rows)
}

/// The key `Tab` selects the chart of the network, and the status row names
/// the key `Enter`. The key `Enter` opens the menu of the groups, and the
/// status row names the keys of the menu. Two keys `Down` and the key `Enter`
/// choose the third group, and the top border of the panel names it. ADR 0169
/// in `docs/contributor/adr` records the rules.
#[test]
fn tab_then_enter_and_the_arrows_choose_a_group_and_the_border_names_it() {
    let path = write_dashboard("groups.toml", GROUPS_DASHBOARD);
    let mut screen = Screen::start(&path, 100, 24);
    screen.after_a_tick();

    let rows = after_keys(&mut screen, b"\t", 100, 24);
    assert!(
        rows[23].trim_end().ends_with("0 range  enter group"),
        "The status row must name the key of the menu. {rows:#?}"
    );

    let rows = after_keys(&mut screen, b"\r", 100, 24);
    assert_eq!(
        rows[23].trim_end(),
        "arrows move  enter choose  esc close",
        "The status row must name the keys of the menu. {rows:#?}"
    );
    let menu: Vec<String> = rows[2..8]
        .iter()
        .map(|row| row.chars().skip(51).take(9).collect())
        .collect();
    assert_eq!(
        menu,
        vec![
            "╭───────╮",
            "│ all   │",
            "│ eth0  │",
            "│ tun0  │",
            "│ wlan0 │",
            "╰───────╯",
        ],
        "The menu must list the groups over the panel. {rows:#?}"
    );

    after_keys(&mut screen, b"\x1b[B\x1b[B", 100, 24);
    let rows = after_keys(&mut screen, b"\r", 100, 24);
    let _ = std::fs::remove_file(&path);
    assert!(
        rows[1].contains("╭network · tun0"),
        "The top border must name the group. {rows:#?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains("│ wlan0 │")),
        "The menu must close. {rows:#?}"
    );
    assert!(
        rows[23].trim_end().ends_with("enter group"),
        "The status row of the dashboard must return. {rows:#?}"
    );
    screen.stop();
}

/// Returns a folder for the store file of one test, with no content.
fn state_folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "thunderbox-cli-state-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// Returns the names of the files of a folder, in order.
fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Returns the names of the day files of a folder. Such a name holds the name of
/// the store file, a full stop, and a date of 10 characters.
fn day_files_in(folder: &std::path::Path) -> Vec<String> {
    let mut names = names_in(folder);
    names.retain(|name| {
        name.split_once(".bin.gz.")
            .is_some_and(|(_, date)| date.len() == 10 && date.starts_with("20"))
    });
    names
}

/// Returns `true` when the folder holds the day files of this run and the lock
/// file, and no other file. Each day file starts with the two bytes of a gzip
/// stream. A run that passes midnight of UTC makes two day files.
fn holds_the_day_files(folder: &std::path::Path) -> bool {
    let names = names_in(folder);
    let files = day_files_in(folder);
    let is_gzip = |file: &String| {
        let bytes = std::fs::read(folder.join(file)).unwrap_or_default();
        bytes.starts_with(&[0x1f, 0x8b])
    };
    (1..=2).contains(&files.len())
        && files.iter().all(is_gzip)
        && names.len() == files.len() + 1
        && names.iter().any(|name| name.ends_with(".bin.gz.lock"))
}

#[test]
fn the_key_q_writes_the_samples_into_the_folder_of_the_variable() {
    let folder = state_folder("quit");
    let path = write_dashboard("store-quit.toml", MACHINE_DASHBOARD);
    let folder_text = folder.to_string_lossy().into_owned();
    let mut screen = Screen::start_with(
        &path,
        80,
        24,
        &[
            ("THUNDERBOX_NO_STORE", "0"),
            ("THUNDERBOX_STATE_DIR", folder_text.as_str()),
        ],
    );
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The program must draw a first frame."
    );
    // The data source takes its first sample about one second after the start.
    thread::sleep(Duration::from_secs(2));
    screen.stop();
    let _ = std::fs::remove_file(&path);
    let names = names_in(&folder);
    let holds = holds_the_day_files(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        holds,
        "The stop must leave a day file and the lock file, and no temporary file. {names:?}"
    );
}

#[test]
fn a_stop_signal_writes_the_samples() {
    let folder = state_folder("signal");
    let path = write_dashboard("store-signal.toml", MACHINE_DASHBOARD);
    let folder_text = folder.to_string_lossy().into_owned();
    let mut screen = Screen::start_with(
        &path,
        80,
        24,
        &[
            ("THUNDERBOX_NO_STORE", "0"),
            ("THUNDERBOX_STATE_DIR", folder_text.as_str()),
        ],
    );
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The program must draw a first frame."
    );
    // The data source takes its first sample about one second after the start.
    thread::sleep(Duration::from_secs(2));
    screen.send(rustix::process::Signal::TERM);
    let (status, _) = screen.ends();
    let _ = std::fs::remove_file(&path);
    let names = names_in(&folder);
    let holds = holds_the_day_files(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(status.code(), Some(143));
    assert!(holds, "The signal must write the samples. {names:?}");
}

#[test]
fn a_second_program_on_one_store_file_says_so_in_the_status_row() {
    let folder = state_folder("lock");
    std::fs::create_dir_all(&folder).expect("The test must be able to make a folder.");
    let file = folder.join("machine.bin.gz");
    // The test holds the lock, as a first program does.
    let lock = std::fs::File::create(folder.join("machine.bin.gz.lock"))
        .expect("The test must be able to make the lock file.");
    rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive)
        .expect("The test must be able to take the lock.");
    let path = write_dashboard("store-lock.toml", MACHINE_DASHBOARD);
    let file_text = file.to_string_lossy().into_owned();
    let mut screen = Screen::start_with(
        &path,
        80,
        24,
        &[
            ("THUNDERBOX_NO_STORE", "0"),
            ("THUNDERBOX_STORE_FILE", file_text.as_str()),
        ],
    );
    screen.frames_after_start(Duration::from_millis(500));
    let rows = screen.rows(80, 24);
    let bytes = screen.stop();
    let _ = std::fs::remove_file(&path);
    let exists = file.exists();
    drop(lock);
    let _ = std::fs::remove_dir_all(&folder);
    // The other program saves the samples of this machine, so the exit writes
    // no line.
    assert_restored(&bytes);
    assert_eq!(
        rows[23].trim_end(),
        "Another program writes the store file, so this program saves no samples.",
        "The status row must say that this program saves no samples. {rows:#?}"
    );
    assert!(!exists, "The second program must write no store file.");
}

/// Runs a dashboard that reads this machine on the store file `file`, and
/// stops the program with the keys. The function calls `before_stop` before
/// the keys. It returns the last row of the screen, and the text that the
/// program wrote after the restore of the terminal.
fn text_after_the_restore(
    name: &str,
    file: &std::path::Path,
    before_stop: impl FnOnce(),
) -> (String, String) {
    let path = write_dashboard(&format!("store-{name}.toml"), MACHINE_DASHBOARD);
    let file_text = file.to_string_lossy().into_owned();
    let mut screen = Screen::start_with(
        &path,
        80,
        24,
        &[
            ("THUNDERBOX_NO_STORE", "0"),
            ("THUNDERBOX_STORE_FILE", file_text.as_str()),
        ],
    );
    screen.frames_after_start(Duration::from_millis(500));
    // The data source takes its first sample about one second after the start.
    thread::sleep(Duration::from_secs(2));
    let row = screen.rows(80, 24)[23].trim_end().to_string();
    before_stop();
    let bytes = screen.stop();
    let _ = std::fs::remove_file(&path);
    let end = *positions(&bytes, LEAVE_ALTERNATE_SCREEN)
        .last()
        .expect("The program must leave the alternate screen.");
    (row, String::from_utf8_lossy(&bytes[end..]).into_owned())
}

#[test]
fn a_file_that_is_no_store_file_stays_and_the_exit_names_its_path() {
    let folder = state_folder("no-store-file");
    std::fs::create_dir_all(&folder).expect("The test must be able to make a folder.");
    let file = folder.join("board.toml");
    let text = "title = \"a board of the person\"\n";
    std::fs::write(&file, text).expect("The test must be able to write a file.");
    let (row, after) = text_after_the_restore("no-store-file", &file, || {});
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    let names = names_in(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(kept, text, "The program must leave the file. {names:?}");
    assert_eq!(names, ["board.toml", "board.toml.lock"]);
    assert_eq!(
        row,
        "The store path does not name a store file, so the program saves no samples."
    );
    assert!(
        after.contains("The program saved no samples")
            && after.contains(file.to_string_lossy().as_ref()),
        "The exit must write one line with the path. {after:?}"
    );
}

#[test]
fn a_last_write_that_fails_writes_its_path_and_its_reason_at_the_exit() {
    let folder = state_folder("last-write");
    let file = folder.join("machine.bin.gz");
    let (_, after) = text_after_the_restore("last-write", &file, || {
        // A plain file at the place of the folder stops the write.
        std::fs::remove_dir_all(&folder).expect("The test must be able to delete a folder.");
        std::fs::write(&folder, b"").expect("The test must be able to write a file.");
    });
    let _ = std::fs::remove_file(&folder);
    assert!(
        after.contains("The last write of the store file")
            && after.contains(file.to_string_lossy().as_ref())
            && after.contains("os error"),
        "The exit must write the path and the reason. {after:?}"
    );
}

#[test]
fn a_run_with_no_terminal_makes_no_folder_for_the_store_file() {
    let folder = state_folder("no-terminal");
    let path = write_dashboard("store-no-terminal.toml", MACHINE_DASHBOARD);
    let mut command = program();
    command
        .env("THUNDERBOX_NO_STORE", "0")
        .arg("--state-dir")
        .arg(&folder)
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    let _ = std::fs::remove_file(&path);
    assert!(
        !out.status.success(),
        "A run with no terminal must return an error."
    );
    assert!(
        !folder.exists(),
        "A run that stops before the draw must make no folder for the store file."
    );
}

#[test]
fn the_options_store_file_and_state_dir_together_return_an_error() {
    let mut command = program();
    command
        .args(["--store-file", "/no/a.gz", "--state-dir", "/no/b"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "The program must report the fault.");
    assert!(
        message.contains("--store-file") && message.contains("--state-dir"),
        "The message must name both options. {message}"
    );
    assert!(
        out.stdout.is_empty(),
        "The program must write nothing to the output."
    );
}

/// Runs floc with the arguments, pipes both output streams, and returns what
/// the program wrote.
fn run_floc_with_arguments(arguments: &[&str]) -> Output {
    let mut command = floc();
    command
        .args(arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    run_with_limit(command)
}

/// The line of `--version` names the program that runs. ADR 0203 in
/// `docs/contributor/adr` records the rule.
#[test]
fn the_version_option_of_floc_writes_floc_and_the_version() {
    let out = run_floc_with_arguments(&["--version"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("floc "), "The text is wrong. {text}");
}

#[test]
fn the_help_option_of_floc_names_floc_and_its_dashboard() {
    let out = run_floc_with_arguments(&["--help"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.starts_with("floc shows the state of this machine"),
        "The text is wrong. {text}"
    );
    assert!(
        text.contains("\n    floc [OPTION] [--] [FILE]\n"),
        "The usage must name floc. {text}"
    );
}

#[test]
fn an_unknown_option_of_floc_returns_1_and_names_floc_help() {
    let out = run_floc_with_arguments(&["--colour"]);
    assert_eq!(out.status.code(), Some(1), "The program must return 1.");
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("--colour") && message.contains("Run floc --help"),
        "The message must name the option and floc --help. {message}"
    );
}

/// floc with no file shows the dashboard inside it, which reads this machine.
/// Its title bar starts with the title `floc` between two corners, and it
/// holds the load average. The status row holds the footprint of floc, and
/// the dialog asks whether to quit floc. ADR 0203 in `docs/contributor/adr`
/// records the rule.
#[test]
fn floc_with_no_file_starts_its_title_bar_with_floc() {
    let mut screen = Screen::start_command(floc(), 160, 30);
    let ticked = screen.after_a_tick();
    let rows = screen.rows(160, 30);
    screen.type_bytes(b"q");
    assert!(
        screen.draws_more_than(ticked, KEY_WAIT),
        "The key q must draw a frame."
    );
    thread::sleep(Duration::from_millis(300));
    let asked = screen.rows(160, 30);
    screen.stop();
    assert!(
        asked
            .iter()
            .any(|row| row.contains("Do you want to quit floc?") && row.contains('│')),
        "The dialog of floc must name floc. {asked:?}"
    );
    assert!(
        rows[0].starts_with("─╮floc╭─╮now-2m to now╭─"),
        "The title bar must start with floc. Row: {:?}",
        rows[0]
    );
    assert!(
        rows[0].contains("load "),
        "The dashboard of floc reads this machine, so the bar holds the load. Row: {:?}",
        rows[0]
    );
    assert!(
        rows[29].contains("floc footprint: cpu "),
        "The status row must hold the footprint of floc. Row: {:?}",
        rows[29]
    );
}

/// thunderbox with no file shows the dashboard inside it, which reads the data
/// source testdata alone. Its title bar starts with the title `thunderbox`,
/// and it holds no load average. The status row holds no footprint, because
/// the dashboard reads no data of this machine. ADR 0203 in
/// `docs/contributor/adr` records the rule.
#[test]
fn thunderbox_with_no_file_shows_no_data_of_this_machine() {
    let mut screen = Screen::start_command(program(), 160, 30);
    screen.after_a_tick();
    let rows = screen.rows(160, 30);
    screen.stop();
    assert!(
        rows[0].starts_with("─╮thunderbox╭─╮now-2m to now╭─"),
        "The title bar must start with thunderbox. Row: {:?}",
        rows[0]
    );
    assert!(
        !rows[0].contains("load "),
        "The bar must hold no load average. Row: {:?}",
        rows[0]
    );
    assert!(
        !rows[29].contains("footprint"),
        "The status row must hold no footprint. Row: {:?}",
        rows[29]
    );
    assert!(
        rows[1].contains("timeseries: random_walk"),
        "The first panel must show the test data. Row: {:?}",
        rows[1]
    );
}

/// floc keeps the folder of the store file of thunderbox, and it reads the
/// variables `THUNDERBOX_NO_STORE` and `THUNDERBOX_STATE_DIR`. ADR 0203 in
/// `docs/contributor/adr` records the decision of the owner of the project.
#[test]
fn floc_writes_the_samples_into_the_folder_of_the_variable_of_thunderbox() {
    let folder = state_folder("floc");
    let folder_text = folder.to_string_lossy().into_owned();
    let mut command = floc();
    command.envs([
        ("THUNDERBOX_NO_STORE", "0"),
        ("THUNDERBOX_STATE_DIR", folder_text.as_str()),
    ]);
    let mut screen = Screen::start_command(command, 120, 30);
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The program must draw a first frame."
    );
    // The data source takes its first sample about one second after the start.
    thread::sleep(Duration::from_secs(2));
    screen.stop();
    let names = names_in(&folder);
    let holds = holds_the_day_files(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        holds,
        "floc must write the samples into the folder of the variable. {names:?}"
    );
}

#[test]
fn floc_with_the_variable_no_store_writes_no_store_file() {
    let folder = state_folder("floc-no-store");
    let folder_text = folder.to_string_lossy().into_owned();
    let mut command = floc();
    command.envs([
        ("THUNDERBOX_NO_STORE", "1"),
        ("THUNDERBOX_STATE_DIR", folder_text.as_str()),
    ]);
    let mut screen = Screen::start_command(command, 120, 30);
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The program must draw a first frame."
    );
    let bytes = screen.stop();
    assert_restored(&bytes);
    let exists = folder.exists();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        !exists,
        "The variable THUNDERBOX_NO_STORE must keep floc from the folder."
    );
}

// The tests of the logger. ADR 0219 in `docs/contributor/adr` records the
// rules.

/// The start of the line that the logger writes when it takes the store
/// file.
const LOGGER_KEEPS: &str = "The logger keeps the samples of this machine in";

/// The start of the line that the logger writes when it gives the store
/// file to a dashboard program.
const LOGGER_GAVE: &str = "A dashboard program asked for the store file.";

/// A logger that runs as a child of the test.
struct Logging {
    child: std::process::Child,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Logging {
    /// Starts floc with the option `--log` on the folder `folder`.
    fn start(folder: &std::path::Path) -> Self {
        let mut command = floc();
        command
            .env("THUNDERBOX_NO_STORE", "0")
            .arg("--log")
            .arg("--state-dir")
            .arg(folder)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .expect("The test must be able to run the program.");
        drop(command);
        let lines = Arc::new(Mutex::new(Vec::new()));
        let stream = child.stderr.take().expect("The child has a pipe.");
        {
            let lines = Arc::clone(&lines);
            thread::spawn(move || {
                use std::io::BufRead;
                for line in std::io::BufReader::new(stream).lines() {
                    let Ok(line) = line else { return };
                    lines.lock().unwrap().push(line);
                }
            });
        }
        Self { child, lines }
    }

    /// Returns each line that holds `text`.
    fn lines_with(&self, text: &str) -> Vec<String> {
        let lines = self.lines.lock().unwrap();
        lines
            .iter()
            .filter(|line| line.contains(text))
            .cloned()
            .collect()
    }

    /// Waits until the logger wrote `count` lines that hold `text`.
    ///
    /// # Panics
    ///
    /// Panics when the lines do not come within `LIMIT`.
    fn wait_for(&self, text: &str, count: usize) {
        let start = Instant::now();
        while self.lines_with(text).len() < count {
            assert!(
                start.elapsed() < LIMIT,
                "The logger must write {count} lines that hold {text:?}. It wrote {:#?}.",
                self.lines.lock().unwrap()
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Sends the signal `SIGTERM` to the logger, and returns its status.
    ///
    /// # Panics
    ///
    /// Panics when the logger does not end within `LIMIT`.
    fn end(&mut self) -> std::process::ExitStatus {
        let pid = rustix::process::Pid::from_child(&self.child);
        rustix::process::kill_process(pid, rustix::process::Signal::TERM)
            .expect("The test must be able to send the signal.");
        let start = Instant::now();
        loop {
            if let Some(status) = self
                .child
                .try_wait()
                .expect("The test must be able to wait for the program.")
            {
                return status;
            }
            assert!(
                start.elapsed() < LIMIT,
                "The logger must end after the signal."
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Logging {
    fn drop(&mut self) {
        // The test ends only the process that it started.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_logger_writes_the_samples_at_the_signal_term_and_returns_0() {
    let folder = state_folder("log-term");
    let mut found = Vec::new();
    // A logger takes its first sample about one second after its start. A machine
    // under load can need more time, so each try waits longer.
    for seconds in [2, 4, 8, 16] {
        let mut logging = Logging::start(&folder);
        logging.wait_for(LOGGER_KEEPS, 1);
        thread::sleep(Duration::from_secs(seconds));
        let before = day_files_in(&folder);
        let status = logging.end();
        found = names_in(&folder);
        assert_eq!(
            before,
            Vec::<String>::new(),
            "The logger writes each 60 seconds, so no file stands there before its stop."
        );
        assert_eq!(
            status.code(),
            Some(0),
            "A service manager must read the stop by a signal as a correct stop."
        );
        if !day_files_in(&folder).is_empty() {
            break;
        }
    }
    let files = day_files_in(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        !files.is_empty(),
        "The signal must make the logger write its samples. {found:?}"
    );
    assert!(
        !found.iter().any(|name| name.ends_with(".tmp")),
        "The stop must leave no temporary file. {found:?}"
    );
}

#[test]
fn a_dashboard_takes_the_store_file_from_the_logger_and_the_logger_takes_it_again() {
    let folder = state_folder("log-handoff");
    let folder_text = folder.to_string_lossy().into_owned();
    let mut logging = Logging::start(&folder);
    logging.wait_for(LOGGER_KEEPS, 1);

    let mut command = floc();
    command.envs([
        ("THUNDERBOX_NO_STORE", "0"),
        ("THUNDERBOX_STATE_DIR", folder_text.as_str()),
    ]);
    let mut screen = Screen::start_command(command, 120, 30);
    assert!(
        screen.draws_more_than(0, LIMIT),
        "The dashboard must draw a first frame while a logger runs."
    );
    logging.wait_for(LOGGER_GAVE, 1);
    let rows = screen.rows(120, 30);
    let taken_early = logging.lines_with(LOGGER_KEEPS).len();
    screen.stop();
    logging.wait_for(LOGGER_KEEPS, 2);
    let again = logging.lines_with(LOGGER_KEEPS)[1].clone();
    let status = logging.end();
    let _ = std::fs::remove_dir_all(&folder);

    assert!(
        !rows[29].contains("Another program writes the store file"),
        "The dashboard must get the store file from the logger. {rows:#?}"
    );
    assert_eq!(
        taken_early, 1,
        "The logger must not take the store file while the dashboard runs."
    );
    let read: usize = again
        .split("It read ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("The line must hold the count of the samples. {again}"));
    assert!(
        read > 0,
        "The logger must read the samples that the dashboard saved. {again}"
    );
    assert_eq!(status.code(), Some(0));
}

#[test]
fn a_logger_with_no_store_file_returns_1_and_makes_no_folder() {
    let folder = state_folder("log-off");
    for (value, option) in [("1", None), ("0", Some("--no-store"))] {
        let mut command = floc();
        command
            .env("THUNDERBOX_NO_STORE", value)
            .arg("--log")
            .arg("--state-dir")
            .arg(&folder)
            .args(option)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let out = run_with_limit(command);
        let message = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(1), "{message}");
        assert!(
            message.contains(
                "The logger needs the store file. Remove the option --no-store and the \
                 variable THUNDERBOX_NO_STORE."
            ),
            "The message must name the fault. {message}"
        );
        assert!(
            !folder.exists(),
            "A logger that does not start must make no folder."
        );
    }
}

#[test]
fn the_option_record_with_a_dashboard_file_returns_1_and_names_both() {
    let out = run_with_arguments(["--log", "board.toml"]);
    let message = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(1), "{message}");
    assert!(
        message.contains(
            "The command line holds the option --log and the file board.toml. That option \
             shows no dashboard."
        ),
        "{message}"
    );
}

#[test]
fn the_option_service_file_writes_a_file_that_starts_this_program_as_a_logger() {
    let folder = state_folder("service-file");
    let mut command = floc();
    command
        .env("THUNDERBOX_NO_STORE", "0")
        .arg("--service-file")
        .arg("--state-dir")
        .arg(&folder)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = run_with_limit(command);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let program = std::fs::canonicalize(env!("CARGO_BIN_EXE_floc"))
        .expect("The program of the test must exist.");
    let named = text
        .lines()
        .find(|line| line.contains("/floc"))
        .unwrap_or_else(|| panic!("The file must name the program. {text}"));
    let start = named.find('/').expect("The path must be absolute.");
    let end = named.rfind("floc").expect("The line names floc.") + "floc".len();
    assert_eq!(
        std::fs::canonicalize(&named[start..end]).ok(),
        Some(program),
        "The file must name the program that wrote it. {named}"
    );
    for part in ["--log", "--state-dir", &*folder.to_string_lossy()] {
        assert!(text.contains(part), "The file must hold {part}. {text}");
    }
    let mark = if cfg!(target_os = "macos") {
        "<key>Label</key>"
    } else {
        "[Service]"
    };
    assert!(
        text.contains(mark),
        "The file must be the file of this system. {text}"
    );
    assert!(
        !folder.exists(),
        "The option must make no folder and no file."
    );
}
