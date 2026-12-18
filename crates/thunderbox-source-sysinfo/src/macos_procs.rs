//! The calls to the kernel of macOS that list the processes and that read the
//! numbers of one process.
//!
//! This module and the module `macos_vm` are the only places of the product
//! code that hold `unsafe` code. Each `unsafe` block holds one call, and a
//! `SAFETY` comment states why that call is sound. The functions here return
//! plain values, and no type of the crate `libc` leaves this module. The module
//! `process_table` holds the rules that turn the values into rows. ADR 0197 in
//! `docs/contributor/adr` records the rules.

// The crate `libc` 0.2.189 marks `mach_timebase_info` as deprecated, and it
// names the crate `mach2` instead. ADR 0148 does not take that crate, and the
// function still works.
#![allow(deprecated)]

use std::ffi::{c_char, c_int, c_void};
use std::mem::size_of;

use crate::process_table::{
    KernelProcess, ProcessCalls, TaskNumbers, Timebase, base_name, exec_name,
};

// The crate `libc` 0.2.189 declares no `kinfo_proc` for macOS. The structures
// below copy `struct kinfo_proc` of `<sys/sysctl.h>` and `struct extern_proc`
// of `<sys/proc.h>` of the SDK of macOS, field by field. A pointer of the kernel
// is a raw pointer here, and this code never reads through one. The tests check
// the size and the place of each field that the code reads.

/// The field `p_un` of `struct extern_proc`. The union holds two pointers or the
/// moment of the start, and both take 16 bytes. The kernel writes the moment.
#[repr(C)]
#[derive(Clone, Copy)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i32,
}

/// The structure `itimerval` of `<sys/time.h>`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Itimerval {
    it_interval: Timeval,
    it_value: Timeval,
}

/// The structure `extern_proc` of `<sys/proc.h>`.
#[repr(C)]
#[derive(Clone, Copy)]
struct ExternProc {
    p_starttime: Timeval,
    p_vmspace: *mut c_void,
    p_sigacts: *mut c_void,
    p_flag: c_int,
    p_stat: c_char,
    p_pid: c_int,
    p_oppid: c_int,
    p_dupfd: c_int,
    user_stack: *mut c_char,
    exit_thread: *mut c_void,
    p_debugger: c_int,
    sigwait: c_int,
    p_estcpu: u32,
    p_cpticks: c_int,
    p_pctcpu: u32,
    p_wchan: *mut c_void,
    p_wmesg: *mut c_char,
    p_swtime: u32,
    p_slptime: u32,
    p_realtimer: Itimerval,
    p_rtime: Timeval,
    p_uticks: u64,
    p_sticks: u64,
    p_iticks: u64,
    p_traceflag: c_int,
    p_tracep: *mut c_void,
    p_siglist: c_int,
    p_textvp: *mut c_void,
    p_holdcnt: c_int,
    p_sigmask: u32,
    p_sigignore: u32,
    p_sigcatch: u32,
    p_priority: u8,
    p_usrpri: u8,
    p_nice: c_char,
    p_comm: [c_char; 17],
    p_pgrp: *mut c_void,
    p_addr: *mut c_void,
    p_xstat: u16,
    p_acflag: u16,
    p_ru: *mut c_void,
}

/// The structure `_pcred` of `<sys/sysctl.h>`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Pcred {
    pc_lock: [c_char; 72],
    pc_ucred: *mut c_void,
    p_ruid: u32,
    p_svuid: u32,
    p_rgid: u32,
    p_svgid: u32,
    p_refcnt: c_int,
}

/// The structure `_ucred` of `<sys/sysctl.h>`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Ucred {
    cr_ref: i32,
    cr_uid: u32,
    cr_ngroups: i16,
    cr_groups: [u32; 16],
}

/// The structure `vmspace` of `<sys/vm.h>`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Vmspace {
    dummy: i32,
    dummy2: *mut c_char,
    dummy3: [i32; 5],
    dummy4: [*mut c_char; 3],
}

