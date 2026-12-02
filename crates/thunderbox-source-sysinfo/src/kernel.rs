//! The numbers that only the kernel of Linux gives: the swap traffic and the
//! memory pressure.
//!
//! The parsers and the rate rule read no machine, so a test gives them made-up
//! text. The function [`read`] reads the files, and it reads them on Linux
//! only. Every other system gets no numbers from it, so a query of these
//! signals returns an empty series there and no error. ADR 0144 in
//! `docs/contributor/adr` records the rules.

use thunderbox_core::Timestamp;

/// The counters of the pages that the kernel moved to the swap area and from
/// it. The kernel counts them from the start of the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwapCounters {
    /// The pages that the kernel read from the swap area (`pswpin`).
    pub pages_in: u64,
    /// The pages that the kernel wrote to the swap area (`pswpout`).
    pub pages_out: u64,
}

/// The numbers that one read of the kernel gives.
///
/// A field is `None` when the system gives no such number.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KernelNumbers {
    /// The counters of the swap traffic.
    pub swap: Option<SwapCounters>,
    /// The share of time, in percent, in which at least one task waited for
    /// memory. The mean of the last 10 seconds.
    pub pressure: Option<f64>,
}

/// Returns the counters of the swap traffic, from the text of `/proc/vmstat`.
///
/// Each line of the file holds a name and a number. The function returns
/// `None` when the text lacks `pswpin` or `pswpout`, or when one of them is
/// not a whole number.
// Only the version of `read` for Linux calls this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_vmstat(text: &str) -> Option<SwapCounters> {
    let mut pages_in = None;
    let mut pages_out = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(value)) = (parts.next(), parts.next()) else {
            continue;
        };
        match name {
            "pswpin" => pages_in = Some(value.parse::<u64>().ok()?),
            "pswpout" => pages_out = Some(value.parse::<u64>().ok()?),
            _ => {}
        }
    }
    Some(SwapCounters {
        pages_in: pages_in?,
        pages_out: pages_out?,
    })
}

/// Returns the pressure of the memory, from the text of `/proc/pressure/memory`.
///
/// The value is the field `avg10` of the line `some`, in percent. The function
/// cuts a value to the range 0 to 100. It returns `None` when the text holds no
/// such field, or when the field is not a finite number.
// Only the version of `read` for Linux calls this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_pressure(text: &str) -> Option<f64> {
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        if fields.next() != Some("some") {
            continue;
        }
        for field in fields {
            if let Some(value) = field.strip_prefix("avg10=") {
                let number: f64 = value.parse().ok()?;
                return number.is_finite().then(|| number.clamp(0.0, 100.0));
            }
        }
        return None;
    }
    None
}

/// Returns the bytes in each second that moved into and out of the swap area,
/// between two reads of the counters.
///
/// The function returns `None` when there is no earlier read, when the time did
/// not move forward, and when a counter went back. A counter goes back after a
/// restart of the machine.
pub fn swap_rate(
    last: Option<(Timestamp, SwapCounters)>,
    now: (Timestamp, SwapCounters),
    page_size: u64,
) -> Option<(f64, f64)> {
    let (last_at, before) = last?;
    let (at, after) = now;
    let seconds = at.saturating_sub(last_at) as f64 / 1000.0;
    if seconds <= 0.0 {
        return None;
    }
    let pages_in = after.pages_in.checked_sub(before.pages_in)?;
    let pages_out = after.pages_out.checked_sub(before.pages_out)?;
    let bytes = page_size as f64;
    Some((
        pages_in as f64 * bytes / seconds,
        pages_out as f64 * bytes / seconds,
    ))
}

/// Returns the size of a memory page of this system, in bytes.
///
/// The function calls the safe function `page_size` of the crate `rustix`. The
/// size is 4096 bytes on most machines, and it is larger on some machines with
/// an Arm processor.
pub fn page_size() -> u64 {
    rustix::param::page_size() as u64
}

