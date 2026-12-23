//! The calls to IOKit that read the cores of the device tree of macOS.
//!
//! IOKit is the library of macOS that gives a program the tree of the devices.
//! This module and the modules `macos_vm`, `macos_procs`, and `macos_net` are
//! the only places of the product code that hold `unsafe` code. Each `unsafe`
//! block holds one call, and a `SAFETY` comment states why that call is sound.
//! The function [`tree_cores`] returns plain bytes, and the module `core_types`
//! holds the rules that read them. ADR 0213 in `docs/contributor/adr` records
//! the rules.

use std::ffi::{CStr, c_char};

use crate::core_types::TreeCore;

/// The code that a call of IOKit returns when it succeeds.
const KERN_SUCCESS: libc::kern_return_t = 0;

/// The port that asks IOKit for its default port. The header `IOKitLib.h`
/// states the value 0 for the constant `kIOMainPortDefault`.
const DEFAULT_PORT: libc::mach_port_t = 0;

/// The name of the tree that holds the cores.
const PLANE: &CStr = c"IODeviceTree";

/// The path of the entry that holds one child for each core.
const CORES_PATH: &CStr = c"IODeviceTree:/cpus";

/// The size of the buffer of one property. The header `device_types.h` states
/// it in the type `io_struct_inband_t`.
const PROPERTY_BYTES: usize = 4096;

// The crate `libc` declares no function of IOKit. These are the smallest
// declarations of the five functions, from the header `IOKitLib.h`. The crate
// `sysinfo` links the same library.
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    /// Returns the entry at a path, or 0.
    fn IORegistryEntryFromPath(port: libc::mach_port_t, path: *const c_char) -> libc::mach_port_t;
    /// Gives an iterator over the children of an entry.
    fn IORegistryEntryGetChildIterator(
        entry: libc::mach_port_t,
        plane: *const c_char,
        iterator: *mut libc::mach_port_t,
    ) -> libc::kern_return_t;
    /// Returns the next object of an iterator, or 0.
    fn IOIteratorNext(iterator: libc::mach_port_t) -> libc::mach_port_t;
    /// Writes the bytes of one property into a buffer.
    fn IORegistryEntryGetProperty(
        entry: libc::mach_port_t,
        name: *const c_char,
        buffer: *mut c_char,
        size: *mut u32,
    ) -> libc::kern_return_t;
    /// Releases an object that IOKit returned.
    fn IOObjectRelease(object: libc::mach_port_t) -> libc::kern_return_t;
}

/// An object of IOKit. The drop releases it.
struct Object(libc::mach_port_t);

impl Object {
    /// Takes an object that IOKit returned. The number 0 is no object.
    fn new(object: libc::mach_port_t) -> Option<Self> {
        (object != 0).then_some(Self(object))
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        // SAFETY: this value owns the object, because `Object::new` took it
        // from a call that asks its caller to release the result. The drop
        // runs one time, and nothing uses the object after it.
        let released = unsafe { IOObjectRelease(self.0) };
        debug_assert_eq!(released, KERN_SUCCESS);
    }
}

/// Returns the entry of the device tree that holds the cores.
fn cores_entry() -> Option<Object> {
    // SAFETY: `CORES_PATH` is a constant text that ends with a byte of 0, and it
    // is shorter than the 512 bytes of the type `io_string_t`. The call reads
    // that text alone.
    Object::new(unsafe { IORegistryEntryFromPath(DEFAULT_PORT, CORES_PATH.as_ptr()) })
}

/// Returns an iterator over the children of an entry.
fn children(entry: &Object) -> Option<Object> {
    let mut iterator = 0;
    // SAFETY: `entry` holds a live object. `PLANE` is a constant text that ends
    // with a byte of 0, and it is shorter than the 128 bytes of the type
    // `io_name_t`. `iterator` is a number that lives to the end of this function.
    let code = unsafe { IORegistryEntryGetChildIterator(entry.0, PLANE.as_ptr(), &mut iterator) };
    if code != KERN_SUCCESS {
        return None;
    }
    Object::new(iterator)
}

