//! The properties of the store file.
//!
//! A property is a rule that must hold for each input of a kind. The library
//! `proptest` makes the inputs at random, and it makes a failed input smaller
//! before it reports it. ADR 0230 in `docs/contributor/adr` records the rules
//! for the seed and for a failure.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeSet;

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::{RngSeed, contextualize_config};

use super::*;

/// The key of the machine in the files that a test damages.
const KEY: &str = "test-machine";

/// The largest allocation that one byte of the input justifies, in bytes.
///
/// The smallest header of a series takes 6 bytes of the file and 32 bytes of
/// memory. A vector that grows can take two times the room of its items, so one
/// byte justifies less than 11 bytes.
const BYTES_FOR_EACH_BYTE: usize = 11;

/// The largest allocation that needs no byte of the input, in bytes. A small
/// vector takes room for 4 items when it takes its first item.
const BYTES_FOR_NO_BYTE: usize = 256;

/// Returns the settings of each property.
///
/// The seed is fixed, so one commit always tests the same inputs. A failure
/// writes no file. The variables `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
/// replace the count and the seed.
fn settings() -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases: 512,
        rng_seed: RngSeed::Fixed(230),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

thread_local! {
    /// The largest allocation of this thread since the last reset, in bytes.
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

/// An allocator that notes the largest allocation of each thread.
struct Noting;

/// Notes the size of one allocation.
fn note(size: usize) {
    // A thread that ends can allocate after it dropped its variables.
    let _ = LARGEST.try_with(|largest| largest.set(largest.get().max(size)));
}

// SAFETY: Each method passes its arguments to `System` with no change, so it
// keeps the contract of `GlobalAlloc` that `System` keeps. The function `note`
// allocates nothing, so no method calls the allocator again.
unsafe impl GlobalAlloc for Noting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY: The caller keeps the contract of `GlobalAlloc::alloc`, and
        // this call passes the same layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY: The caller keeps the contract of
        // `GlobalAlloc::alloc_zeroed`, and this call passes the same layout.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note(new_size);
        // SAFETY: The caller keeps the contract of `GlobalAlloc::realloc`.
        // `System` allocated `ptr`, because this allocator passes each request
        // to `System`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: The caller keeps the contract of `GlobalAlloc::dealloc`.
        // `System` allocated `ptr`, because this allocator passes each request
        // to `System`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Noting = Noting;

/// A made-up store: the name and the samples of each series.
type Store = Vec<Series>;

/// Returns a moment: a small one that several series share, or any other.
fn moment() -> impl Strategy<Value = Timestamp> {
    prop_oneof![
        6 => 0..12_i64,
        1 => any::<i64>(),
        1 => select(vec![i64::MIN, i64::MIN + 1, -1, i64::MAX - 1, i64::MAX]),
    ]
}

/// Returns the moments of one series: a regular run, moments that rise, or
/// moments in any order. The last kind can repeat a moment.
fn moments() -> impl Strategy<Value = Vec<Timestamp>> {
    prop_oneof![
        (0..8_i64, 0..12_i64).prop_map(|(start, count)| (start..start + count).collect()),
        vec(moment(), 0..12).prop_map(|mut moments| {
            moments.sort_unstable();
            moments.dedup();
            moments
        }),
        vec(moment(), 0..12),
    ]
}

/// Returns a value: an edge of the range of `f64`, or any bits.
fn value() -> impl Strategy<Value = f64> {
    prop_oneof![
        select(vec![
            0.0,
            -0.0,
            1.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MAX,
            f64::MIN_POSITIVE,
        ]),
        any::<u64>().prop_map(f64::from_bits),
    ]
}

/// Returns a store of up to 5 series. A series can hold no sample, and two
/// series can hold one name.
///
/// Some series take the values of the series before them, and some of those take
/// its moments too. One bit of the values can differ. The format writes a copy
/// only when the count is the same and no bit differs.
fn store() -> impl Strategy<Value = Store> {
    let series = (
        prop_oneof![3 => "[a-z]{0,3}", 1 => any::<String>()],
        moments(),
        vec(value(), 12),
        0..4_u8,
        proptest::option::of((any::<Index>(), 0..64_u32)),
    );
    vec(series, 0..6).prop_map(|drafts| {
        let mut before: (Vec<Timestamp>, Vec<f64>) = Default::default();
        drafts
            .into_iter()
            .map(|(name, mut moments, mut values, same, change)| {
                if same >= 2 && !before.1.is_empty() {
                    values.clone_from(&before.1);
                    if same == 3 {
                        moments.clone_from(&before.0);
                    }
                    if let Some((at, bit)) = change {
                        let at = at.index(values.len());
                        values[at] = f64::from_bits(values[at].to_bits() ^ (1 << bit));
                    }
                }
                before = (moments.clone(), values.clone());
                (name, moments.into_iter().zip(values).collect())
            })
            .collect()
    })
}

/// One change of the bytes of a file.
#[derive(Debug, Clone)]
enum Damage {
    /// Another byte takes the place of a byte.
    Byte(Index, u8),
    /// Another number takes the place of 4 bytes, as a count or an index does.
    Number(Index, u32),
    /// More bytes stand before a byte.
    Add(Index, Vec<u8>),
    /// Some bytes leave the file.
    Remove(Index, usize),
}

impl Damage {
    /// Makes the change. A change past the last byte stops at the last byte.
    fn apply(&self, bytes: &mut Vec<u8>) {
        let place = |at: &Index| at.index(bytes.len() + 1);
        match self {
            Self::Byte(at, value) => {
                let at = place(at);
                if let Some(byte) = bytes.get_mut(at) {
                    *byte = *value;
                }
            }
            Self::Number(at, number) => {
                let at = place(at);
                for (byte, value) in bytes[at..].iter_mut().zip(number.to_le_bytes()) {
                    *byte = value;
                }
            }
            Self::Add(at, more) => {
                let at = place(at);
                bytes.splice(at..at, more.iter().copied());
            }
            Self::Remove(at, count) => {
                let at = place(at);
                let end = (at + count).min(bytes.len());
                bytes.drain(at..end);
            }
        }
    }
}

/// Returns 1 to 3 changes of the bytes of a file.
fn damage() -> impl Strategy<Value = Vec<Damage>> {
    let byte = prop_oneof![0..4_u8, any::<u8>()];
    let number = prop_oneof![
        0..16_u32,
        any::<u32>(),
        select(vec![1 << 28, 1 << 29, 1 << 31, u32::MAX])
    ];
    let change = prop_oneof![
        3 => (any::<Index>(), byte).prop_map(|(at, byte)| Damage::Byte(at, byte)),
        3 => (any::<Index>(), number).prop_map(|(at, number)| Damage::Number(at, number)),
        1 => (any::<Index>(), vec(any::<u8>(), 1..20)).prop_map(|(at, more)| Damage::Add(at, more)),
        1 => (any::<Index>(), 1..20_usize).prop_map(|(at, count)| Damage::Remove(at, count)),
    ];
    vec(change, 1..=3)
}

/// Returns the samples of a series in the form that the writer takes.
fn samples_of(store: &Store) -> Vec<(&str, Samples)> {
    store
        .iter()
        .map(|(name, samples)| (name.as_str(), samples.iter().copied().collect()))
        .collect()
}

/// Returns the store file of a store.
fn file_of(key: &str, store: &Store) -> Vec<u8> {
    let owned = samples_of(store);
    let series: Vec<(&str, &Samples)> = owned.iter().map(|(name, s)| (*name, s)).collect();
    let mut file = Vec::new();
    write(key, &series, &mut file).expect("A write into memory must succeed.");
    file
}

/// Returns the bytes inside the gzip stream of the file of a store.
fn inner_of(store: &Store) -> Vec<u8> {
    decompress(&file_of(KEY, store)).expect("The stream must be correct.")
}

/// Returns the name of each series that holds a sample, with the moment and the
/// bits of each sample.
fn bits(store: &Store) -> Vec<(&str, Vec<(Timestamp, u64)>)> {
    store
        .iter()
        .filter(|(_, samples)| !samples.is_empty())
        .map(|(name, samples)| {
            let bits = samples.iter().map(|(at, v)| (*at, v.to_bits())).collect();
            (name.as_str(), bits)
        })
        .collect()
}

/// Returns the count of the bytes that ADR 0185 in `docs/contributor/adr` gives
/// to a store. The rules of the shared column, of a run, and of a copy decide
/// the count.
fn bytes_of_the_record(store: &Store) -> usize {
    let held: Vec<&Series> = store.iter().filter(|(_, s)| !s.is_empty()).collect();
    let moments = |(_, samples): &Series| samples.iter().map(|(at, _)| *at).collect::<Vec<_>>();
    let values = |(_, samples): &Series| {
        let bits = samples.iter().map(|(_, value)| value.to_bits());
        bits.collect::<Vec<_>>()
    };
    let column: BTreeSet<Timestamp> = held
        .iter()
        .map(|series| moments(series))
        .filter(|moments| moments.is_sorted_by(|a, b| a < b))
        .flatten()
        .collect();
    let column: Vec<Timestamp> = column.into_iter().collect();
    let mut bytes = MAGIC.len() + 2 + 2 + KEY.len() + 4 + 4 + 8 * column.len();
    for (index, series) in held.iter().enumerate() {
        let own = moments(series);
        let is_run = column.windows(own.len()).any(|run| run == own);
        let is_copy = held[..index]
            .iter()
            .any(|other| values(other) == values(series));
        let size = |is_short: bool| 1 + if is_short { 4 } else { 8 * own.len() };
        bytes += 2 + series.0.len() + 4 + size(is_run) + size(is_copy);
    }
    bytes
}

/// The fields of one series of a file that can break a rule of the format.
#[derive(Debug, Clone)]
struct RawSeries {
    count: u32,
    /// The form of the moments, and the start of the run of form 0.
    moments: (u8, u32),
    /// The form of the values, and the index of the copy of form 1.
    values: (u8, u32),
}

/// Returns the fields of one series. Most fields follow the rules.
fn raw_series() -> impl Strategy<Value = RawSeries> {
    let number = || prop_oneof![20 => 0..3_u32, 1 => any::<u32>()];
    let form = || prop_oneof![20 => 0..2_u8, 1 => any::<u8>()];
    let count = prop_oneof![20 => 1..4_u32, 1 => Just(0)];
    (count, (form(), number()), (form(), number())).prop_map(|(count, moments, values)| RawSeries {
        count,
        moments,
        values,
    })
}

/// Returns the bytes of a file with these fields. Each field has its whole
/// length, so a read finds the fault of a rule and not a fault of the length.
/// A form that no rule knows has the length of the longer form.
fn raw_file(column: u32, series: &[RawSeries]) -> Vec<u8> {
    let mut bytes = inner_of(&Vec::new());
    // The empty store ends with its two counts, which take 4 bytes each.
    bytes.truncate(bytes.len() - 8);
    let number = |bytes: &mut Vec<u8>, number: u32| bytes.extend(number.to_le_bytes());
    let zeros = |bytes: &mut Vec<u8>, count: u32| bytes.extend(vec![0; 8 * count as usize]);
    number(&mut bytes, series.len() as u32);
    for one in series {
        bytes.extend([0, 0]);
        number(&mut bytes, one.count);
    }
    number(&mut bytes, column);
    zeros(&mut bytes, column);
    for one in series {
        for (short, (form, place)) in [(TIMES_RUN, one.moments), (VALUES_COPY, one.values)] {
            bytes.push(form);
            if form == short {
                number(&mut bytes, place);
            } else {
                zeros(&mut bytes, one.count);
            }
        }
    }
    bytes
}

/// Reads bytes that can hold any fault, and checks the rules of the read.
///
/// The bytes give an error, or they give a store that the next write keeps. No
/// single allocation is larger than the bytes justify. The rule does not cover
/// the sum of the allocations. Many series can name one run and one copy, so a
/// small file can state a large store. The property
/// `a_read_returns_at_most_the_samples_of_the_limit` covers that sum.
fn check_read(bytes: &[u8]) -> Result<(), TestCaseError> {
    LARGEST.set(0);
    let read = decode(bytes, KEY);
    let largest = LARGEST.get();
    prop_assert!(
        largest <= bytes.len() * BYTES_FOR_EACH_BYTE + BYTES_FOR_NO_BYTE,
        "The read of {} bytes made one allocation of {largest} bytes.",
        bytes.len()
    );
    if let Ok(store) = read {
        prop_assert!(
            store.iter().all(|(_, samples)| !samples.is_empty()),
            "A read must return no empty series."
        );
        let again = decode(&inner_of(&store), KEY);
        let again = again.expect("The program must read the file that it writes.");
        prop_assert_eq!(bits(&again), bits(&store));
    }
    Ok(())
}

proptest! {
    #![proptest_config(settings())]

    /// The file gives each sample again with the same bits. An empty series is
    /// not in the file.
    #[test]
    fn each_store_returns_with_the_same_bits(key in any::<String>(), store in store()) {
        let inner = decompress(&file_of(&key, &store)).expect("The stream must be correct.");
        let read = decode(&inner, &key).expect("The program must read the file that it writes.");
        prop_assert_eq!(bits(&read), bits(&store));
        prop_assert_eq!(read.len(), bits(&store).len(), "The file must hold no empty series.");
    }

    /// The file takes the bytes that ADR 0185 in `docs/contributor/adr` states.
    /// A series that is no run or no copy by mistake takes more bytes, and it
    /// still returns with the same bits.
    #[test]
    fn each_file_takes_the_bytes_of_the_record(store in store()) {
        prop_assert_eq!(inner_of(&store).len(), bytes_of_the_record(&store));
    }

    /// A read accepts a file only when each field follows the rules of ADR 0185
    /// in `docs/contributor/adr`.
    #[test]
    fn a_field_that_breaks_a_rule_returns_an_error(
        column in 0..8_u32,
        series in vec(raw_series(), 0..5),
    ) {
        let follows = |(index, one): (usize, &RawSeries)| {
            let run = u64::from(one.moments.1) + u64::from(one.count) <= u64::from(column);
            let copy = series[..index]
                .get(one.values.1 as usize)
                .is_some_and(|other| other.count == one.count);
            one.count > 0
                && (one.moments.0 == TIMES_OWN || one.moments.0 == TIMES_RUN && run)
                && (one.values.0 == VALUES_BITS || one.values.0 == VALUES_COPY && copy)
        };
        let bytes = raw_file(column, &series);
        let is_correct = series.iter().enumerate().all(follows);
        prop_assert_eq!(decode(&bytes, KEY).is_ok(), is_correct);
        check_read(&bytes)?;
    }

    /// A read counts the samples of each series against one limit. The limit
    /// changes no read that stays inside it.
    #[test]
    fn a_read_returns_at_most_the_samples_of_the_limit(
        column in 0..8_u32,
        series in vec(raw_series(), 0..5),
        limit in 0..16_usize,
    ) {
        let bytes = raw_file(column, &series);
        let sum: usize = series.iter().map(|one| one.count as usize).sum();
        let read = decode_at_most(&bytes, KEY, limit);
        if sum > limit {
            prop_assert!(read.is_err(), "The file states {sum} samples.");
        } else {
            prop_assert_eq!(read, decode(&bytes, KEY));
        }
    }

    /// The format has room for 65,535 bytes of a name. A longer name loses its
    /// end, and the cut leaves each character whole.
    #[test]
    fn a_name_keeps_each_whole_character_that_fits(
        start in "[a-z]{0,4}",
        character in select(vec!['a', 'é', '…', '𝄞']),
        less in 0..8_usize,
    ) {
        let limit = usize::from(u16::MAX);
        let count = (limit + 4 - less) / character.len_utf8();
        let name = start + &character.to_string().repeat(count);
        let read = decode(&inner_of(&vec![(name.clone(), vec![(0, 0.0)])]), KEY)
            .expect("The program must read the file that it writes.");
        let kept = &read[0].0;
        prop_assert!(name.starts_with(kept.as_str()), "The file must keep the start of the name.");
        prop_assert!(kept.len() <= limit);
        prop_assert!(
            *kept == name || kept.len() + character.len_utf8() > limit,
            "The file must keep each character that fits."
        );
    }

    /// A file that lost bytes at its end gives an error, and so does a file with
    /// more bytes after its end.
    #[test]
    fn a_file_with_another_end_returns_an_error(
        store in store(),
        cut in any::<Index>(),
        more in vec(any::<u8>(), 1..20),
    ) {
        let inner = inner_of(&store);
        prop_assert!(decode(&inner[..cut.index(inner.len())], KEY).is_err());
        let longer = [inner, more].concat();
        prop_assert_eq!(decode(&longer, KEY), Err(Fault::Shape("end")));
    }

    /// A damaged file gives an error or a store. Most damage leaves the magic
    /// number, the version, and the key correct, because the read of the other
    /// fields starts after them.
    #[test]
    fn damaged_bytes_return_an_error_or_a_store(
        store in store(),
        damage in damage(),
        head in proptest::bool::weighted(0.1),
    ) {
        let mut bytes = inner_of(&store);
        let start = if head { 0 } else { MAGIC.len() + 2 + 2 + KEY.len() };
        let mut rest = bytes.split_off(start);
        for change in damage {
            change.apply(&mut rest);
        }
        bytes.append(&mut rest);
        check_read(&bytes)?;
    }

    /// A damaged gzip stream gives an error or the bytes of the correct stream,
    /// and never more bytes than the limit.
    #[test]
    fn a_damaged_gzip_stream_returns_an_error_or_the_same_bytes(
        store in store(),
        damage in damage(),
        limit in 0..2_000_u64,
    ) {
        let correct = inner_of(&store);
        let mut file = file_of(KEY, &store);
        for change in damage {
            change.apply(&mut file);
        }
        let _ = starts_as_store(&file[..]);
        match decompress_at_most(&file, limit) {
            Ok(inner) => {
                prop_assert!(inner.len() as u64 <= limit);
                prop_assert_eq!(inner, correct);
            }
            Err(fault) => prop_assert!(matches!(fault, Fault::Gzip(_) | Fault::TooLarge)),
        }
    }

    /// A store file that lost its end is still a store file, so the program
    /// keeps it for the person as a damaged file.
    #[test]
    fn a_store_file_that_lost_its_end_still_starts_as_a_store_file(
        store in store(),
        cut in any::<Index>(),
    ) {
        let file = file_of(KEY, &store);
        let length = GZIP.len() + cut.index(file.len() - GZIP.len());
        prop_assert!(starts_as_store(&file[..length]).expect("A read of memory must succeed."));
    }
}
