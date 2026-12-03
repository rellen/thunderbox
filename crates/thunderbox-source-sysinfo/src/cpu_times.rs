//! The time of the processor in user code and in system code, and the rules
//! that turn two reads of it into two shares.
//!
//! The kernel counts the time of the processor in ticks since the start of the
//! machine. A share of the last seconds is the difference of two counts, and the
//! first read gives no share. The parsers and the rules here read no machine, so
//! a test gives them made-up text and made-up counts. ADR 0150 in
//! `docs/contributor/adr` records the rules.

/// The ticks of the processor at one moment, summed over every core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    /// The ticks in user code.
    pub user: u64,
    /// The ticks in system code.
    pub system: u64,
    /// The ticks in every state, with the idle ticks.
    pub total: u64,
}

/// Returns the sum of the numbers, or `None` when the sum is too large.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn sum(parts: &[u64]) -> Option<u64> {
    parts
        .iter()
        .try_fold(0u64, |sum, part| sum.checked_add(*part))
}

/// Reads the line `cpu` of the text of `/proc/stat`.
///
/// The line holds the fields `user`, `nice`, `system`, `idle`, `iowait`, `irq`,
/// `softirq`, `steal`, `guest`, and `guest_nice`, in this order. The rules are:
///
/// - the user ticks are `user + nice`;
/// - the system ticks are `system + irq + softirq`;
/// - the total ticks are the sum of the first eight fields. The kernel already
///   counts `guest` in `user` and `guest_nice` in `nice`, so the total leaves
///   them out;
/// - a field after `idle` that an old kernel does not write counts as 0.
///
/// The function returns `None` in three cases:
///
/// - the text has no line `cpu`;
/// - the line has fewer than four fields;
/// - a field is not a whole number.
///
/// The lines `cpu0` and later describe one core each, and the function ignores
/// them.
// Only the version of `read` for Linux calls this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_stat(text: &str) -> Option<CpuTimes> {
    let line = text
        .lines()
        .find(|line| line.split_whitespace().next() == Some("cpu"))?;
    let mut fields = [0u64; 10];
    let mut count = 0;
    for (index, word) in line.split_whitespace().skip(1).take(10).enumerate() {
        fields[index] = word.parse().ok()?;
        count += 1;
    }
    if count < 4 {
        return None;
    }
    let [
        user,
        nice,
        system,
        idle,
        iowait,
        irq,
        softirq,
        steal,
        _guest,
        _guest_nice,
    ] = fields;
    Some(CpuTimes {
        user: sum(&[user, nice])?,
        system: sum(&[system, irq, softirq])?,
        total: sum(&[user, nice, system, idle, iowait, irq, softirq, steal])?,
    })
}

/// Returns the times from the ticks that `host_processor_info` gives on macOS.
///
/// The array holds four numbers for each core, in this order: user, system,
/// idle, and nice. The user ticks are `user + nice`, and the system ticks are
/// `system`. The function sums the cores. It ignores a last group that holds
/// fewer than four numbers.
// Only the version of `read_cpu` for macOS calls this function. Its tests run on every system.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn from_mac_ticks(ticks: &[u32]) -> CpuTimes {
    let mut times = CpuTimes::default();
    let (cores, _rest) = ticks.as_chunks::<4>();
    for core in cores {
        let [user, system, idle, nice] = core.map(u64::from);
        times.user = times.user.saturating_add(user + nice);
        times.system = times.system.saturating_add(system);
        times.total = times.total.saturating_add(user + system + idle + nice);
    }
    times
}

/// Returns the user share and the system share between two reads, in percent of
/// the whole machine.
///
/// The function returns `None` in three cases:
///
/// - a count went back;
/// - the total did not grow;
/// - the user ticks and the system ticks together grew more than the total.
///
/// A count goes back when the machine restarts. On macOS it also goes back when
/// the counter of one core wraps.
pub fn cpu_shares(last: CpuTimes, now: CpuTimes) -> Option<(f64, f64)> {
    let total = now.total.checked_sub(last.total)?;
    let user = now.user.checked_sub(last.user)?;
    let system = now.system.checked_sub(last.system)?;
    if total == 0 || user.checked_add(system)? > total {
        return None;
    }
    let share = |part: u64| part as f64 / total as f64 * 100.0;
    Some((share(user), share(system)))
}

/// Reads the processor times of this machine. Linux reads the file
/// `/proc/stat`.
#[cfg(target_os = "linux")]
pub fn read() -> Option<CpuTimes> {
    parse_stat(&std::fs::read_to_string("/proc/stat").ok()?)
}

/// Reads the processor times of this machine. macOS reads them through the
/// module `macos_vm`.
#[cfg(target_os = "macos")]
pub fn read() -> Option<CpuTimes> {
    crate::macos_vm::read_cpu().ok()
}

