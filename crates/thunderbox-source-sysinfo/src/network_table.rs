//! The rules that turn the answers of the kernel of macOS into the totals of
//! each network interface.
//!
//! The module `macos_net` makes the calls to the kernel, and it holds the
//! `unsafe` code. This module holds every rule, it holds no `unsafe` code, and
//! its tests run on every system. ADR 0207 in `docs/contributor/adr` records
//! the rules.

use std::collections::BTreeMap;

/// The size in bytes of one entry of the kernel, the structure `ifmibdata` of
/// `<net/if_mib.h>`.
pub const ENTRY_BYTES: usize = 180;

/// The count of the bytes at the start of an entry that hold the name of the
/// interface. A zero byte ends a shorter name.
pub const NAME_BYTES: usize = 16;

/// The place in an entry of the bytes that the interface received since the
/// machine started, the field `ifmd_data.ifi_ibytes`.
pub const RECEIVED_AT: usize = 116;

/// The place in an entry of the bytes that the interface sent since the
/// machine started, the field `ifmd_data.ifi_obytes`.
pub const SENT_AT: usize = 124;

/// The largest number of an interface that the reader asks for. The kernel
/// keeps the number of an interface in 16 bits.
pub const LAST_INDEX_LIMIT: u32 = 0xFFFF;

/// The name and the totals of one network interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    /// The name of the interface, such as `en0`.
    pub name: String,
    /// The bytes that the interface received since the machine started.
    pub received: u64,
    /// The bytes that the interface sent since the machine started.
    pub sent: u64,
}

/// The calls to the kernel that the reader needs.
///
/// The module `macos_net` makes the real calls. A test gives made-up answers.
pub trait NetworkCalls {
    /// Returns the largest number that the kernel gave to an interface, or
    /// `None` when the call fails.
    fn last_index(&mut self) -> Option<u32>;

    /// Writes the entry of the interface with the number `index` into
    /// `entry`. Returns `false` when the kernel holds no interface with that
    /// number, or when the call fails.
    fn entry(&mut self, index: u32, entry: &mut [u8; ENTRY_BYTES]) -> bool;
}

/// Returns the name and the totals of one entry of the kernel.
///
/// The function returns `None` for an entry that is shorter than
/// [`ENTRY_BYTES`], and for an entry with an empty name.
pub fn parse_entry(entry: &[u8]) -> Option<Interface> {
    if entry.len() < ENTRY_BYTES {
        return None;
    }
    let name = &entry[..NAME_BYTES];
    let length = name
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(NAME_BYTES);
    if length == 0 {
        return None;
    }
    Some(Interface {
        name: String::from_utf8_lossy(&name[..length]).into_owned(),
        received: number_at(entry, RECEIVED_AT),
        sent: number_at(entry, SENT_AT),
    })
}

/// Returns the number of 8 bytes at the place `at`, in the byte order of this
/// machine.
fn number_at(entry: &[u8], at: usize) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&entry[at..at + 8]);
    u64::from_ne_bytes(bytes)
}

