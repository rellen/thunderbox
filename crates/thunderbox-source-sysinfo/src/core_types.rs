//! The type of each core of the processor, and the rules that give it.
//!
//! Some processors hold two types of cores. A performance core is fast, and an
//! efficiency core uses little power. The data source reads the types one time,
//! when it starts. A type is not a sample, so the store and its file do not
//! hold it.
//!
//! The rules here never guess. A system that gives no clear answer gives a core
//! no type. The parsers and the rules read no machine, so a test gives them
//! made-up text. ADR 0213 in `docs/contributor/adr` records the rules.
//!
//! # What nobody measured
//!
//! Only one machine was measured: a Mac with an M1 Max processor. The Linux
//! rules come from the documents and the source code of the kernel. No Linux
//! machine with two types of cores measured them.

use std::collections::BTreeSet;
use std::path::Path;

/// The type of one core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreType {
    /// A performance core, which is a fast core.
    Performance,
    /// An efficiency core, which uses little power. A low-power efficiency
    /// core has this type too.
    Efficiency,
}

/// The letter of a core that has no known type. It stands for the word core.
const NO_TYPE: &str = "C";

/// Returns the letter that stands before the number of a core: `P`, `E`, or
/// `C` for a core with no known type.
pub fn letter(core: Option<CoreType>) -> &'static str {
    match core {
        Some(CoreType::Performance) => "P",
        Some(CoreType::Efficiency) => "E",
        None => NO_TYPE,
    }
}

/// The folder of Linux that holds one folder for each unit that counts events
/// of the processor. A hybrid processor of Intel has one unit for each type of
/// its cores.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const UNITS_FOLDER: &str = "/sys/bus/event_source/devices";

/// The unit of the performance cores.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const PERFORMANCE_UNIT: &str = "cpu_core";

/// The units of the efficiency cores. The second one is the unit of the
/// low-power cores of some processors.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const EFFICIENCY_UNITS: [&str; 2] = ["cpu_atom", "cpu_lowpower"];

/// The largest number of a core that a list can hold. A list with a larger
/// number is not correct, and the limit keeps the set of the numbers small.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const MAX_CORE: u32 = 65_535;

/// Reads a list of cores in the form of the kernel, such as `0-3,8`.
///
/// Each part is one number, or two numbers with a hyphen between them. An empty
/// text is an empty list. The function returns `None` when a part has another
/// form, when a range goes down, or when a number is larger than [`MAX_CORE`].
// Only the version of `read` for Linux needs this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_list(text: &str) -> Option<BTreeSet<u32>> {
    let text = text.trim();
    let mut cores = BTreeSet::new();
    if text.is_empty() {
        return Some(cores);
    }
    for part in text.split(',') {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        let (first, last): (u32, u32) = (first.parse().ok()?, last.parse().ok()?);
        if first > last || last > MAX_CORE {
            return None;
        }
        cores.extend(first..=last);
    }
    Some(cores)
}

/// Returns the type of each core from the lists of the kernel of Linux.
///
/// `numbers` holds the number that the kernel gives to each core, or `None` for
/// a core whose number is not known. `performance` and `efficiency` hold the
/// lists of the two types.
///
/// The lists of the kernel name each core that is on. The function therefore
/// gives no type to any core in each of these cases:
///
/// - a list is not correct;
/// - a core stands in the lists of both types;
/// - the lists name other cores than `numbers`. A container can give the
///   cores new numbers, and a list then describes other cores.
// Only the version of `read` for Linux needs this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn from_lists(
    numbers: &[Option<u32>],
    performance: &str,
    efficiency: &[String],
) -> Vec<Option<CoreType>> {
    let types = || {
        let fast = parse_list(performance)?;
        let mut small = BTreeSet::new();
        for list in efficiency {
            small.extend(parse_list(list)?);
        }
        let known: BTreeSet<u32> = numbers.iter().copied().collect::<Option<_>>()?;
        let named: BTreeSet<u32> = fast.union(&small).copied().collect();
        if !fast.is_disjoint(&small) || named != known {
            return None;
        }
        let type_of = |number: &Option<u32>| {
            number.map(|number| {
                if fast.contains(&number) {
                    CoreType::Performance
                } else {
                    CoreType::Efficiency
                }
            })
        };
        Some(numbers.iter().map(type_of).collect())
    };
    types().unwrap_or_else(|| vec![None; numbers.len()])
}