/// Reads the processor times of this machine. This system gives none.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn read() -> Option<CpuTimes> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAT: &str = "cpu  100 20 50 1000 30 5 7 3 40 10\n\
                        cpu0 50 10 25 500 15 2 3 1 20 5\n\
                        cpu1 50 10 25 500 15 3 4 2 20 5\n\
                        intr 12345\nctxt 999\n";

    #[test]
    fn the_user_ticks_are_user_plus_nice() {
        assert_eq!(parse_stat(STAT).unwrap().user, 120);
    }

    #[test]
    fn the_system_ticks_are_system_plus_irq_plus_softirq() {
        assert_eq!(parse_stat(STAT).unwrap().system, 50 + 5 + 7);
    }

    #[test]
    fn the_total_leaves_out_guest_and_guest_nice() {
        // user 100, nice 20, system 50, idle 1000, iowait 30, irq 5, softirq 7,
        // steal 3. The fields guest 40 and guest_nice 10 stand inside user and
        // nice already.
        assert_eq!(parse_stat(STAT).unwrap().total, 1215);
    }

    #[test]
    fn the_lines_of_single_cores_are_ignored() {
        let text = "cpu0 1 1 1 1\ncpu  10 0 5 85\n";
        assert_eq!(
            parse_stat(text),
            Some(CpuTimes {
                user: 10,
                system: 5,
                total: 100
            })
        );
        assert_eq!(parse_stat("cpu0 1 1 1 1\ncpu1 2 2 2 2\n"), None);
    }

    #[test]
    fn a_line_from_an_old_kernel_counts_the_missing_fields_as_zero() {
        assert_eq!(
            parse_stat("cpu 10 0 5 85\n"),
            Some(CpuTimes {
                user: 10,
                system: 5,
                total: 100
            })
        );
        assert_eq!(parse_stat("cpu 10 0 5 85 20 1\n").unwrap().total, 121);
    }

    #[test]
    fn a_line_with_fewer_than_four_fields_gives_nothing() {
        assert_eq!(parse_stat("cpu 10 0 5\n"), None);
        assert_eq!(parse_stat("cpu\n"), None);
        assert_eq!(parse_stat(""), None);
    }

    #[test]
    fn a_field_that_is_not_a_number_gives_nothing() {
        assert_eq!(parse_stat("cpu 10 x 5 85\n"), None);
        assert_eq!(parse_stat("cpu 10 0 5 85 -3\n"), None);
        assert_eq!(parse_stat("cpu 10 0 5 85 1.5\n"), None);
        assert_eq!(parse_stat("not a file of the kernel"), None);
    }

    #[test]
    fn fields_at_the_limit_of_the_number_give_nothing_and_do_not_panic() {
        let max = u64::MAX;
        assert_eq!(parse_stat(&format!("cpu {max} {max} 5 85\n")), None);
    }

    #[test]
    fn the_ticks_of_macos_sum_the_cores_and_add_nice_to_user() {
        // Two cores. Each group holds user, system, idle, and nice.
        let ticks = [10, 4, 80, 2, 20, 6, 60, 4];
        assert_eq!(
            from_mac_ticks(&ticks),
            CpuTimes {
                user: 10 + 2 + 20 + 4,
                system: 4 + 6,
                total: 96 + 90
            }
        );
    }

    #[test]
    fn a_last_group_with_fewer_than_four_ticks_is_ignored() {
        assert_eq!(from_mac_ticks(&[1, 1, 1]), CpuTimes::default());
        assert_eq!(from_mac_ticks(&[1, 1, 1, 1, 9, 9]).total, 4);
    }

    #[test]
    fn the_ticks_at_the_limit_of_the_number_do_not_panic() {
        let _ = from_mac_ticks(&[u32::MAX; 16]);
    }

    fn times(user: u64, system: u64, total: u64) -> CpuTimes {
        CpuTimes {
            user,
            system,
            total,
        }
    }

    #[test]
    fn two_reads_give_the_user_share_and_the_system_share_of_the_difference() {
        let shares = cpu_shares(times(100, 50, 1000), times(130, 60, 1100));
        assert_eq!(shares, Some((30.0, 10.0)));
    }

    #[test]
    fn a_machine_that_did_nothing_gives_two_shares_of_zero() {
        assert_eq!(
            cpu_shares(times(1, 1, 10), times(1, 1, 20)),
            Some((0.0, 0.0))
        );
    }

    #[test]
    fn a_count_that_goes_back_gives_no_share() {
        assert_eq!(cpu_shares(times(100, 50, 1000), times(90, 60, 1100)), None);
        assert_eq!(cpu_shares(times(100, 50, 1000), times(130, 40, 1100)), None);
        assert_eq!(cpu_shares(times(100, 50, 1000), times(130, 60, 900)), None);
    }

    #[test]
    fn a_total_that_did_not_grow_gives_no_share() {
        assert_eq!(cpu_shares(times(1, 1, 10), times(1, 1, 10)), None);
    }

    #[test]
    fn user_and_system_that_grow_more_than_the_total_give_no_share() {
        assert_eq!(cpu_shares(times(0, 0, 0), times(80, 40, 100)), None);
    }

    #[test]
    fn the_sum_of_the_two_shares_never_exceeds_one_hundred() {
        for user in 0..=10u64 {
            for system in 0..=10u64 {
                if let Some((u, s)) = cpu_shares(times(0, 0, 0), times(user, system, 10)) {
                    assert!(u + s <= 100.0 + 1e-9, "{user} {system}");
                }
            }
        }
    }

    #[test]
    fn shares_at_the_limits_of_the_number_do_not_panic() {
        let big = times(u64::MAX, u64::MAX, u64::MAX);
        let _ = cpu_shares(times(0, 0, 0), big);
        let _ = cpu_shares(big, big);
    }

    /// A Linux machine can lack the file, so this test states only that the read
    /// returns. On macOS the real call gives times that grow.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn a_read_of_this_system_returns() {
        let _ = read();
    }
}
