//! The reader of the day files, and the join of their samples with the store
//! file.
//!
//! A day file holds the samples of one UTC day. It stands beside the store file,
//! and its name ends in the date of the day. Its content is a sequence of
//! chunks. A chunk is one whole gzip stream in the format of the module `file`.
//! ADR 0231 in `docs/contributor/adr` records the rules of this module.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use thunderbox_core::Timestamp;

use crate::file::{self, Fault, Limits, Series};
use crate::keeper::beside;

/// The length of a UTC day, in milliseconds.
const DAY_MS: i64 = 86_400_000;

/// The first bytes of each chunk: the two bytes of gzip, the number 8 of the
/// method, and the flags. The writer of the chunks sets no flag.
///
/// The search after a damaged chunk looks for these bytes. They can also occur
/// inside a chunk. The read at such a place then returns an error, and the
/// search continues.
const CHUNK_START: [u8; 4] = [0x1f, 0x8b, 8, 0];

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

/// Returns the path of the day file that holds the moment `at`.
pub fn file_of(path: &Path, at: Timestamp) -> PathBuf {
    beside(path, &suffix(at.div_euclid(DAY_MS)))
}

/// The samples of each series, by the name of the series. The moments of each
/// series rise, and one moment can stand in it more than once.
type Joined = BTreeMap<String, Vec<(Timestamp, f64)>>;

/// Adds the samples of one chunk to the samples of the chunks before it.
///
/// The function drops each sample outside `moments`. For each series, the chunk
/// replaces the older samples that are not before its first sample. Such samples
/// come from a clock that moved back, or from a chunk that stands in the file
/// twice. A sample inside the chunk also drops each later sample before it, as
/// [`crate::history::History::push`] does.
fn add_chunk(joined: &mut Joined, chunk: Vec<Series>, moments: &Range<Timestamp>) {
    for (name, samples) in chunk {
        let mut samples = samples
            .into_iter()
            .filter(|(at, _)| moments.contains(at))
            .peekable();
        let Some(&(first, _)) = samples.peek() else {
            continue;
        };
        let held = joined.entry(name).or_default();
        while held.last().is_some_and(|(at, _)| *at >= first) {
            held.pop();
        }
        for (at, value) in samples {
            while held.last().is_some_and(|(before, _)| *before > at) {
                held.pop();
            }
            held.push((at, value));
        }
    }
}

/// Reads the chunks of one day file, and returns their samples.
///
/// The function skips a damaged chunk and a chunk of another machine. It also skips
/// a chunk that is not complete at the end of the file. After damage, it looks for
/// the next place that starts as a chunk does. `limits` applies to the sum of
/// all chunks. The function stops at the chunk that passes a limit, and it
/// returns the samples before that chunk.
///
/// A file with a chunk of a higher version of the format gives no sample. A
/// later release wrote that file, and only that release knows what the chunk
/// says about the others.
fn read_chunks(bytes: &[u8], key: &str, moments: &Range<Timestamp>, mut limits: Limits) -> Joined {
    let mut joined = Joined::new();
    let mut inner = Vec::new();
    let mut at = 0;
    while let Some(next) = bytes[at..]
        .windows(CHUNK_START.len())
        .position(|four| four == CHUNK_START)
    {
        at += next;
        inner.clear();
        let length = file::decompress_first(&bytes[at..], limits.bytes, &mut inner);
        limits.bytes = limits.bytes.saturating_sub(inner.len() as u64);
        match length {
            Ok(length) => at += length,
            Err(Fault::TooLarge) => break,
            // The next place can be inside this damaged chunk.
            Err(_) => {
                at += 1;
                continue;
            }
        }
        match file::decode_at_most(&inner, key, limits.samples) {
            Ok(chunk) => {
                let count: usize = chunk.iter().map(|(_, samples)| samples.len()).sum();
                limits.samples -= count;
                add_chunk(&mut joined, chunk, moments);
            }
            Err(Fault::Version(version)) if version > file::VERSION => return Joined::new(),
            Err(Fault::TooMany) => break,
            Err(_) => {}
        }
    }
    joined
}

/// Returns the samples from `from` to `to` of the day files beside the store
/// file at `path`.
///
/// `to` is the present moment, so the function reads no file of a later date. A
/// clock that was wrong can leave such a file. The function also drops each
/// sample outside the day of the name of its file.
///
/// The function changes no file. A day file that does not exist, that is no
/// regular file, or that the system cannot read gives no sample. Each other day
/// still gives its samples.
pub fn read(path: &Path, key: &str, from: Timestamp, to: Timestamp) -> Vec<Series> {
    let mut all = Joined::new();
    for day in from.div_euclid(DAY_MS)..=to.div_euclid(DAY_MS) {
        let start = day * DAY_MS;
        let file = file_of(path, start);
        // A read of a pipe could wait for ever.
        if !fs::metadata(&file).is_ok_and(|about| about.is_file()) {
            continue;
        }
        let Ok(bytes) = fs::read(&file) else {
            continue;
        };
        let moments = start.max(from)..(start + DAY_MS).min(to + 1);
        for (name, mut samples) in read_chunks(&bytes, key, &moments, Limits::default()) {
            all.entry(name).or_default().append(&mut samples);
        }
    }
    all.into_iter().collect()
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
pub fn join(store: Vec<Series>, days: Vec<Series>) -> Vec<Series> {
    let mut days: Joined = days.into_iter().collect();
    let mut out = Vec::with_capacity(store.len().max(days.len()));
    for (name, samples) in store {
        let samples = match days.remove(&name) {
            Some(held) => join_series(&samples, &held),
            None => samples,
        };
        out.push((name, samples));
    }
    out.extend(days);
    out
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
                let half = i64::try_from((i128::from(at) - i128::from(last)) / 2).unwrap_or(0);
                if half > 0 {
                    out.push((last + half, f64::NAN));
                }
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
