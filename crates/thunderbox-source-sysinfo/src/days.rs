//! The format of the day files, and the join of their samples with the store
//! file.
//!
//! A day file holds the samples of one UTC day. It stands beside the store file,
//! and its name ends in the date of the day. Its content is a sequence of
//! chunks. A chunk is one whole gzip stream in the format of the module `file`.
//! The module `day_files` reads and writes the files. ADR 0231 and ADR 0232 in
//! `docs/contributor/adr` record the rules of this module.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::ops::Range;
use std::path::{Path, PathBuf};

use thunderbox_core::Timestamp;

use crate::file::{self, Fault, FirstFault, Limits, Series};
use crate::history::{Samples, hole_between};
use crate::keeper::beside;

/// The length of a UTC day, in milliseconds.
pub const DAY_MS: i64 = 86_400_000;

/// The first bytes of each chunk: the two bytes of gzip, the number 8 of the
/// method, and the flags. The writer of the chunks sets no flag.
///
/// The search after a damaged chunk looks for these bytes. They can also occur
/// inside a chunk. The read at such a place then returns an error, and the
/// search continues.
pub const CHUNK_START: [u8; 4] = [0x1f, 0x8b, 8, 0];

/// Returns the end of the name of a day file, such as `.2026-12-31`.
///
/// `day` is the count of the days since 1970-01-01 in UTC. The function uses
/// the Gregorian calendar.
fn suffix(day: i64) -> String {
    // The calendar repeats after 400 years, which hold 146,097 days. The count
    // starts on 0000-03-01, so a leap day is the last day of its year.
    let days = day + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // The months count from March.
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(".{year:04}-{month:02}-{date:02}")
}

/// Returns the day that holds the moment `at`, as the count of the days since
/// 1970-01-01 in UTC.
pub fn day_of(at: Timestamp) -> i64 {
    at.div_euclid(DAY_MS)
}

/// Returns the path of the day file of the day `day`.
pub fn file_of(path: &Path, day: i64) -> PathBuf {
    beside(path, &suffix(day))
}

/// Returns the day of the day file with the name `name`, or `None` for each other
/// name. The file stands beside the store file at `path`.
pub fn day_of_name(path: &Path, name: &OsStr) -> Option<i64> {
    let store = path.file_name()?.as_encoded_bytes();
    let date = name.as_encoded_bytes().strip_prefix(store)?;
    let number = |range: Range<usize>| -> Option<i64> {
        let digits = date.get(range)?;
        digits.iter().all(u8::is_ascii_digit).then(|| {
            digits
                .iter()
                .fold(0, |sum, digit| sum * 10 + i64::from(digit - b'0'))
        })
    };
    let (year, month, date_of_month) = (number(1..5)?, number(6..8)?, number(9..11)?);
    // The years and the months count from March, as in `suffix`.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let of_year = (153 * month + 2) / 5 + date_of_month - 1;
    let day =
        year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + of_year
            - 719_468;
    // This step rejects each other form, such as a date that no month holds.
    (suffix(day).as_bytes() == date).then_some(day)
}

/// The samples of each series, by the name of the series. The moments of each
/// series rise, and one moment can stand in it more than once.
///
/// The blocks of [`Samples`] take no more room than the samples need. A vector
/// that grows takes up to two times that room.
pub type Joined = BTreeMap<String, Samples>;

