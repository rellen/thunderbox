//! The signals that stop the program.
//!
//! A signal that ends the process at once leaves the terminal in raw mode and
//! on the alternate screen. The program therefore registers a handler for each
//! signal of [`STOP_SIGNALS`] before it changes the terminal. The handler sets a
//! flag and does nothing else. The draw loop reads the flags on each wake. A
//! flag ends the loop on the same path as a key that stops the program, so the
//! program restores the terminal. ADR 0151 in `docs/contributor/adr` records
//! the decision.
//!
//! A system that is not Unix has no such signals. The program registers no
//! handler there, and it behaves as it did before.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The signals that stop the program, in the order that [`Signals::seen`]
/// reads them.
///
/// The list holds four signals:
///
/// - `SIGHUP` comes from a terminal that closes.
/// - `SIGINT` and `SIGQUIT` come from the command `kill`.
/// - `SIGTERM` comes from the command `kill` and from a tool that restarts the
///   program.
#[cfg(unix)]
const STOP_SIGNALS: [i32; 4] = [
    signal_hook::consts::SIGHUP,
    signal_hook::consts::SIGINT,
    signal_hook::consts::SIGQUIT,
    signal_hook::consts::SIGTERM,
];

/// Returns the code that the program returns after it stops for a signal.
///
/// The code is 128 plus the number of the signal, as a shell reports a process
/// that a signal ended. A script can then tell a signal from a stop by a key,
/// which returns 0.
pub fn exit_code_of(signal: i32) -> i32 {
    128 + signal
}

/// The flags that the handlers of the stop signals set.
///
/// A flag holds `true` after the first signal of its kind.
pub struct Signals {
    flags: Vec<(i32, Arc<AtomicBool>)>,
}

impl Signals {
    /// Registers a handler for each signal of [`STOP_SIGNALS`].
    ///
    /// The first signal of a kind sets the flag of that kind. A second signal
    /// of the same kind, while the flag holds `true`, ends the process at once
    /// with the code of [`exit_code_of`]. A program that hangs while it exits
    /// can therefore still stop. The function registers the rule of the second
    /// signal first, because the first signal must not trigger it.
    ///
    /// On a system that is not Unix, the function registers nothing.
    ///
    /// # Errors
    ///
    /// Returns an error when the system refuses a handler.
    #[cfg(unix)]
    pub fn register() -> io::Result<Self> {
        let mut flags = Vec::new();
        for number in STOP_SIGNALS {
            let flag = Arc::new(AtomicBool::new(false));
            signal_hook::flag::register_conditional_shutdown(
                number,
                exit_code_of(number),
                Arc::clone(&flag),
            )?;
            signal_hook::flag::register(number, Arc::clone(&flag))?;
            flags.push((number, flag));
        }
        Ok(Self { flags })
    }

    /// Registers nothing, because this system has no stop signal.
    ///
    /// # Errors
    ///
    /// This function never returns an error.
    #[cfg(not(unix))]
    pub fn register() -> io::Result<Self> {
        Ok(Self { flags: Vec::new() })
    }

    /// Returns the number of the first signal that came, or `None`.
    ///
    /// The function reads the signals in the order of [`STOP_SIGNALS`].
    pub fn seen(&self) -> Option<i32> {
        self.flags
            .iter()
            .find(|(_, flag)| flag.load(Ordering::SeqCst))
            .map(|(number, _)| *number)
    }

    /// Makes flags that no handler sets, for the tests.
    #[cfg(test)]
    fn from_flags(numbers: &[i32]) -> Self {
        Self {
            flags: numbers
                .iter()
                .map(|number| (*number, Arc::new(AtomicBool::new(false))))
                .collect(),
        }
    }

    /// Sets the flag of a signal, as its handler does, for the tests.
    #[cfg(test)]
    fn set(&self, number: i32) {
        for (own, flag) in &self.flags {
            if *own == number {
                flag.store(true, Ordering::SeqCst);
            }
        }
    }
}

/// Returns the code with which the program ends after this wake, or `None`
/// when the loop goes on.
///
/// A signal that came ends the loop with the code of that signal. The stop key
/// ends the loop with 0. A signal wins when both come in one wake, because the
/// script that sent the signal must read its code.
pub fn end_of_wake(key_stops: bool, signals: &Signals) -> Option<i32> {
    signals.seen().map(exit_code_of).or(key_stops.then_some(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HUP: i32 = 1;
    const INT: i32 = 2;
    const QUIT: i32 = 3;
    const TERM: i32 = 15;

    #[test]
    fn a_signal_returns_128_plus_its_number() {
        assert_eq!(exit_code_of(HUP), 129);
        assert_eq!(exit_code_of(INT), 130);
        assert_eq!(exit_code_of(QUIT), 131);
        assert_eq!(exit_code_of(TERM), 143);
    }

    #[test]
    fn no_flag_set_means_no_signal_seen() {
        let signals = Signals::from_flags(&[HUP, INT, QUIT, TERM]);
        assert_eq!(signals.seen(), None, "No signal came.");
    }

    #[test]
    fn a_flag_set_names_its_signal() {
        for number in [HUP, INT, QUIT, TERM] {
            let signals = Signals::from_flags(&[HUP, INT, QUIT, TERM]);
            signals.set(number);
            assert_eq!(signals.seen(), Some(number));
        }
    }

    #[test]
    fn two_flags_set_name_the_first_signal_of_the_list() {
        let signals = Signals::from_flags(&[HUP, INT, QUIT, TERM]);
        signals.set(TERM);
        signals.set(INT);
        assert_eq!(signals.seen(), Some(INT));
    }

    #[test]
    fn a_wake_with_no_key_and_no_signal_goes_on() {
        let signals = Signals::from_flags(&[TERM]);
        assert_eq!(end_of_wake(false, &signals), None);
    }

    #[test]
    fn a_wake_with_the_stop_key_ends_the_loop_with_code_0() {
        let signals = Signals::from_flags(&[TERM]);
        assert_eq!(end_of_wake(true, &signals), Some(0));
    }

    #[test]
    fn a_wake_with_a_signal_ends_the_loop_with_the_code_of_the_signal() {
        let signals = Signals::from_flags(&[HUP, TERM]);
        signals.set(TERM);
        assert_eq!(end_of_wake(false, &signals), Some(143));
    }

    #[test]
    fn a_signal_wins_over_the_stop_key_in_the_same_wake() {
        let signals = Signals::from_flags(&[TERM]);
        signals.set(TERM);
        assert_eq!(end_of_wake(true, &signals), Some(143));
    }
}