/// Reads the kernel. Linux gives the numbers, and no other system does.
#[cfg(target_os = "linux")]
pub fn read() -> KernelNumbers {
    KernelNumbers {
        swap: std::fs::read_to_string("/proc/vmstat")
            .ok()
            .and_then(|text| parse_vmstat(&text)),
        pressure: std::fs::read_to_string("/proc/pressure/memory")
            .ok()
            .and_then(|text| parse_pressure(&text)),
    }
}

/// Reads the kernel. Linux gives the numbers, and no other system does.
#[cfg(not(target_os = "linux"))]
pub fn read() -> KernelNumbers {
    KernelNumbers::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VMSTAT: &str = "nr_free_pages 1000\npgpgin 42\npswpin 300\npswpout 50\npgfault 9\n";

    #[test]
    fn a_normal_text_of_vmstat_gives_both_counters() {
        assert_eq!(
            parse_vmstat(VMSTAT),
            Some(SwapCounters {
                pages_in: 300,
                pages_out: 50
            })
        );
    }

    #[test]
    fn the_order_of_the_lines_of_vmstat_does_not_matter() {
        let text = "pswpout 7\nother 1\npswpin 5\n";
        assert_eq!(
            parse_vmstat(text),
            Some(SwapCounters {
                pages_in: 5,
                pages_out: 7
            })
        );
    }

    #[test]
    fn a_text_of_vmstat_with_a_missing_counter_gives_nothing() {
        assert_eq!(parse_vmstat("pswpin 5\npgfault 1\n"), None);
        assert_eq!(parse_vmstat("pswpout 5\n"), None);
        assert_eq!(parse_vmstat("pgfault 1\n"), None);
        assert_eq!(parse_vmstat(""), None);
    }

    #[test]
    fn a_name_that_only_starts_like_a_counter_is_not_a_counter() {
        assert_eq!(parse_vmstat("pswpin_extra 5\npswpout 6\n"), None);
        assert_eq!(parse_vmstat("xpswpin 5\npswpout 6\n"), None);
    }

    #[test]
    fn a_text_of_vmstat_that_is_not_numbers_gives_nothing() {
        assert_eq!(parse_vmstat("pswpin many\npswpout 5\n"), None);
        assert_eq!(parse_vmstat("pswpin 5\npswpout -3\n"), None);
        assert_eq!(parse_vmstat("pswpin 5\npswpout 1.5\n"), None);
        assert_eq!(parse_vmstat("pswpin 5\npswpout\n"), None);
        assert_eq!(
            parse_vmstat("pswpin 99999999999999999999999\npswpout 5\n"),
            None
        );
        assert_eq!(parse_vmstat("not a file of the kernel"), None);
    }

    const PRESSURE: &str = "some avg10=1.25 avg60=0.50 avg300=0.10 total=123456\n\
                            full avg10=0.75 avg60=0.20 avg300=0.05 total=654321\n";

    #[test]
    fn a_normal_text_of_pressure_gives_the_some_avg10_value() {
        assert_eq!(parse_pressure(PRESSURE), Some(1.25));
    }

    #[test]
    fn the_pressure_does_not_take_the_full_line() {
        let text =
            "full avg10=9.00 avg60=0 avg300=0 total=1\nsome avg10=2.00 avg60=0 avg300=0 total=1\n";
        assert_eq!(parse_pressure(text), Some(2.0));
        assert_eq!(
            parse_pressure("full avg10=9.00 avg60=0 avg300=0 total=1\n"),
            None
        );
    }

    #[test]
    fn the_pressure_does_not_depend_on_the_place_of_the_field() {
        assert_eq!(
            parse_pressure("some total=5 avg300=1.0 avg60=2.0 avg10=3.5\n"),
            Some(3.5)
        );
    }

    #[test]
    fn a_text_of_pressure_with_a_missing_field_gives_nothing() {
        assert_eq!(
            parse_pressure("some avg60=0.50 avg300=0.10 total=1\n"),
            None
        );
        assert_eq!(parse_pressure("some\n"), None);
        assert_eq!(parse_pressure(""), None);
    }

    #[test]
    fn a_text_of_pressure_that_is_not_numbers_gives_nothing() {
        assert_eq!(
            parse_pressure("some avg10=high avg60=0 avg300=0 total=1\n"),
            None
        );
        assert_eq!(parse_pressure("some avg10= avg60=0\n"), None);
        assert_eq!(parse_pressure("some avg10=NaN avg60=0\n"), None);
        assert_eq!(parse_pressure("some avg10=inf avg60=0\n"), None);
        assert_eq!(parse_pressure("no such file"), None);
    }

    #[test]
    fn a_pressure_outside_the_range_is_cut_to_the_range() {
        assert_eq!(parse_pressure("some avg10=250.0 avg60=0\n"), Some(100.0));
        assert_eq!(parse_pressure("some avg10=-4.0 avg60=0\n"), Some(0.0));
    }

    const PAGE: u64 = 4096;

    fn counters(pages_in: u64, pages_out: u64) -> SwapCounters {
        SwapCounters {
            pages_in,
            pages_out,
        }
    }

    #[test]
    fn the_first_sample_gives_no_rate() {
        assert_eq!(swap_rate(None, (1_000, counters(300, 50)), PAGE), None);
    }

    #[test]
    fn two_counters_give_the_bytes_of_each_second_times_the_page_size() {
        let rate = swap_rate(
            Some((1_000, counters(100, 10))),
            (3_000, counters(300, 50)),
            PAGE,
        );
        // 200 pages in 2 s, and 40 pages in 2 s.
        assert_eq!(rate, Some((200.0 * 4096.0 / 2.0, 40.0 * 4096.0 / 2.0)));
    }

    #[test]
    fn a_rate_uses_the_page_size_that_the_caller_gives() {
        let rate = swap_rate(Some((0, counters(0, 0))), (1_000, counters(1, 2)), 65_536);
        assert_eq!(rate, Some((65_536.0, 131_072.0)));
    }

    #[test]
    fn counters_that_did_not_change_give_a_rate_of_zero() {
        let rate = swap_rate(Some((1_000, counters(5, 5))), (2_000, counters(5, 5)), PAGE);
        assert_eq!(rate, Some((0.0, 0.0)));
    }

    #[test]
    fn a_counter_that_goes_back_gives_no_rate() {
        // The machine restarted between the two reads.
        assert_eq!(
            swap_rate(
                Some((1_000, counters(900, 10))),
                (2_000, counters(3, 20)),
                PAGE
            ),
            None
        );
        assert_eq!(
            swap_rate(
                Some((1_000, counters(10, 900))),
                (2_000, counters(20, 3)),
                PAGE
            ),
            None
        );
    }

    #[test]
    fn a_time_that_does_not_move_forward_gives_no_rate() {
        assert_eq!(
            swap_rate(Some((2_000, counters(1, 1))), (2_000, counters(9, 9)), PAGE),
            None
        );
        assert_eq!(
            swap_rate(Some((2_000, counters(1, 1))), (1_000, counters(9, 9)), PAGE),
            None
        );
    }

    #[test]
    fn a_rate_at_the_limits_of_the_number_does_not_panic() {
        let big = counters(u64::MAX, u64::MAX);
        for last in [i64::MIN, 0, i64::MAX] {
            for now in [i64::MIN, 0, i64::MAX] {
                let _ = swap_rate(Some((last, counters(0, 0))), (now, big), u64::MAX);
            }
        }
    }

    #[test]
    fn the_page_size_is_a_power_of_two_of_one_kibibyte_or_more() {
        let size = page_size();
        assert!(size >= 1024 && size.is_power_of_two(), "{size}");
    }

    /// The function that the cfg selects gives nothing on a system that is not
    /// Linux.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn a_system_that_is_not_linux_gives_no_kernel_numbers() {
        assert_eq!(read(), KernelNumbers::default());
    }

    /// A Linux machine can lack the files, so this test states only that the
    /// read returns.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_read_of_linux_returns_whatever_the_files_hold() {
        let _ = read();
    }
}