/// Adds the samples of one chunk to the samples of the chunks before it.
///
/// The function drops each sample outside `moments`. A sample also drops each
/// later sample before it in its chunk, as [`crate::history::History::push`]
/// does.
///
/// For each series, the chunk replaces the older samples from its first value to
/// its last sample. Such samples come from a clock that moved back, or from a
/// chunk that stands in the file twice. The samples after the chunk stay, so a
/// clock that is wrong for a short time hides only that time. A hole before the
/// first value replaces nothing, because it only marks the start of a run.
pub fn add_chunk(joined: &mut Joined, chunk: Vec<Series>, moments: &Range<Timestamp>) {
    for (name, all) in chunk {
        let mut samples: Vec<(Timestamp, f64)> = Vec::with_capacity(all.len());
        for (at, value) in all {
            if !moments.contains(&at) {
                continue;
            }
            while samples.last().is_some_and(|(before, _)| *before > at) {
                samples.pop();
            }
            samples.push((at, value));
        }
        let Some(&(first, _)) = samples.first() else {
            continue;
        };
        let series = joined.entry(name).or_default();
        // Only the samples from the first moment of the chunk can change.
        let mut held: Vec<(Timestamp, f64)> = Vec::new();
        while let Some(last) = series.back().filter(|(last, _)| *last >= first) {
            held.push(last);
            series.pop_back();
        }
        held.reverse();
        let holes = samples.iter().take_while(|(_, value)| value.is_nan());
        let values = samples.split_off(holes.count());
        samples.retain(|(at, _)| held.binary_search_by_key(at, |(own, _)| *own).is_err());
        if let (Some(&(from, _)), Some(&(to, _))) = (values.first(), values.last()) {
            let start = held.partition_point(|(at, _)| *at < from);
            let end = held.partition_point(|(at, _)| *at <= to);
            held.splice(start..end, values);
        }
        for (at, value) in samples {
            let place = held.partition_point(|(own, _)| *own < at);
            held.insert(place, (at, value));
        }
        for sample in held {
            series.push_back(sample);
        }
    }
}

/// What the bytes of one day file hold.
#[derive(Debug, Default)]
pub struct Scan {
    /// The samples of the chunks.
    pub samples: Joined,
    /// The newest sample of each series inside the moments of the scan.
    /// The value tells whether it is a hole.
    pub newest: BTreeMap<String, (Timestamp, bool)>,
    /// The place of each whole chunk in the file. A chunk of another machine or
    /// of a lower version is whole too.
    pub whole: Vec<Range<usize>>,
    /// `true` when a chunk holds the samples of this machine.
    pub is_own: bool,
    /// `true` when the file holds bytes that are no chunk, before its end.
    pub is_damaged: bool,
    /// `true` when the file ends inside a chunk.
    pub is_cut: bool,
    /// The fault that stopped the scan before the end of the file: a higher
    /// version of the format, or a limit.
    pub stop: Option<Fault>,
}

/// Reads the chunks of one day file, and joins their samples.
///
/// The function takes the samples inside `moments` that are not before `from`.
/// [`scan_chunks`] states how it reads the chunks, and [`add_chunk`] states how it
/// joins them.
///
/// A file with a chunk of a higher version of the format gives no sample. A
/// later release wrote that file, and only that release knows what the chunk
/// says about the others.
pub fn scan(
    bytes: &[u8],
    key: &str,
    moments: &Range<Timestamp>,
    from: Timestamp,
    limits: Limits,
) -> Scan {
    let wanted = moments.start.max(from)..moments.end;
    let mut samples = Joined::new();
    let mut scan = scan_chunks(bytes, key, moments, limits, |chunk| {
        add_chunk(&mut samples, chunk, &wanted);
    });
    if !matches!(scan.stop, Some(Fault::Version(_))) {
        scan.samples = samples;
    }
    scan
}

/// Returns `true` when a file holds the samples of `joined`, with the same bits
/// and in the same order.
///
/// The function compares one chunk at a time, so it holds no second copy of the
/// samples.
pub fn holds(bytes: &[u8], key: &str, joined: &Joined) -> bool {
    let rest = joined.iter().map(|(name, own)| (name.as_str(), own.iter()));
    let mut rest: BTreeMap<&str, _> = rest.collect();
    let mut is_same = true;
    let all = Timestamp::MIN..Timestamp::MAX;
    scan_chunks(bytes, key, &all, Limits::default(), |chunk| {
        for (name, samples) in chunk {
            is_same &= rest.get_mut(name.as_str()).is_some_and(|own| {
                let mut samples = samples.into_iter();
                samples.all(|sample| own.next().is_some_and(|own| is_equal(own, sample)))
            });
        }
    });
    is_same && rest.into_values().all(|mut own| own.next().is_none())
}