/// Reads the lists of the kernel of Linux below `folder`, and returns the type
/// of each core.
///
/// A unit that does not exist gives an empty list. A list that exists and that
/// the program cannot read gives no type to any core.
// Only the version of `read` for Linux needs this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn read_lists(folder: &Path, numbers: &[Option<u32>]) -> Vec<Option<CoreType>> {
    let list = |unit: &str| match std::fs::read_to_string(folder.join(unit).join("cpus")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        other => other.ok(),
    };
    let performance = list(PERFORMANCE_UNIT);
    let efficiency: Option<Vec<String>> = EFFICIENCY_UNITS.into_iter().map(list).collect();
    match (performance, efficiency) {
        (Some(performance), Some(efficiency)) => from_lists(numbers, &performance, &efficiency),
        _ => vec![None; numbers.len()],
    }
}

/// One core of the device tree of macOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeCore {
    /// The bytes of the property `logical-cpu-id`: the number of the core, with
    /// the lowest byte first.
    pub number: Vec<u8>,
    /// The bytes of the property `cluster-type`: a letter, and a byte of 0.
    pub letter: Vec<u8>,
}

/// Returns the type of each core from the device tree of macOS.
///
/// `count` is the count of the cores. The core at position N of the machine has
/// the number N. The function gives no type to any core when the entries do not
/// hold each number from 0 to `count` one time. A core whose letter is not `P`
/// and not `E` has no type, and each other core keeps its type.
// Only the version of `read` for macOS needs this function. Its tests run on every system.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn from_tree(count: usize, entries: &[TreeCore]) -> Vec<Option<CoreType>> {
    let none = vec![None; count];
    if entries.len() != count {
        return none;
    }
    let mut types: Vec<Option<Option<CoreType>>> = vec![None; count];
    for entry in entries {
        let Ok(number) = <[u8; 4]>::try_from(entry.number.as_slice()) else {
            return none;
        };
        let place = usize::try_from(u32::from_le_bytes(number))
            .ok()
            .and_then(|number| types.get_mut(number));
        let Some(place @ None) = place else {
            return none;
        };
        *place = Some(match entry.letter.as_slice() {
            b"P\0" => Some(CoreType::Performance),
            b"E\0" => Some(CoreType::Efficiency),
            _ => None,
        });
    }
    types.into_iter().map(Option::flatten).collect()
}

/// Reads the type of each core of this machine.
///
/// `numbers` holds one entry for each core, in the order of the crate
/// `sysinfo`. The entry is the number that the kernel of Linux gives to the
/// core. Linux reads the lists of the folder [`UNITS_FOLDER`]. A processor with
/// one type of core has no such list, and its cores have no type.
#[cfg(target_os = "linux")]
pub fn read(numbers: &[Option<u32>]) -> Vec<Option<CoreType>> {
    read_lists(Path::new(UNITS_FOLDER), numbers)
}

/// Reads the type of each core of this machine.
///
/// `numbers` holds one entry for each core, in the order of the crate
/// `sysinfo`. macOS reads the device tree, and it needs only the count of the
/// cores: the position of a core is its number there.
#[cfg(target_os = "macos")]
pub fn read(numbers: &[Option<u32>]) -> Vec<Option<CoreType>> {
    from_tree(numbers.len(), &crate::macos_cores::tree_cores())
}