/// The structure `eproc` of `<sys/sysctl.h>`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Eproc {
    e_paddr: *mut c_void,
    e_sess: *mut c_void,
    e_pcred: Pcred,
    e_ucred: Ucred,
    e_vm: Vmspace,
    e_ppid: c_int,
    e_pgid: c_int,
    e_jobc: i16,
    e_tdev: i32,
    e_tpgid: c_int,
    e_tsess: *mut c_void,
    e_wmesg: [c_char; 8],
    e_xsize: i32,
    e_xrssize: i16,
    e_xccount: i16,
    e_xswrss: i16,
    e_flag: i32,
    e_login: [c_char; 12],
    e_spare: [i32; 4],
}

/// The structure `kinfo_proc` of `<sys/sysctl.h>`, one entry of the list.
#[repr(C)]
#[derive(Clone, Copy)]
struct KinfoProc {
    kp_proc: ExternProc,
    kp_eproc: Eproc,
}

// The SDK of macOS gives these numbers. The program `cc` printed them with
// `sizeof` and `offsetof` on one Mac (ADR 0197 in docs/contributor/adr).
const _: () = assert!(size_of::<KinfoProc>() == 648);
const _: () = assert!(std::mem::offset_of!(KinfoProc, kp_proc.p_stat) == 36);
const _: () = assert!(std::mem::offset_of!(KinfoProc, kp_proc.p_pid) == 40);
const _: () = assert!(std::mem::offset_of!(KinfoProc, kp_proc.p_comm) == 243);
const _: () = assert!(std::mem::offset_of!(KinfoProc, kp_eproc.e_pcred.p_ruid) == 392);
const _: () = assert!(std::mem::offset_of!(KinfoProc, kp_eproc.e_ucred.cr_uid) == 420);
const _: () = assert!(std::mem::offset_of!(KinfoProc, kp_eproc.e_ppid) == 560);

/// The value of `p_stat` for a zombie, `SZOMB` of `<sys/proc.h>`.
const SZOMB: c_char = 5;

/// The count of the extra entries that the list makes room for. A process can
/// start between the call that measures the list and the call that reads it.
const SPARE_ENTRIES: usize = 64;

/// The count of the reads of the list before [`list`] stops. A read fails with
/// `ENOMEM` when more than [`SPARE_ENTRIES`] processes started in between.
const LIST_TRIES: usize = 3;

/// Returns an entry of the list with zeros in each field.
fn empty_entry() -> KinfoProc {
    // SAFETY: each field of `KinfoProc` is a whole number, an array of whole
    // numbers, or a raw pointer. Zero bits are a valid value of each of them,
    // and the null pointer is a valid raw pointer.
    unsafe { std::mem::zeroed() }
}

/// Returns the text of a C string in an array, up to its first zero byte.
fn c_text(bytes: &[c_char]) -> String {
    let bytes: Vec<u8> = bytes
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| *byte as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Reads the list of every process with one call `sysctl` and `KERN_PROC_ALL`.
///
/// The function returns `None` when the call fails.
fn list() -> Option<Vec<KernelProcess>> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL];
    for _ in 0..LIST_TRIES {
        let mut bytes: libc::size_t = 0;
        // SAFETY: `mib` holds 3 numbers, and the call reads 3. The null pointer
        // asks the size alone, so the call writes only `bytes`, which lives to
        // the end of this function.
        let code = unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                3,
                std::ptr::null_mut(),
                &mut bytes,
                std::ptr::null_mut(),
                0,
            )
        };
        if code != 0 {
            return None;
        }
        let mut entries = vec![empty_entry(); bytes / size_of::<KinfoProc>() + SPARE_ENTRIES];
        let mut bytes = entries.len() * size_of::<KinfoProc>();
        // SAFETY: `entries` holds `bytes` bytes of valid entries, and `bytes`
        // states that size. The call writes at most `bytes` bytes of whole
        // entries, and it writes the count of the written bytes into `bytes`.
        let code = unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                3,
                entries.as_mut_ptr().cast::<c_void>(),
                &mut bytes,
                std::ptr::null_mut(),
                0,
            )
        };
        if code != 0 {
            if std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOMEM) {
                continue;
            }
            return None;
        }
        entries.truncate(bytes / size_of::<KinfoProc>());
        return Some(entries.iter().map(kernel_process).collect());
    }
    None
}

