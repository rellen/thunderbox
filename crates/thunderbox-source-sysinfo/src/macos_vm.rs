//! The call to the kernel of macOS that gives the memory statistics.
//!
//! This module is the only place of the product code that holds `unsafe`
//! code. Each `unsafe` block holds one call, and a `SAFETY` comment states why
//! that call is sound. The function [`read`] returns a plain structure of
//! numbers, and no type of the crate `libc` leaves this module. ADR 0148 in
//! `docs/contributor/adr` records the rule.

// The crate `libc` 0.2.189 marks `mach_host_self` and `mach_task_self_` as
// deprecated, and it names the crate `mach2` instead. That crate is a new package
// of `Cargo.lock`, and ADR 0148 does not take it. The two items still work.
#![allow(deprecated)]

use crate::vm_counts::VmCounts;

/// The code that a call of the kernel returns when it succeeds.
const KERN_SUCCESS: libc::kern_return_t = 0;

// The crate `libc` 0.2.189 declares `host_statistics64`, `mach_host_self`, and
// the structure `vm_statistics64`, and it declares no `mach_port_deallocate`.
// This is the smallest declaration of that one function. The system library
// that every program of macOS links holds it.
unsafe extern "C" {
    /// Releases one send right of a port in the task `task`.
    fn mach_port_deallocate(
        task: libc::mach_port_t,
        name: libc::mach_port_t,
    ) -> libc::kern_return_t;
}

/// Reads the memory statistics of the machine.
///
/// The function releases the port that it asks for on each call. A function
/// that keeps the port leaks one send right on each call.
///
/// # Errors
///
/// This function returns the code of the kernel when the call
/// `host_statistics64` fails.
pub fn read() -> Result<VmCounts, i32> {
    // SAFETY: `mach_host_self` takes no argument and returns a send right to the
    // port of this host. It reads no memory of this program. The function
    // releases the right below.
    let host = unsafe { libc::mach_host_self() };

    let mut stats = std::mem::MaybeUninit::<libc::vm_statistics64>::zeroed();
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: `host` is the port that the call above returned. `stats` is a
    // structure of whole numbers that lives to the end of this function.
    // `count` holds the size of `stats` in `integer_t` units, which is the
    // value `HOST_VM_INFO64_COUNT` that the flavor `HOST_VM_INFO64` expects. The
    // call writes at most `count` units into `stats`, and it updates `count`.
    let code = unsafe {
        libc::host_statistics64(
            host,
            libc::HOST_VM_INFO64,
            stats.as_mut_ptr().cast::<libc::integer_t>(),
            &mut count,
        )
    };

    // SAFETY: `mach_task_self_` is a static that the system library sets before
    // `main` runs, and this read copies one number. `host` is a send right that
    // `mach_host_self` gave to this task, and nothing else uses it after this
    // call.
    let released = unsafe { mach_port_deallocate(libc::mach_task_self_, host) };
    debug_assert_eq!(released, KERN_SUCCESS);

    if code != KERN_SUCCESS {
        return Err(code);
    }
    // SAFETY: `stats` holds zeros from the start, and the call above reported
    // success and wrote the structure. Every bit pattern is a valid value of a
    // structure of whole numbers.
    let stats = unsafe { stats.assume_init() };

    Ok(VmCounts {
        page_size: crate::kernel::page_size(),
        free: u64::from(stats.free_count),
        active: u64::from(stats.active_count),
        inactive: u64::from(stats.inactive_count),
        speculative: u64::from(stats.speculative_count),
        throttled: u64::from(stats.throttled_count),
        wired: u64::from(stats.wire_count),
        purgeable: u64::from(stats.purgeable_count),
        internal: u64::from(stats.internal_page_count),
        external: u64::from(stats.external_page_count),
        compressor: u64::from(stats.compressor_page_count),
        swapins: stats.swapins,
        swapouts: stats.swapouts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_call_gives_counts_that_the_machine_can_hold() {
        let counts = read().expect("The call must succeed on macOS.");
        let total = sysinfo::System::new_with_specifics(
            sysinfo::RefreshKind::nothing()
                .with_memory(sysinfo::MemoryRefreshKind::nothing().with_ram()),
        )
        .total_memory();
        assert!(counts.page_size >= 4096, "{}", counts.page_size);
        assert!(counts.wired > 0 && counts.free + counts.active > 0);
        assert!(
            counts.counted_pages().saturating_mul(counts.page_size) <= total,
            "The pages that stand in a category must fit in the memory."
        );
        assert!(counts.used_bytes() <= total, "The memory in use must fit.");
    }

    /// The crate `sysinfo` computes the memory in use with the same rule from the
    /// same call. The two numbers come from two calls, so they differ a little.
    #[test]
    fn the_memory_in_use_agrees_with_the_crate_sysinfo() {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        let counts = read().expect("The call must succeed on macOS.");
        let ours = counts.used_bytes() as f64;
        let theirs = system.used_memory() as f64;
        let total = system.total_memory() as f64;
        assert!(
            (ours - theirs).abs() < 0.1 * total,
            "The two rules disagree. ours {ours}, theirs {theirs}"
        );
    }

    #[test]
    fn a_second_call_succeeds_and_the_counters_do_not_go_back() {
        let first = read().expect("The first call must succeed.");
        let second = read().expect("The second call must succeed.");
        assert!(second.swapins >= first.swapins);
        assert!(second.swapouts >= first.swapouts);
    }

    // This is the smallest declaration of the function that counts the send
    // rights of a port. The test below needs it.
    unsafe extern "C" {
        fn mach_port_get_refs(
            task: libc::mach_port_t,
            name: libc::mach_port_t,
            right: u32,
            refs: *mut u32,
        ) -> libc::kern_return_t;
    }

    /// Returns the count of the send rights that this task holds for a port.
    fn send_rights(name: libc::mach_port_t) -> u32 {
        let mut refs = 0u32;
        // SAFETY: `mach_task_self_` is a static that the system library sets
        // before `main` runs. `name` is a port name of this task. The right 0 is
        // the send right, and `refs` is a number that lives to the end of this
        // function.
        let code = unsafe { mach_port_get_refs(libc::mach_task_self_, name, 0, &mut refs) };
        assert_eq!(code, KERN_SUCCESS);
        refs
    }

    #[test]
    fn many_calls_leave_the_count_of_send_rights_as_it_was() {
        // SAFETY: the call takes no argument. The test releases the right below.
        let host = unsafe { libc::mach_host_self() };
        let before = send_rights(host);
        for _ in 0..200 {
            read().expect("Each call must succeed.");
        }
        let after = send_rights(host);
        // SAFETY: `host` is a send right that the call above gave to this task,
        // and nothing uses it after this call.
        let released = unsafe { mach_port_deallocate(libc::mach_task_self_, host) };
        assert_eq!(released, KERN_SUCCESS);
        // Other tests call `read` at the same time, and each call holds a right
        // for a short moment. A leak adds one right for each of the 200 calls.
        assert!(
            after.abs_diff(before) < 50,
            "A call of `read` must release its port. before {before}, after {after}"
        );
    }
}