/// Returns the next object of an iterator.
fn next(iterator: &Object) -> Option<Object> {
    // SAFETY: `iterator` holds a live iterator, and the call reads no memory of
    // this program.
    Object::new(unsafe { IOIteratorNext(iterator.0) })
}

/// Returns the bytes of one property of an entry, or no byte when the entry
/// does not hold the property.
fn property(entry: &Object, name: &CStr) -> Vec<u8> {
    let mut buffer = [0u8; PROPERTY_BYTES];
    let mut size = PROPERTY_BYTES as u32;
    // SAFETY: `entry` holds a live object. `name` ends with a byte of 0, and each
    // caller gives a constant that is shorter than the 128 bytes of the type
    // `io_name_t`. `buffer` holds the 4096 bytes of the type
    // `io_struct_inband_t`, and `size` states that size. The call writes at
    // most `size` bytes, and it writes the count of the bytes into `size`.
    let code = unsafe {
        IORegistryEntryGetProperty(
            entry.0,
            name.as_ptr(),
            buffer.as_mut_ptr().cast::<c_char>(),
            &mut size,
        )
    };
    if code != KERN_SUCCESS {
        return Vec::new();
    }
    buffer
        .get(..size as usize)
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

/// Returns each core of the device tree of this machine, in the order of the
/// tree.
///
/// A call that fails gives an empty list or an empty property. The module
/// `core_types` then gives no type.
pub fn tree_cores() -> Vec<TreeCore> {
    let Some(iterator) = cores_entry().as_ref().and_then(children) else {
        return Vec::new();
    };
    std::iter::from_fn(|| next(&iterator))
        .map(|core| TreeCore {
            number: property(&core, c"logical-cpu-id"),
            letter: property(&core, c"cluster-type"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the value of a number of the kernel, or `None` when the kernel
    /// does not hold it.
    fn kernel_number(name: &CStr) -> Option<u32> {
        let mut value = 0u32;
        let mut size = std::mem::size_of::<u32>();
        // SAFETY: `name` ends with a byte of 0. `value` and `size` are numbers
        // that live to the end of this function, and `size` states the size of
        // `value`. The call writes at most that count of bytes.
        let code = unsafe {
            libc::sysctlbyname(
                name.as_ptr(),
                (&raw mut value).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        (code == 0).then_some(value)
    }

    /// The kernel gives the count of the cores of each level of performance.
    /// The level 0 is the fast one. A machine with two levels must give the
    /// same counts here. A virtual machine or an Intel Mac can give no type, and
    /// the test then compares nothing.
    #[test]
    fn the_types_of_this_machine_agree_with_the_counts_of_the_kernel() {
        let count = kernel_number(c"hw.logicalcpu_max").expect("The kernel has the count.");
        let types = crate::core_types::read(&vec![None; count as usize]);
        assert_eq!(types.len(), count as usize);
        if types.contains(&None) || kernel_number(c"hw.nperflevels") != Some(2) {
            return;
        }
        let of = |letter: &str| {
            let count = types
                .iter()
                .filter(|core| crate::core_types::letter(**core) == letter)
                .count();
            u32::try_from(count).ok()
        };
        assert_eq!(of("P"), kernel_number(c"hw.perflevel0.logicalcpu_max"));
        assert_eq!(of("E"), kernel_number(c"hw.perflevel1.logicalcpu_max"));
    }

    /// An entry with no type gives no byte. An Intel Mac has such entries.
    #[test]
    fn the_type_of_each_core_is_one_letter_and_a_byte_of_0() {
        for core in tree_cores() {
            assert!(
                core.letter.is_empty() || matches!(core.letter[..], [b'A'..=b'Z', 0]),
                "{core:?}"
            );
        }
    }

    #[test]
    fn two_reads_give_the_same_cores() {
        assert_eq!(tree_cores(), tree_cores());
    }

    #[test]
    fn an_entry_with_no_such_property_gives_no_byte() {
        let Some(entry) = cores_entry() else { return };
        assert!(property(&entry, c"thunderbox-no-such-property").is_empty());
    }
}