/// Returns the values of one entry of the list.
fn kernel_process(entry: &KinfoProc) -> KernelProcess {
    let start = entry.kp_proc.p_starttime;
    KernelProcess {
        pid: u32::try_from(entry.kp_proc.p_pid).unwrap_or(0),
        // The effective user decides the rights of the process. A program
        // with the bit setuid runs with the user of its file, and not with the
        // user who started it. btop and bottom show that user too. ADR 0197 in
        // docs/contributor/adr records the rule.
        uid: entry.kp_eproc.e_ucred.cr_uid,
        start: u64::try_from(start.tv_sec)
            .unwrap_or(0)
            .saturating_mul(1_000_000)
            .saturating_add(u64::try_from(start.tv_usec).unwrap_or(0)),
        comm: c_text(&entry.kp_proc.p_comm),
        zombie: entry.kp_proc.p_stat == SZOMB,
    }
}

/// Reads the processor time and the resident memory of one process with the call
/// `proc_pidinfo` and `PROC_PIDTASKINFO`.
///
/// The function returns `None` when the kernel refuses. It refuses a process of
/// another user when the program runs with no root rights, and a process that
/// ended.
pub fn task(pid: u32) -> Option<TaskNumbers> {
    let pid = c_int::try_from(pid).ok()?;
    let mut info = std::mem::MaybeUninit::<libc::proc_taskinfo>::zeroed();
    let size = c_int::try_from(size_of::<libc::proc_taskinfo>()).ok()?;
    // SAFETY: `info` is a structure of whole numbers that lives to the end of
    // this function, and `size` is its size. The call writes at most `size`
    // bytes into it, and it returns the count of the written bytes.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKINFO,
            0,
            info.as_mut_ptr().cast::<c_void>(),
            size,
        )
    };
    if written != size {
        return None;
    }
    // SAFETY: `info` holds zeros from the start, and the call above wrote the
    // whole structure. Every bit pattern is a valid value of a structure of
    // whole numbers.
    let info = unsafe { info.assume_init() };
    Some(TaskNumbers {
        ticks: info.pti_total_user.saturating_add(info.pti_total_system),
        resident: info.pti_resident_size,
    })
}

/// Returns the name from the path of the file of the program, with the call
/// `proc_pidpath`.
fn path_name(pid: u32) -> Option<String> {
    let pid = c_int::try_from(pid).ok()?;
    let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let size = u32::try_from(path.len()).ok()?;
    // SAFETY: `path` holds `size` bytes, and the call writes at most `size`
    // bytes into it. It returns the count of the written bytes, or 0 or less
    // when it fails.
    let written = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast::<c_void>(), size) };
    let written = usize::try_from(written).ok().filter(|count| *count > 0)?;
    path.truncate(written);
    base_name(&path)
}

/// Returns the name from the path that the process gave to `exec`, with two
/// calls `sysctl` and `KERN_PROCARGS2`.
///
/// The first call gives the size of the answer, and the second call reads it.
/// The kernel refuses a process of another user when the program runs with no
/// root rights. The crate `sysinfo` 0.38.4 reads the name in the same way.
fn exec_path_name(pid: u32) -> Option<String> {
    let mut mib = [
        libc::CTL_KERN,
        libc::KERN_PROCARGS2,
        c_int::try_from(pid).ok()?,
    ];
    let mut bytes: libc::size_t = 0;
    // SAFETY: `mib` holds 3 numbers, and the call reads 3. The null pointer asks
    // the size alone, so the call writes only `bytes`, which lives to the end of
    // this function.
    let code = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            std::ptr::null_mut(),
            &mut bytes,
            std::ptr::null_mut(),
            0,
        )
    };
    if code != 0 || bytes == 0 {
        return None;
    }
    // The kernel copies the end of the area of the arguments when the buffer is
    // smaller than the area. The size of the first call is large enough.
    let mut answer = vec![0u8; bytes];
    // SAFETY: `answer` holds `bytes` bytes, and `bytes` states that size. The
    // call writes at most `bytes` bytes into it, and it writes the count of the
    // written bytes into `bytes`.
    let code = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            answer.as_mut_ptr().cast::<c_void>(),
            &mut bytes,
            std::ptr::null_mut(),
            0,
        )
    };
    if code != 0 {
        return None;
    }
    answer.truncate(bytes);
    exec_name(&answer)
}