/// Reads the name and the totals of each interface of the machine.
///
/// The reader asks for each number from 1 to the largest number of an
/// interface. The kernel holds no interface for the number of an interface
/// that left the machine, so the reader skips that number. The list is in the
/// order of the names, and it holds each name one time. When two entries hold
/// the same name, the entry with the larger number stays. A failure of the
/// first call gives an empty list.
pub fn read_interfaces(calls: &mut impl NetworkCalls) -> Vec<Interface> {
    let Some(last) = calls.last_index() else {
        return Vec::new();
    };
    let mut entry = [0u8; ENTRY_BYTES];
    let mut found = BTreeMap::new();
    for index in 1..=last.min(LAST_INDEX_LIMIT) {
        if !calls.entry(index, &mut entry) {
            continue;
        }
        if let Some(interface) = parse_entry(&entry) {
            found.insert(interface.name.clone(), interface);
        }
    }
    found.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a made-up entry with a name and two totals at their places.
    fn made_up_entry(name: &[u8], received: u64, sent: u64) -> [u8; ENTRY_BYTES] {
        let mut entry = [0xAAu8; ENTRY_BYTES];
        entry[..NAME_BYTES].fill(0);
        entry[..name.len()].copy_from_slice(name);
        entry[RECEIVED_AT..RECEIVED_AT + 8].copy_from_slice(&received.to_ne_bytes());
        entry[SENT_AT..SENT_AT + 8].copy_from_slice(&sent.to_ne_bytes());
        entry
    }

    /// Made-up answers of the kernel: the largest number, and the entry of
    /// each number that holds an interface. The calls record each number that
    /// the reader asks for.
    struct MadeUpCalls {
        last: Option<u32>,
        entries: BTreeMap<u32, [u8; ENTRY_BYTES]>,
        /// The bytes that a failed call writes before it reports the failure.
        failed: BTreeMap<u32, [u8; ENTRY_BYTES]>,
        asked: Vec<u32>,
    }

    impl MadeUpCalls {
        fn new(last: Option<u32>, entries: &[(u32, [u8; ENTRY_BYTES])]) -> Self {
            Self {
                last,
                entries: entries.iter().copied().collect(),
                failed: BTreeMap::new(),
                asked: Vec::new(),
            }
        }
    }

    impl NetworkCalls for MadeUpCalls {
        fn last_index(&mut self) -> Option<u32> {
            self.last
        }

        fn entry(&mut self, index: u32, entry: &mut [u8; ENTRY_BYTES]) -> bool {
            assert!(
                index <= LAST_INDEX_LIMIT,
                "The reader asked for the number {index}, above the limit."
            );
            self.asked.push(index);
            if let Some(bytes) = self.failed.get(&index) {
                *entry = *bytes;
                return false;
            }
            match self.entries.get(&index) {
                Some(bytes) => {
                    *entry = *bytes;
                    true
                }
                None => false,
            }
        }
    }

    fn interface(name: &str, received: u64, sent: u64) -> Interface {
        Interface {
            name: name.to_string(),
            received,
            sent,
        }
    }

    #[test]
    fn an_entry_gives_its_name_and_its_two_totals_in_64_bits() {
        let received = 0x0000_0057_B8D4_1A82;
        let sent = 0x0000_000E_1A2B_3C4D;
        let entry = made_up_entry(b"en0", received, sent);
        assert_eq!(
            parse_entry(&entry),
            Some(interface("en0", received, sent)),
            "The totals must keep the bits above 32, and the low bits too."
        );
    }

    #[test]
    fn a_name_of_sixteen_bytes_with_no_zero_byte_keeps_each_byte() {
        let entry = made_up_entry(b"abcdefghijklmnop", 1, 2);
        let parsed = parse_entry(&entry).expect("A whole name gives an interface.");
        assert_eq!(parsed.name, "abcdefghijklmnop");
    }

    #[test]
    fn an_entry_with_an_empty_name_gives_no_interface() {
        assert_eq!(parse_entry(&made_up_entry(b"", 1, 2)), None);
    }

    #[test]
    fn an_entry_that_is_one_byte_short_gives_no_interface() {
        let entry = made_up_entry(b"en0", 1, 2);
        assert_eq!(parse_entry(&entry[..ENTRY_BYTES - 1]), None);
        assert!(parse_entry(&entry[..ENTRY_BYTES]).is_some());
    }

    #[test]
    fn the_reader_asks_for_each_number_from_one_to_the_last_and_skips_a_gap() {
        let mut calls = MadeUpCalls::new(
            Some(4),
            &[
                (1, made_up_entry(b"lo0", 50, 50)),
                (2, made_up_entry(b"en0", 7_000_000_000, 300)),
                (4, made_up_entry(b"utun3", 0, 100)),
            ],
        );
        let found = read_interfaces(&mut calls);
        assert_eq!(
            calls.asked,
            vec![1, 2, 3, 4],
            "The number 0 holds no interface."
        );
        assert_eq!(
            found,
            vec![
                interface("en0", 7_000_000_000, 300),
                interface("lo0", 50, 50),
                interface("utun3", 0, 100),
            ],
            "The list must hold the last number, skip the gap, and take the order of the names."
        );
    }

    #[test]
    fn a_failure_of_the_first_call_gives_an_empty_list() {
        let mut calls = MadeUpCalls::new(None, &[(1, made_up_entry(b"lo0", 1, 1))]);
        assert!(read_interfaces(&mut calls).is_empty());
        assert!(calls.asked.is_empty(), "The reader asks for no entry.");
    }

    #[test]
    fn the_reader_asks_for_no_number_above_the_limit_of_16_bits() {
        let mut calls = MadeUpCalls::new(
            Some(u32::MAX),
            &[(LAST_INDEX_LIMIT, made_up_entry(b"en9", 9, 9))],
        );
        let found = read_interfaces(&mut calls);
        assert_eq!(calls.asked.len(), LAST_INDEX_LIMIT as usize);
        assert_eq!(calls.asked.last(), Some(&LAST_INDEX_LIMIT));
        assert_eq!(found, vec![interface("en9", 9, 9)]);
    }

    #[test]
    fn a_failed_call_adds_nothing_to_the_list_even_when_it_wrote_bytes() {
        let mut calls = MadeUpCalls::new(Some(2), &[(2, made_up_entry(b"en0", 1, 2))]);
        calls.failed.insert(1, made_up_entry(b"bad0", 5, 6));
        assert_eq!(read_interfaces(&mut calls), vec![interface("en0", 1, 2)]);
    }

    #[test]
    fn two_entries_with_one_name_keep_the_entry_with_the_larger_number() {
        let mut calls = MadeUpCalls::new(
            Some(2),
            &[
                (1, made_up_entry(b"en0", 10, 20)),
                (2, made_up_entry(b"en0", 30, 40)),
            ],
        );
        assert_eq!(read_interfaces(&mut calls), vec![interface("en0", 30, 40)]);
    }

    #[test]
    fn an_entry_with_an_empty_name_adds_nothing_to_the_list() {
        let mut calls = MadeUpCalls::new(
            Some(2),
            &[
                (1, made_up_entry(b"", 10, 20)),
                (2, made_up_entry(b"en0", 1, 2)),
            ],
        );
        assert_eq!(read_interfaces(&mut calls), vec![interface("en0", 1, 2)]);
    }
}