/// Returns `true` for two samples with the same moment and the same bits.
fn is_equal(a: (Timestamp, f64), b: (Timestamp, f64)) -> bool {
    a.0 == b.0 && a.1.to_bits() == b.1.to_bits()
}

/// Reads the chunks of one day file, and gives each one to `take`. It holds one
/// chunk at a time.
///
/// The result holds no sample. Its newest samples are those inside `moments`.
/// The function skips a damaged chunk and a chunk of another machine. It also skips a
/// chunk that is not complete at the end of the file. After damage, it looks for
/// the next place that starts as a chunk does. `limits` applies to the sum of
/// all chunks. The function stops at the chunk that passes a limit, and at a
/// chunk of a higher version of the format.
fn scan_chunks(
    bytes: &[u8],
    key: &str,
    moments: &Range<Timestamp>,
    mut limits: Limits,
    mut take: impl FnMut(Vec<Series>),
) -> Scan {
    let mut scan = Scan::default();
    let mut inner = Vec::new();
    // The end of the last whole chunk, and the place of the next search.
    let (mut end, mut at) = (0, 0);
    let mut ends_early = false;
    while let Some(next) = bytes[at..]
        .windows(CHUNK_START.len())
        .position(|four| four == CHUNK_START)
    {
        at += next;
        inner.clear();
        let length = file::decompress_first(&bytes[at..], limits.bytes, &mut inner);
        limits.bytes = limits.bytes.saturating_sub(inner.len() as u64);
        let length = match length {
            Ok(length) => length,
            Err(FirstFault::TooLarge) => {
                scan.stop = Some(Fault::TooLarge);
                return scan;
            }
            // The next place can be inside this damaged chunk.
            Err(fault) => {
                if at == end {
                    ends_early = matches!(fault, FirstFault::Cut);
                }
                at += 1;
                continue;
            }
        };
        scan.is_damaged |= at > end;
        let place = at..at + length;
        at = place.end;
        end = place.end;
        ends_early = false;
        match file::decode_at_most(&inner, key, limits.samples) {
            Ok(chunk) => {
                let count: usize = chunk.iter().map(|(_, samples)| samples.len()).sum();
                limits.samples -= count;
                scan.is_own = true;
                scan.whole.push(place);
                for (name, samples) in &chunk {
                    let inside = samples.iter().filter(|(at, _)| moments.contains(at));
                    if let Some(&(at, value)) = inside.max_by_key(|(at, _)| *at)
                        && scan.newest.get(name).is_none_or(|(held, _)| *held <= at)
                    {
                        scan.newest.insert(name.clone(), (at, value.is_nan()));
                    }
                }
                take(chunk);
            }
            Err(Fault::Version(version)) if version > file::VERSION => {
                return Scan {
                    stop: Some(Fault::Version(version)),
                    ..Scan::default()
                };
            }
            Err(Fault::TooMany) => {
                scan.stop = Some(Fault::TooMany);
                return scan;
            }
            Err(Fault::Version(_) | Fault::Machine(_)) => scan.whole.push(place),
            Err(_) => scan.is_damaged = true,
        }
    }
    let rest = &bytes[end..];
    if !rest.is_empty() {
        scan.is_cut = ends_early || CHUNK_START.starts_with(rest);
        scan.is_damaged |= !scan.is_cut;
    }
    scan
}

/// The time that one chunk of a rewritten day file covers, in milliseconds.
///
/// Damage in one chunk then costs one hour and not the day.
const HOUR_MS: i64 = 3_600_000;

