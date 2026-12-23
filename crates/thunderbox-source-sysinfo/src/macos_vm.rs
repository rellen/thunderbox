//! The calls to the kernel of macOS that give the memory statistics and the
//! ticks of the processor.
//!
//! This module and the modules `macos_procs`, `macos_net`, and `macos_cores` are
//! the only places of the product code that hold `unsafe` code. Each `unsafe` block holds one call, and a `SAFETY` comment states why
//! that call is sound. The functions [`read`] and [`read_cpu`] return a plain
//! structure of numbers, and no type of the crate `libc` leaves this module. ADR
//! 0148 and ADR 0150 in `docs/contributor/adr` record the rule.

// The crate `libc` 0.2.189 marks `mach_host_self` and `mach_task_self_` as
// deprecated, and it names the crate `mach2` instead. That crate is a new package
// of `Cargo.lock`, and ADR 0148 does not take it. The two items still work.
#![allow(deprecated)]

use crate::cpu_times::{CpuTimes, from_mac_ticks};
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

/// Returns a send right to the port of this host. The caller must pass it to
/// [`release_port`].
fn host_port() -> libc::mach_port_t {
    // SAFETY: `mach_host_self` takes no argument and returns a send right to the
    // port of this host. It reads no memory of this program. The caller
    // releases the right with `release_port`.
    unsafe { libc::mach_host_self() }
}

/// Releases a send right that [`host_port`] returned. A call that keeps the
/// right leaks one send right on each call.
fn release_port(host: libc::mach_port_t) {
    // SAFETY: `mach_task_self_` is a static that the system library sets before
    // `main` runs, and this read copies one number. `host` is a send right that
    // `mach_host_self` gave to this task, and the caller does not use it after
    // this call.
    let released = unsafe { mach_port_deallocate(libc::mach_task_self_, host) };
    debug_assert_eq!(released, KERN_SUCCESS);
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
    let host = host_port();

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

    release_port(host);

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

/// Reads the ticks of the processor, summed over every core.
///
/// The call `host_processor_info` returns an array that the kernel allocates in
/// this program. The function copies the numbers, and it frees the array with
/// `vm_deallocate`. The counter of one core has 32 bits, so it can wrap. The
/// function [`crate::cpu_times::cpu_shares`] gives no share for a step that
/// goes back.
///
/// # Errors
///
/// This function returns the code of the kernel when the call
/// `host_processor_info` fails.
pub fn read_cpu() -> Result<CpuTimes, i32> {
    let host = host_port();

    let mut cores: libc::natural_t = 0;
    let mut info: libc::processor_info_array_t = std::ptr::null_mut();
    let mut count: libc::mach_msg_type_number_t = 0;
    // SAFETY: `host` is the port that `host_port` returned. The three out
    // arguments are numbers and a pointer of this function, and each lives to the
    // end of this function. The flavor `PROCESSOR_CPU_LOAD_INFO` makes the call
    // write three things: the count of cores, a pointer to an array that the
    // kernel allocates, and the number of `integer_t` values in that array.
    let code = unsafe {
        libc::host_processor_info(
            host,
            libc::PROCESSOR_CPU_LOAD_INFO,
            &mut cores,
            &mut info,
            &mut count,
        )
    };
    release_port(host);
    if code != KERN_SUCCESS {
        return Err(code);
    }

    // SAFETY: the call above succeeded, so `info` points to `count` values of
    // type `integer_t` that the kernel wrote. The values stay valid until the
    // `vm_deallocate` call below, and the copy ends before that call. The
    // values are whole numbers, and `u32` has the same size as `integer_t`.
    let ticks: Vec<u32> =
        unsafe { std::slice::from_raw_parts(info.cast::<u32>(), count as usize) }.to_vec();

    let bytes = count as usize * std::mem::size_of::<libc::integer_t>();
    // SAFETY: `info` and `bytes` are the address and the size of the array.
    // The kernel allocated the array in this task, and nothing reads it after
    // this call. `mach_task_self_` is a static that the system library sets before
    // `main` runs, and this read copies one number.
    let freed = unsafe {
        libc::vm_deallocate(
            libc::mach_task_self_,
            info as libc::vm_address_t,
            bytes as libc::vm_size_t,
        )
    };
    debug_assert_eq!(freed, KERN_SUCCESS);

    Ok(from_mac_ticks(&ticks))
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
        // The sum of all the categories can pass the memory of a virtual
        // machine: the workflow measured it on the macOS machine of GitHub.
        // Each category alone still fits in the memory.
        for (name, pages) in [
            ("free", counts.free),
            ("active", counts.active),
            ("inactive", counts.inactive),
            ("wired", counts.wired),
            ("compressor", counts.compressor),
        ] {
            assert!(
                pages.saturating_mul(counts.page_size) <= total,
                "The category {name} must fit in the memory."
            );
        }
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
    fn two_real_reads_of_the_processor_give_shares_inside_the_range() {
        let first = read_cpu().expect("The first call must succeed.");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let second = read_cpu().expect("The second call must succeed.");
        let (user, system) = crate::cpu_times::cpu_shares(first, second)
            .expect("Two reads 300 ms apart must give a share.");
        assert!((0.0..=100.0).contains(&user), "{user}");
        assert!((0.0..=100.0).contains(&system), "{system}");
        assert!(
            user + system <= 100.5,
            "The two shares must not exceed the machine. {user} {system}"
        );
    }

    #[test]
    fn many_reads_of_the_processor_do_not_grow_the_memory_of_the_program() {
        let pid = sysinfo::get_current_pid().expect("The program has a number.");
        let resident = || {
            let mut system = sysinfo::System::new();
            system.refresh_processes_specifics(
                sysinfo::ProcessesToUpdate::Some(&[pid]),
                true,
                sysinfo::ProcessRefreshKind::nothing().with_memory(),
            );
            system
                .process(pid)
                .expect("The program is running.")
                .memory()
        };
        read_cpu().expect("The call must succeed.");
        let before = resident();
        // A leaked array takes one page of 16 KiB or more in each call.
        for _ in 0..3_000 {
            read_cpu().expect("Each call must succeed.");
        }
        let after = resident();
        assert!(
            after.saturating_sub(before) < 16 * 1024 * 1024,
            "A call of `read_cpu` must free its array. before {before}, after {after}"
        );
    }

    #[test]
    fn the_real_ticks_never_go_back_between_two_reads() {
        let first = read_cpu().expect("The first call must succeed.");
        let second = read_cpu().expect("The second call must succeed.");
        assert!(second.total >= first.total);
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