/// Returns the ratio of the Mach ticks of this machine, from the call
/// `mach_timebase_info`. The ratio is 1 to 1 when the call fails.
pub fn timebase() -> Timebase {
    let mut info = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: `info` is a structure of two whole numbers that lives to the end of
    // this function. The call writes the two numbers.
    let code = unsafe { libc::mach_timebase_info(&mut info) };
    if code != 0 || info.numer == 0 || info.denom == 0 {
        return Timebase { numer: 1, denom: 1 };
    }
    Timebase {
        numer: info.numer,
        denom: info.denom,
    }
}

/// The real calls to the kernel of this machine.
#[derive(Debug, Default)]
pub struct MacCalls;

impl ProcessCalls for MacCalls {
    fn list(&mut self) -> Option<Vec<KernelProcess>> {
        list()
    }

    fn task(&mut self, pid: u32) -> Option<TaskNumbers> {
        task(pid)
    }

    fn exec_name(&mut self, pid: u32) -> Option<String> {
        exec_path_name(pid)
    }

    fn path_name(&mut self, pid: u32) -> Option<String> {
        path_name(pid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process_table::ProcessTable;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    /// Returns the list of the kernel, and stops the test when the call fails.
    fn real_list() -> Vec<KernelProcess> {
        list().expect("The call for the list must succeed on macOS.")
    }

    #[test]
    fn the_list_holds_this_process_with_its_user_and_its_parent() {
        let me = std::process::id();
        let entries = {
            let mut mib = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL];
            let mut entries = vec![empty_entry(); 4096];
            let mut bytes = entries.len() * size_of::<KinfoProc>();
            // SAFETY: `entries` holds `bytes` bytes of valid entries, and the
            // call writes at most that many bytes.
            let code = unsafe {
                libc::sysctl(
                    mib.as_mut_ptr(),
                    3,
                    entries.as_mut_ptr().cast::<c_void>(),
                    &mut bytes,
                    std::ptr::null_mut(),
                    0,
                )
            };
            assert_eq!(code, 0, "The call must succeed.");
            entries.truncate(bytes / size_of::<KinfoProc>());
            entries
        };
        let entry = entries
            .iter()
            .find(|entry| entry.kp_proc.p_pid == me as c_int)
            .expect("The list must hold this process.");
        // SAFETY: the calls take no argument and read no memory of this program.
        let (uid, effective, parent) =
            unsafe { (libc::getuid(), libc::geteuid(), libc::getppid()) };
        assert_eq!(entry.kp_eproc.e_pcred.p_ruid, uid);
        assert_eq!(entry.kp_eproc.e_ucred.cr_uid, effective);
        assert_eq!(entry.kp_eproc.e_ppid, parent);
        assert_ne!(entry.kp_proc.p_stat, SZOMB);
        let row = kernel_process(entry);
        assert_eq!(row.pid, me);
        assert_eq!(row.uid, effective, "The row takes the effective user.");
        assert!(!row.comm.is_empty() && row.comm.len() <= 16, "{}", row.comm);
        let now_micros = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("The clock is after 1970.")
            .as_micros() as u64;
        assert!(
            row.start > 0 && row.start <= now_micros,
            "This process started before now. {}",
            row.start
        );
    }

    /// A program with the bit setuid, such as `login`, keeps the real user of
    /// the person who started it. Its effective user is the user of its file.
    /// The row takes the effective user, as btop and bottom do.
    #[test]
    fn a_process_whose_effective_user_differs_from_its_real_user_shows_the_effective_user() {
        let mut entry = empty_entry();
        entry.kp_proc.p_pid = 4242;
        entry.kp_eproc.e_pcred.p_ruid = 501;
        entry.kp_eproc.e_ucred.cr_uid = 0;
        let row = kernel_process(&entry);
        assert_eq!(row.pid, 4242);
        assert_eq!(row.uid, 0, "The row must take the effective user, root.");
    }

    #[test]
    fn the_short_name_of_this_process_starts_its_name_from_the_path_of_exec() {
        let me = std::process::id();
        let row = real_list()
            .into_iter()
            .find(|row| row.pid == me)
            .expect("The list must hold this process.");
        let name = exec_path_name(me).expect("The kernel names a process of this user.");
        assert!(
            name.starts_with(&row.comm),
            "The short name {} must start the name {name}.",
            row.comm
        );
        let path = path_name(me).expect("The kernel gives the path of this program.");
        assert_eq!(path, name, "This test program runs from its own file.");
    }

    #[test]
    fn the_numbers_of_this_process_grow_with_its_work() {
        let me = std::process::id();
        let first = task(me).expect("The kernel gives the numbers of this process.");
        let end = Instant::now() + Duration::from_millis(100);
        let mut spins: u64 = 0;
        while Instant::now() < end {
            spins = std::hint::black_box(spins.wrapping_add(1));
        }
        let second = task(me).expect("The kernel gives the numbers of this process.");
        assert!(second.ticks > first.ticks);
        assert!(second.resident > 0);
        let used = timebase().nanos(second.ticks - first.ticks);
        assert!(
            (50_000_000..=1_000_000_000).contains(&used),
            "A spin of 100 ms used {used} ns. A wrong timebase gives a wrong count."
        );
    }

    #[test]
    fn the_kernel_refuses_the_numbers_of_a_process_that_does_not_exist() {
        // The largest number of a process on macOS is 99998, and this number
        // still fits a C `int`, so each call reaches the kernel.
        let none = i32::MAX as u32;
        assert_eq!(task(none), None);
        assert_eq!(path_name(none), None);
        assert_eq!(exec_path_name(none), None);
    }

    /// The test starts the child with `Command`, and not with `fork`. A child
    /// of `fork` gets a copy of each open file of the tests. It then holds the
    /// lock of a store file until it ends. A test of the store file in the
    /// same process then finds the file locked. `Command` gives the child no open
    /// file of the parent.
    #[test]
    fn a_child_that_ended_and_waits_for_its_parent_is_a_zombie_in_the_list() {
        let mut child = std::process::Command::new("/usr/bin/true")
            .spawn()
            .expect("The program true must start.");
        let pid = child.id();
        let deadline = Instant::now() + Duration::from_secs(5);
        let zombie = loop {
            let row = real_list()
                .into_iter()
                .find(|row| row.pid == pid)
                .expect("The list must hold the child until its parent waits.");
            if row.zombie || Instant::now() > deadline {
                break row.zombie;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        child.wait().expect("The parent must collect the child.");
        assert!(
            zombie,
            "A child that ended must be a zombie until its parent waits."
        );
    }

    #[test]
    fn the_timebase_of_this_machine_is_not_zero() {
        let timebase = timebase();
        assert!(timebase.numer > 0 && timebase.denom > 0);
    }

    /// One row of the crate `sysinfo`: the name, the number of the user, the
    /// memory in bytes, and the CPU time in milliseconds.
    type TheirRow = (String, Option<u32>, u64, u64);

    /// Returns the rows of the crate `sysinfo`, with the refresh that the
    /// process list used before ADR 0197, by the number of each process.
    fn sysinfo_rows(system: &mut System) -> HashMap<u32, TheirRow> {
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_user(UpdateKind::OnlyIfNotSet)
                .without_tasks(),
        );
        system
            .processes()
            .values()
            .map(|process| {
                (
                    process.pid().as_u32(),
                    (
                        process.name().to_string_lossy().into_owned(),
                        process.effective_user_id().map(|uid| **uid),
                        process.memory(),
                        process.accumulated_cpu_time(),
                    ),
                )
            })
            .collect()
    }

    /// Returns the median of the times of `count` runs of `work`, in
    /// milliseconds.
    fn median_ms(count: usize, mut work: impl FnMut()) -> f64 {
        let mut times: Vec<f64> = (0..count)
            .map(|_| {
                let start = Instant::now();
                work();
                start.elapsed().as_secs_f64() * 1_000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[count / 2]
    }

    /// Prints the time of one read of the list and of one read of this process,
    /// for the table and for the crate `sysinfo`. Run it with
    /// `cargo test --release -p thunderbox-source-sysinfo -- --ignored --nocapture`.
    #[test]
    #[ignore = "It measures the time of the machine, and other work on the machine changes it."]
    fn a_read_of_the_table_takes_less_time_than_a_refresh_of_the_crate_sysinfo() {
        let mut system = System::new();
        sysinfo_rows(&mut system);
        let theirs = median_ms(21, || {
            sysinfo_rows(&mut system);
        });
        let mut table = ProcessTable::new(timebase());
        table.read(&mut MacCalls, 0);
        let mut at = 0;
        let ours = median_ms(21, || {
            at += 1;
            table.read(&mut MacCalls, at);
        });
        println!("One read of the list: sysinfo {theirs:.3} ms, table {ours:.3} ms.");

        let pid = sysinfo::Pid::from_u32(std::process::id());
        let kind = ProcessRefreshKind::nothing().with_cpu().with_memory();
        let their_own = median_ms(101, || {
            system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
        });
        let our_own = median_ms(101, || {
            task(std::process::id());
        });
        println!(
            "One read of this process: sysinfo {their_own:.4} ms, proc_pidinfo {our_own:.4} ms."
        );
        assert!(ours < theirs, "The table must read faster.");
        assert!(our_own < their_own, "One call must read faster.");
    }

    /// The new reader and the crate `sysinfo` read the same machine at nearly
    /// the same moment. A process can start or end between the two reads, so
    /// the test allows a small difference in the set of the numbers.
    #[test]
    fn the_table_gives_the_rows_that_the_crate_sysinfo_gives() {
        let mut system = System::new();
        let theirs = sysinfo_rows(&mut system);
        let mut table = ProcessTable::new(timebase());
        let ours = table.read(&mut MacCalls, 0);
        let ours: HashMap<u32, _> = ours.into_iter().map(|row| (row.pid, row)).collect();

        let only_ours = ours.keys().filter(|pid| !theirs.contains_key(pid)).count();
        let only_theirs = theirs.keys().filter(|pid| !ours.contains_key(pid)).count();
        let tolerance = 10 + theirs.len() / 50;
        assert!(
            only_ours <= tolerance && only_theirs <= tolerance,
            "The sets of the numbers differ too much. Only ours {only_ours}, only theirs \
             {only_theirs}, of {}.",
            theirs.len()
        );

        let me = std::process::id();
        let mut same_name = 0;
        let mut both = 0;
        for (pid, row) in &ours {
            let Some((name, uid, memory, cpu_time)) = theirs.get(pid) else {
                continue;
            };
            both += 1;
            if name == &row.name {
                same_name += 1;
            } else {
                println!(
                    "The names of {pid} differ. ours {}, theirs {name}",
                    row.name
                );
            }
            if let Some(uid) = uid {
                assert_eq!(*uid, row.uid, "The user of the process {pid} differs.");
            }
            if *pid == me {
                assert_eq!(name, &row.name, "The name of this process must agree.");
                let (low, high) = (*memory / 2, memory.saturating_mul(2));
                assert!(
                    (low..=high).contains(&row.memory),
                    "The memory of this process differs. ours {}, theirs {memory}",
                    row.memory
                );
                assert!(
                    row.cpu_time >= *cpu_time,
                    "The CPU time of this process must grow. ours {}, theirs {cpu_time}",
                    row.cpu_time
                );
            }
        }
        let count =
            |pick: &dyn Fn(&TheirRow) -> bool| theirs.values().filter(|row| pick(row)).count();
        println!(
            "Rows: ours {}, theirs {}, both {both}, the same name {same_name}. Rows of sysinfo \
             with no user {}, with no memory {}.",
            ours.len(),
            theirs.len(),
            count(&|row| row.1.is_none()),
            count(&|row| row.2 == 0)
        );
        assert!(
            same_name * 100 >= both * 98,
            "At least 98 percent of the names must agree. {same_name} of {both}"
        );
    }
}