/// Reads the type of each core of this machine. This system gives none.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn read(numbers: &[Option<u32>]) -> Vec<Option<CoreType>> {
    vec![None; numbers.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Option<CoreType> = Some(CoreType::Performance);
    const E: Option<CoreType> = Some(CoreType::Efficiency);

    fn numbers(count: u32) -> Vec<Option<u32>> {
        (0..count).map(Some).collect()
    }

    fn lists(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_string()).collect()
    }

    fn set(cores: &[u32]) -> Option<BTreeSet<u32>> {
        Some(cores.iter().copied().collect())
    }

    #[test]
    fn each_type_has_its_letter_and_no_type_has_the_letter_c() {
        assert_eq!([letter(P), letter(E), letter(None)], ["P", "E", "C"]);
    }

    #[test]
    fn a_list_holds_numbers_and_ranges() {
        assert_eq!(parse_list("0-3\n"), set(&[0, 1, 2, 3]));
        assert_eq!(parse_list("0,2-3,8"), set(&[0, 2, 3, 8]));
        assert_eq!(parse_list("5"), set(&[5]));
        assert_eq!(parse_list("4-4"), set(&[4]));
    }

    #[test]
    fn an_empty_list_is_correct_and_holds_no_core() {
        assert_eq!(parse_list(""), set(&[]));
        assert_eq!(parse_list("\n"), set(&[]));
    }

    #[test]
    fn a_list_of_another_form_gives_nothing() {
        for text in ["x", "0-", "-3", "0,,2", "0-3-5", "3-1", "0 1", "1.5"] {
            assert_eq!(parse_list(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_list_with_a_very_large_number_gives_nothing() {
        assert_eq!(parse_list("65535"), set(&[65_535]));
        assert_eq!(parse_list("65536"), None);
        assert_eq!(parse_list("0-4294967295"), None);
        assert_eq!(parse_list("0-99999999999"), None);
    }

    #[test]
    fn the_lists_of_a_hybrid_processor_give_each_core_its_type() {
        assert_eq!(
            from_lists(&numbers(6), "0-3\n", &lists(&["4-5\n", ""])),
            [P, P, P, P, E, E]
        );
    }

    #[test]
    fn the_low_power_cores_are_efficiency_cores() {
        assert_eq!(
            from_lists(&numbers(5), "0-1", &lists(&["2-3", "4"])),
            [P, P, E, E, E]
        );
    }

    #[test]
    fn a_core_takes_the_type_of_its_number_and_not_of_its_position() {
        // The core 1 is off, so the core at position 1 has the number 2.
        assert_eq!(
            from_lists(&[Some(0), Some(2), Some(3)], "0", &lists(&["2-3"])),
            [P, E, E]
        );
        assert_eq!(from_lists(&[Some(3), Some(0)], "0", &lists(&["3"])), [E, P]);
    }

    #[test]
    fn a_machine_with_no_list_gives_no_type() {
        assert_eq!(from_lists(&numbers(2), "", &lists(&["", ""])), [None; 2]);
    }

    #[test]
    fn a_core_in_the_lists_of_both_types_leaves_every_core_with_no_type() {
        assert_eq!(from_lists(&numbers(3), "0-1", &lists(&["1-2"])), [None; 3]);
    }

    #[test]
    fn lists_that_name_other_cores_than_the_machine_give_no_type() {
        // A container shows 2 cores, and the lists describe the 4 cores of
        // the machine below it.
        assert_eq!(from_lists(&numbers(2), "0-1", &lists(&["2-3"])), [None; 2]);
        // The core 2 stands in no list.
        assert_eq!(from_lists(&numbers(3), "0", &lists(&["1"])), [None; 3]);
    }

    #[test]
    fn a_core_with_no_known_number_leaves_every_core_with_no_type() {
        assert_eq!(from_lists(&[Some(0), None], "0", &lists(&["1"])), [None; 2]);
    }

    #[test]
    fn a_list_that_is_not_correct_leaves_every_core_with_no_type() {
        assert_eq!(from_lists(&numbers(2), "0", &lists(&["1", "x"])), [None; 2]);
        assert_eq!(from_lists(&numbers(2), "x", &lists(&["0-1"])), [None; 2]);
    }

    /// Makes an empty folder for one test, and returns its path.
    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "thunderbox-core-types-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_lists_come_from_the_files_of_the_three_units() {
        let folder = folder("units");
        assert_eq!(read_lists(&folder, &numbers(4)), [None; 4], "No unit.");
        for (unit, text) in [
            ("cpu_core", "0-1\n"),
            ("cpu_atom", "2\n"),
            ("cpu_lowpower", "3\n"),
        ] {
            std::fs::create_dir_all(folder.join(unit)).unwrap();
            std::fs::write(folder.join(unit).join("cpus"), text).unwrap();
        }
        assert_eq!(read_lists(&folder, &numbers(4)), [P, P, E, E]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Many hybrid processors have no low-power core, so the kernel gives them no
    /// unit `cpu_lowpower`.
    #[test]
    fn a_unit_that_does_not_exist_leaves_the_types_of_the_other_units() {
        let folder = folder("two-units");
        for (unit, text) in [("cpu_core", "0-1\n"), ("cpu_atom", "2-3\n")] {
            std::fs::create_dir_all(folder.join(unit)).unwrap();
            std::fs::write(folder.join(unit).join("cpus"), text).unwrap();
        }
        assert_eq!(read_lists(&folder, &numbers(4)), [P, P, E, E]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_list_that_the_program_cannot_read_leaves_every_core_with_no_type() {
        let folder = folder("fault");
        std::fs::create_dir_all(folder.join("cpu_core")).unwrap();
        std::fs::write(folder.join("cpu_core/cpus"), "0-1\n").unwrap();
        // A folder in the place of the file gives an error on each read.
        std::fs::create_dir_all(folder.join("cpu_atom/cpus")).unwrap();
        assert_eq!(read_lists(&folder, &numbers(2)), [None; 2]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn tree(cores: &[(u32, &str)]) -> Vec<TreeCore> {
        cores
            .iter()
            .map(|(number, letter)| TreeCore {
                number: number.to_le_bytes().to_vec(),
                letter: format!("{letter}\0").into_bytes(),
            })
            .collect()
    }

    #[test]
    fn the_device_tree_gives_each_core_the_type_of_its_letter() {
        assert_eq!(
            from_tree(3, &tree(&[(0, "E"), (1, "P"), (2, "P")])),
            [E, P, P]
        );
    }

    #[test]
    fn the_order_of_the_device_tree_does_not_matter() {
        assert_eq!(
            from_tree(3, &tree(&[(2, "P"), (0, "E"), (1, "P")])),
            [E, P, P]
        );
    }

    #[test]
    fn a_letter_that_is_not_known_gives_that_core_no_type() {
        assert_eq!(
            from_tree(4, &tree(&[(0, "E"), (1, "M"), (2, ""), (3, "PE")])),
            [E, None, None, None]
        );
    }

    #[test]
    fn a_device_tree_that_does_not_name_each_core_one_time_gives_no_type() {
        // Too few entries, too many entries, a number two times, and a number
        // outside the range.
        for cores in [
            &[(0, "E")][..],
            &[(0, "E"), (1, "P"), (2, "P")],
            &[(0, "E"), (0, "P")],
            &[(0, "E"), (2, "P")],
        ] {
            assert_eq!(from_tree(2, &tree(cores)), [None; 2], "{cores:?}");
        }
        assert_eq!(from_tree(2, &[]), [None; 2]);
    }

    #[test]
    fn a_number_that_does_not_hold_four_bytes_gives_no_type() {
        let mut entries = tree(&[(0, "E"), (1, "P")]);
        entries[1].number.pop();
        assert_eq!(from_tree(2, &entries), [None; 2]);
    }

    /// The machine can hold one type of core or give no type, so this test
    /// states the count alone.
    #[test]
    fn a_read_of_this_machine_gives_one_entry_for_each_core() {
        assert_eq!(read(&numbers(3)).len(), 3);
        assert!(read(&[]).is_empty());
    }
}
