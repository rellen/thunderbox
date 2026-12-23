//! The calls to the kernel of macOS that read the totals of each network
//! interface.
//!
//! This module and the modules `macos_vm`, `macos_procs`, and `macos_cores` are
//! the only places of the product code that hold `unsafe` code. Each `unsafe`
//! block holds one call, and a `SAFETY` comment states why that call is sound.
//! The functions here return plain values, and no type of the crate `libc`
//! leaves this module. The module `network_table` holds the rules that turn the
//! bytes of an entry into the totals of an interface. ADR 0207 in
//! `docs/contributor/adr` records the rules.

use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of};

use crate::network_table::{ENTRY_BYTES, NAME_BYTES, NetworkCalls, RECEIVED_AT, SENT_AT};

// The module `network_table` reads an entry as bytes, at fixed places. The
// crate `libc` 0.2.189 declares the structure `ifmibdata` of `<net/if_mib.h>`.
// These checks hold the places of the module against that structure.
const _: () = assert!(size_of::<libc::ifmibdata>() == ENTRY_BYTES);
const _: () = assert!(offset_of!(libc::ifmibdata, ifmd_name) == 0);
const _: () = assert!(libc::IFNAMSIZ == NAME_BYTES);
const _: () = assert!(
    offset_of!(libc::ifmibdata, ifmd_data) + offset_of!(libc::if_data64, ifi_ibytes) == RECEIVED_AT
);
const _: () = assert!(
    offset_of!(libc::ifmibdata, ifmd_data) + offset_of!(libc::if_data64, ifi_obytes) == SENT_AT
);

/// Returns the largest number that the kernel gave to an interface, with one
/// call `sysctl` and `IFMIB_IFCOUNT`.
///
/// The kernel names this number the count of the interfaces. An interface
/// that left the machine keeps its number, and the kernel then holds no
/// interface for that number. The numbers below this one can therefore hold
/// gaps. The function returns `None` when the call fails.
fn last_index() -> Option<u32> {
    let mut mib = [
        libc::CTL_NET,
        libc::PF_LINK,
        libc::NETLINK_GENERIC,
        libc::IFMIB_SYSTEM,
        libc::IFMIB_IFCOUNT,
    ];
    let mut count: u32 = 0;
    let mut bytes = size_of::<u32>();
    // SAFETY: `mib` holds 5 numbers, and the call reads 5. `count` is a whole
    // number of 4 bytes that lives to the end of this function, and `bytes`
    // states that size. The call writes at most `bytes` bytes into `count`,
    // and it writes the count of the written bytes into `bytes`.
    let code = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            5,
            (&raw mut count).cast::<c_void>(),
            &mut bytes,
            std::ptr::null_mut(),
            0,
        )
    };
    (code == 0 && bytes == size_of::<u32>()).then_some(count)
}

/// Writes the entry of the interface with the number `index` into `entry`,
/// with one call `sysctl` and `IFMIB_IFDATA`.
///
/// The entry holds the totals in 64 bits, exactly as the kernel counts them.
/// The function returns `false` when the kernel holds no interface with that
/// number, and when the call fails.
fn entry(index: u32, entry: &mut [u8; ENTRY_BYTES]) -> bool {
    let Ok(index) = c_int::try_from(index) else {
        return false;
    };
    let mut mib = [
        libc::CTL_NET,
        libc::PF_LINK,
        libc::NETLINK_GENERIC,
        libc::IFMIB_IFDATA,
        index,
        libc::IFDATA_GENERAL,
    ];
    let mut bytes = ENTRY_BYTES;
    // SAFETY: `mib` holds 6 numbers, and the call reads 6. `entry` holds
    // `bytes` bytes, and `bytes` states that size. The kernel copies bytes
    // alone, so the place of the array in memory needs no alignment. The call
    // writes at most `bytes` bytes into `entry`, and it writes the count of the
    // written bytes into `bytes`.
    let code = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            6,
            entry.as_mut_ptr().cast::<c_void>(),
            &mut bytes,
            std::ptr::null_mut(),
            0,
        )
    };
    code == 0 && bytes == ENTRY_BYTES
}

/// The real calls to the kernel of this machine.
#[derive(Debug, Default)]
pub struct MacNetworkCalls;

impl NetworkCalls for MacNetworkCalls {
    fn last_index(&mut self) -> Option<u32> {
        last_index()
    }

    fn entry(&mut self, index: u32, bytes: &mut [u8; ENTRY_BYTES]) -> bool {
        entry(index, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network_table::read_interfaces;
    use std::ffi::CString;
    use std::time::Instant;
    use sysinfo::Networks;

    /// Returns the median time of `runs` calls of `work`, in milliseconds.
    fn median_ms(runs: usize, mut work: impl FnMut()) -> f64 {
        let mut times: Vec<f64> = (0..runs)
            .map(|_| {
                let start = Instant::now();
                work();
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[runs / 2]
    }

    #[test]
    fn the_largest_number_covers_each_interface_that_the_crate_sysinfo_names() {
        let last = last_index().expect("The call for the largest number must succeed.");
        let networks = Networks::new_with_refreshed_list();
        assert!(
            !networks.is_empty(),
            "A Mac holds at least the interface lo0."
        );
        for name in networks.keys() {
            let text = CString::new(name.as_str()).expect("A name holds no zero byte.");
            // SAFETY: `text` is a C string that lives to the end of this
            // statement. The call reads it and writes no memory of this
            // program.
            let index = unsafe { libc::if_nametoindex(text.as_ptr()) };
            assert!(
                index >= 1 && index <= last,
                "The interface {name} has the number {index}, and the largest number is {last}."
            );
        }
    }

    #[test]
    fn the_kernel_gives_no_entry_for_the_number_zero() {
        let mut bytes = [0u8; ENTRY_BYTES];
        assert!(!entry(0, &mut bytes), "No interface has the number 0.");
    }

    #[test]
    fn a_read_of_the_interfaces_takes_less_than_half_the_time_of_a_refresh_of_the_crate_sysinfo() {
        let mut networks = Networks::new_with_refreshed_list();
        let theirs = median_ms(21, || networks.refresh(true));
        let ours = median_ms(21, || {
            std::hint::black_box(read_interfaces(&mut MacNetworkCalls));
        });
        println!("One read of the network: sysinfo {theirs:.4} ms, own calls {ours:.4} ms.");
        assert!(
            ours * 2.0 < theirs,
            "The own calls must take less than half the time."
        );
    }
}