/// Returns the chunks that hold `samples`, with one chunk for each hour.
///
/// # Errors
///
/// This function returns an error when the encode returns one.
pub fn chunks_of(key: &str, samples: &Joined) -> std::io::Result<Vec<u8>> {
    let hour = |at: Timestamp| at.div_euclid(HOUR_MS);
    let rest = samples.iter();
    let mut rest: BTreeMap<&str, _> = rest
        .map(|(name, samples)| (name.as_str(), samples.iter().peekable()))
        .collect();
    let mut out = Vec::new();
    while let Some(next) = rest
        .values_mut()
        .filter_map(|samples| samples.peek())
        .map(|(at, _)| hour(*at))
        .min()
    {
        let mut chunk: Vec<(&str, Samples)> = Vec::new();
        for (name, samples) in &mut rest {
            let of_hour = std::iter::from_fn(|| samples.next_if(|(at, _)| hour(*at) <= next));
            chunk.push((name, of_hour.collect()));
        }
        let chunk: Vec<(&str, &Samples)> = chunk.iter().map(|(name, s)| (*name, s)).collect();
        file::write(key, &chunk, &mut out)?;
    }
    Ok(out)
}

/// Returns `true` when both hold the same moments with the same bits.
pub fn are_same(a: &Joined, b: &Joined) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|((name, a), (other, b))| {
            name == other
                && a.len() == b.len()
                && a.iter().zip(b.iter()).all(|(a, b)| is_equal(a, b))
        })
}

/// Joins the samples of the store file with the samples of the day files.
///
/// The result holds each moment of both. One program can have written a moment
/// into both files, so these rules apply to a moment that both hold:
///
/// - The result takes the samples of the store file, and not those of the day
///   file. No sample then counts twice.
/// - When the store file holds only holes there, the result takes the samples of
///   the day file.
///
/// A program of an older release reads no day file, so it writes no hole after
/// the samples of one. The function adds that hole halfway between the last
/// sample of the day file and the first sample of the store file. It adds none
/// when the day file also holds that first moment, because the store file then
/// continues the same samples.
pub fn join(store: &Joined, days: &Joined) -> Joined {
    let names: BTreeSet<&String> = store.keys().chain(days.keys()).collect();
    names
        .into_iter()
        .map(|name| {
            let joined = match (store.get(name), days.get(name)) {
                (Some(of_store), Some(of_days)) => {
                    let [of_store, of_days] =
                        [of_store, of_days].map(|own| own.iter().collect::<Vec<_>>());
                    join_series(&of_store, &of_days).into_iter().collect()
                }
                // A clone of a series copies no sample.
                (own, other) => own.or(other).cloned().unwrap_or_default(),
            };
            (name.clone(), joined)
        })
        .collect()
}

/// Joins the samples of one series, as [`join`] states.
fn join_series(store: &[(Timestamp, f64)], day: &[(Timestamp, f64)]) -> Vec<(Timestamp, f64)> {
    let mut out: Vec<(Timestamp, f64)> = Vec::with_capacity(store.len().max(day.len()) + 1);
    let (mut left, mut right) = (store, day);
    let mut is_first = true;
    while !left.is_empty() || !right.is_empty() {
        let next = [left.first(), right.first()];
        let at = next.into_iter().flatten().map(|(at, _)| *at).min();
        let Some(at) = at else { break };
        let of_store = take_moment(&mut left, at);
        let of_day = take_moment(&mut right, at);
        if is_first && !of_store.is_empty() {
            is_first = false;
            if let Some(&(last, value)) = out.last()
                && of_day.is_empty()
                && !value.is_nan()
                && !of_store[0].1.is_nan()
            {
                out.extend(hole_between(last, at).map(|hole| (hole, f64::NAN)));
            }
        }
        let holds_value = of_store.iter().any(|(_, value)| !value.is_nan());
        out.extend(if holds_value || of_day.is_empty() {
            of_store
        } else {
            of_day
        });
    }
    out
}

/// Removes the samples of the moment `at` from the start of `samples`, and
/// returns them.
fn take_moment<'a>(samples: &mut &'a [(Timestamp, f64)], at: Timestamp) -> &'a [(Timestamp, f64)] {
    let count = samples.iter().take_while(|(own, _)| *own == at).count();
    let (taken, rest) = samples.split_at(count);
    *samples = rest;
    taken
}

#[cfg(test)]
#[path = "days_tests.rs"]
mod tests;
