//! The reader and the writer of the day files of one store file.
//!
//! The program that holds the lock of the store file owns one [`DayFiles`]. The
//! module `days` holds the format. ADR 0232 and ADR 0233 in
//! `docs/contributor/adr` record the rules of this module.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use thunderbox_core::Timestamp;

use crate::days::{self, DAY_MS, Joined, Scan, day_of};
use crate::disk::{Disk, DiskFile};
use crate::file::{self, Limits};
use crate::history::Samples;
use crate::keeper::{beside, free_bad_name};
use crate::unsaved::Part;

/// The count of the day files that the program keeps: the present day and the 7
/// days before it. It is also the count of the files with a later date.
const KEPT_DAYS: usize = 8;

/// The count of the writes in a row that a sample waits for when each of them
/// returns an error. One write runs each 60 seconds, so a sample waits up to one
/// hour.
const MAX_TRIES: u32 = 60;

/// The time that the program keeps the old store file after the import, in
/// milliseconds.
const KEEP_IMPORTED_MS: i64 = 8 * DAY_MS;

/// The end of the name of the old store file after the import.
const IMPORTED: &str = ".imported";

/// A fault of a day file that the open of the files or a later write found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DayFault {
    /// A part of a day file is damaged. The program keeps each other sample of
    /// that file.
    Damaged {
        /// The day file.
        file: PathBuf,
        /// The copy of the damaged file, or `None` when the program could not
        /// write one. The damaged bytes then stay in the day file.
        copy: Option<PathBuf>,
    },
    /// The program could not copy the samples of the old store file into a day
    /// file. The old store file stays, and the next start tries again.
    NotCopied {
        /// The day file, or the old store file when the fault is there.
        file: PathBuf,
        /// The text that names the cause.
        cause: String,
    },
}

/// The day files beside one store file.
#[derive(Debug)]
pub struct DayFiles<D> {
    /// The file system.
    disk: D,
    /// The path of the store file.
    path: PathBuf,
    /// The key of this machine.
    key: String,
    /// The day of the last write, and the length of its file.
    tail: Option<(i64, u64)>,
    /// The day of the newest file whose name reached the disk in this run.
    named: Option<i64>,
    /// The samples that no write saved yet, with the count of the writes that
    /// returned an error for them.
    waiting: Vec<(Part, u32)>,
    /// The damage that the writes found since the last
    /// [`DayFiles::take_faults`].
    faults: Vec<DayFault>,
}

/// What the read of one day file found.
struct Day {
    /// What the chunks hold.
    scan: Scan,
    /// The length of the file, or the error that stops a write into the file.
    length: io::Result<u64>,
    /// `true` when the file does not exist.
    is_new: bool,
    /// The damage of the file.
    fault: Option<DayFault>,
}

impl Day {
    /// Returns a day with no sample.
    fn empty(length: io::Result<u64>, is_new: bool) -> Self {
        Self {
            scan: Scan::default(),
            length,
            is_new,
            fault: None,
        }
    }
}

/// The samples of the day files that a start reads.
pub struct Saved {
    /// The samples.
    pub samples: Joined,
    /// The newest sample of each series in the file of the present day, and
    /// whether it is a hole.
    pub newest: BTreeMap<String, (Timestamp, bool)>,
}

impl<D: Disk> DayFiles<D> {
    /// Returns the day files beside the store file at `path`. The caller holds
    /// the lock of the store file.
    pub fn new(disk: D, path: &Path, key: &str) -> Self {
        Self {
            disk,
            path: path.to_path_buf(),
            key: key.to_string(),
            tail: None,
            named: None,
            waiting: Vec::new(),
            faults: Vec::new(),
        }
    }

    /// Returns the folder of the files.
    fn folder(&self) -> &Path {
        match self.path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => Path::new("."),
        }
    }

    /// Writes `bytes` into the temporary file, and returns its path.
    ///
    /// The bytes reach the disk before the method returns. The rename that
    /// follows then leaves the old file or the new file after a stop of the
    /// machine, and never a part.
    fn write_temp(&self, bytes: &[u8]) -> io::Result<PathBuf> {
        let temp = beside(&self.path, ".tmp");
        let mut file = self.disk.create(&temp)?;
        file.write_all(bytes)?;
        file.sync()?;
        Ok(temp)
    }

    /// Reads the file of a day, and makes its end ready for a write.
    ///
    /// The method returns the samples from `from` to `to`. It cuts an incomplete
    /// chunk off the end of the file. A stop of the program or of the machine
    /// leaves such an end, so this is no damage. For damage, the method writes a
    /// copy of the file to a name with `.bad`, and then leaves only the whole
    /// chunks in the file.
    fn read_day(&self, day: i64, from: Timestamp, to: Timestamp) -> Day {
        let file = days::file_of(&self.path, day);
        let refuse = |cause: &str| {
            let text = format!("The file {} {cause}", file.display());
            Day::empty(Err(io::Error::other(text)), false)
        };
        match self.disk.about(&file) {
            Err(error) => return Day::empty(Err(error), false),
            Ok(None) => return Day::empty(Ok(0), true),
            // A read of a pipe could wait for ever.
            Ok(Some(about)) if !about.is_file => return refuse("is no regular file."),
            Ok(Some(about)) if about.length == 0 => return Day::empty(Ok(0), false),
            Ok(Some(_)) => {}
        }
        let bytes = match self.disk.read(&file, u64::MAX) {
            Ok(bytes) => bytes,
            Err(error) => return Day::empty(Err(error), false),
        };
        let start = day.saturating_mul(DAY_MS);
        let moments = start..start.saturating_add(DAY_MS).min(to.saturating_add(1));
        let scan = days::scan(&bytes, &self.key, &moments, from, Limits::default());
        if let Some(fault) = &scan.stop {
            let length = refuse(&format!("takes no more samples. {fault}")).length;
            return Day {
                scan,
                length,
                is_new: false,
                fault: None,
            };
        }
        if scan.whole.is_empty()
            && !days::CHUNK_START.starts_with(&bytes)
            && !file::starts_as_store(bytes.as_slice()).unwrap_or(false)
        {
            return refuse("is no file of this program.");
        }
        let (length, fault) = if scan.is_damaged {
            let (length, copy) = match self.repair(&file, &bytes, &scan) {
                Ok((length, copy)) => (length, Some(copy)),
                // The file keeps its bytes, and a write still adds its chunk after
                // them.
                Err(_) => (bytes.len() as u64, None),
            };
            (Ok(length), Some(DayFault::Damaged { file, copy }))
        } else {
            let end = scan.whole.last().map_or(0, |place| place.end) as u64;
            let cut = if scan.is_cut {
                self.disk.cut(&file, end)
            } else {
                Ok(())
            };
            (cut.map(|()| end), None)
        };
        Day {
            scan,
            length,
            is_new: false,
            fault,
        }
    }

    /// Writes a copy of a damaged day file, and then leaves only the whole chunks
    /// in the file. It returns the new length and the path of the copy.
    fn repair(&self, file: &Path, bytes: &[u8], scan: &Scan) -> io::Result<(u64, PathBuf)> {
        let copy = free_bad_name(&self.disk, &self.path)?;
        self.disk.rename(&self.write_temp(bytes)?, &copy)?;
        self.disk.sync_folder(self.folder())?;
        let whole: Vec<u8> = scan
            .whole
            .iter()
            .filter_map(|place| bytes.get(place.clone()))
            .flatten()
            .copied()
            .collect();
        self.disk.rename(&self.write_temp(&whole)?, file)?;
        self.disk.sync_folder(self.folder())?;
        Ok((whole.len() as u64, copy))
    }

    /// Returns the samples of the day files from `from` to `now`, and adds the
    /// damage of a file to `faults`.
    ///
    /// The method reads the whole file of the present day, because the first write
    /// needs the newest sample of each series there. It reads no file of a later
    /// date, because a wrong clock leaves such a file. A file that it cannot use
    /// gives no sample, and the other files still give theirs.
    pub fn read(&mut self, from: Timestamp, now: Timestamp, faults: &mut Vec<DayFault>) -> Saved {
        let today = day_of(now);
        let mut samples = Joined::new();
        let mut newest = BTreeMap::new();
        for day in day_of(from).min(today)..=today {
            let found = self.read_day(day, from, now);
            faults.extend(found.fault);
            for (name, more) in found.scan.samples {
                let held: &mut Samples = samples.entry(name).or_default();
                if held.is_empty() {
                    *held = more;
                } else {
                    more.iter().for_each(|sample| held.push_back(sample));
                }
            }
            if day == today {
                newest = found.scan.newest;
                self.tail = match found.length {
                    Ok(length) if !found.is_new => Some((day, length)),
                    _ => None,
                };
            }
        }
        Saved { samples, newest }
    }

    /// Returns the days of the files in the folder, in order.
    ///
    /// # Errors
    ///
    /// This method returns an error when the system cannot list the folder.
    fn days(&self) -> io::Result<Vec<i64>> {
        let mut days: Vec<i64> = self
            .disk
            .names(self.folder())?
            .iter()
            .filter_map(|name: &std::ffi::OsString| days::day_of_name(&self.path, OsStr::new(name)))
            .collect();
        days.sort_unstable();
        Ok(days)
    }

    /// Returns `true` when the folder holds the file of a day before `day`.
    pub fn has_older(&self, day: i64) -> bool {
        // A folder that the system cannot list costs one hole too many.
        self.days()
            .map_or(true, |days| days.first().is_some_and(|first| *first < day))
    }

    /// Writes the samples of `new`, and each sample that an earlier write did not
    /// save.
    ///
    /// The method writes one chunk for each part at the end of the file of its
    /// day. A day whose file takes no sample costs no other day.
    ///
    /// # Errors
    ///
    /// This method returns the first error of a day. The samples of that day wait
    /// for the next [`MAX_TRIES`] writes.
    pub fn save(&mut self, new: Vec<Part>, now: Timestamp) -> io::Result<()> {
        self.waiting.extend(new.into_iter().map(|part| (part, 0)));
        let days: BTreeSet<i64> = self.waiting.iter().map(|(part, _)| part.day).collect();
        let mut result = Ok(());
        for day in days {
            match self.append(day, now) {
                Ok(()) => self.waiting.retain(|(part, _)| part.day != day),
                Err(error) => {
                    for (part, tries) in &mut self.waiting {
                        *tries += u32::from(part.day == day);
                    }
                    self.waiting.retain(|(_, tries)| *tries < MAX_TRIES);
                    result = result.and(Err(error));
                }
            }
        }
        result
    }

    /// Returns the damage that the writes found since the last call.
    pub fn take_faults(&mut self) -> Vec<DayFault> {
        std::mem::take(&mut self.faults)
    }

    /// Appends the parts of one day to its file.
    fn append(&mut self, day: i64, now: Timestamp) -> io::Result<()> {
        let mut bytes = Vec::new();
        for (part, _) in self.waiting.iter().filter(|(part, _)| part.day == day) {
            let series: Vec<(&str, &Samples)> = part
                .series
                .iter()
                .map(|(name, samples)| (name.as_str(), samples))
                .collect();
            file::write(&self.key, &series, &mut bytes)?;
        }
        let file = days::file_of(&self.path, day);
        // Another length means that the last write did not end, or that a person
        // changed the file. An error below also leaves no tail, so the next
        // write reads the file again.
        let held = match self.tail.take().filter(|(own, _)| *own == day) {
            Some((_, length)) => self
                .disk
                .about(&file)?
                .is_some_and(|about| about.length == length)
                .then_some(length),
            None => None,
        };
        let (length, is_new) = match held {
            Some(length) => (length, false),
            None => {
                // The read needs no sample, so it takes those after the last moment.
                let found = self.read_day(day, Timestamp::MAX, Timestamp::MAX);
                self.faults.extend(found.fault);
                (found.length?, found.is_new)
            }
        };
        let mut open = self.disk.append(&file)?;
        open.write_all(&bytes)?;
        open.sync()?;
        drop(open);
        // The name of the file must reach the disk too. An earlier program can have
        // made the file and then stopped, so the first write of this run also waits.
        if held.is_none() || self.named != Some(day) {
            self.disk.sync_folder(self.folder())?;
            self.named = Some(day);
        }
        self.tail = Some((day, length + bytes.len() as u64));
        if is_new {
            self.delete_old(now);
        }
        Ok(())
    }

    /// Deletes the day files that are not among the newest [`KEPT_DAYS`], and the
    /// old store file [`KEEP_IMPORTED_MS`] after its import.
    ///
    /// The method counts files and not dates, so a clock that is wrong for a
    /// short time costs one file for each new date. A file with a later date than
    /// today does not count among them. The method keeps at most [`KEPT_DAYS`] of
    /// those files too, and the latest go first.
    ///
    /// A file that the method cannot delete stays until the next call, because it
    /// costs no sample.
    pub fn delete_old(&self, now: Timestamp) {
        let today = day_of(now);
        let days = self.days().unwrap_or_default();
        let (past, later) = days.split_at(days.partition_point(|day| *day <= today));
        let past = past.iter().rev().skip(KEPT_DAYS);
        for day in past.chain(later.iter().skip(KEPT_DAYS)) {
            let file = days::file_of(&self.path, *day);
            if self.is_own(&file) {
                let _ = self.disk.remove(&file);
            }
        }
        let imported = beside(&self.path, IMPORTED);
        if let Ok(Some(about)) = self.disk.about(&imported)
            && now.saturating_sub(about.changed) > KEEP_IMPORTED_MS
        {
            let _ = self.disk.remove(&imported);
        }
    }

    /// Returns `true` for a day file that holds samples of this machine, and for
    /// an empty file.
    fn is_own(&self, file: &Path) -> bool {
        match self.disk.about(file) {
            Ok(Some(about)) if about.is_file => {}
            _ => return false,
        }
        self.disk.read(file, u64::MAX).is_ok_and(|bytes| {
            let none = 0..0;
            let scan = days::scan(&bytes, &self.key, &none, 0, Limits::default());
            bytes.is_empty() || scan.is_own
        })
    }

    /// Copies the samples of the old store file into the day files, and then
    /// takes that file out of use. It returns `true` when it did both.
    ///
    /// The method joins each day with the samples of its file, as
    /// [`days::join`] states. It writes the result to a temporary file, reads that
    /// file again, and compares the samples. Only then does it rename the
    /// file. The store file keeps its name until the files of all days are on the
    /// disk. A stop at any step therefore loses no sample, and the next start
    /// repeats the steps with the same result.
    ///
    /// A day whose file takes no sample leaves the store file in its place. The
    /// other days still get their samples.
    pub fn import(&mut self, saved: &Joined, faults: &mut Vec<DayFault>) -> bool {
        self.tail = None;
        let samples = saved.values().flat_map(Samples::iter);
        let days: BTreeSet<i64> = samples.map(|(at, _)| day_of(at)).collect();
        let before = faults.len();
        for day in &days {
            let mut samples = Joined::new();
            for (name, all) in saved {
                let of_day = all.iter().filter(|(at, _)| day_of(*at) == *day);
                let of_day: Samples = of_day.collect();
                if !of_day.is_empty() {
                    samples.insert(name.clone(), of_day);
                }
            }
            // The samples before the store file can lie in the file of an earlier
            // day.
            let starts = days.first() == Some(day) && self.has_older(*day);
            if let Err(error) = self.import_day(*day, samples, starts, faults) {
                faults.push(DayFault::NotCopied {
                    file: days::file_of(&self.path, *day),
                    cause: error.to_string(),
                });
            }
        }
        let is_complete = !faults[before..]
            .iter()
            .any(|fault| matches!(fault, DayFault::NotCopied { .. }));
        if !is_complete {
            return false;
        }
        if let Err(error) = self.retire() {
            faults.push(DayFault::NotCopied {
                file: self.path.clone(),
                cause: error.to_string(),
            });
            return false;
        }
        true
    }

    /// Joins the samples of one day of the store file with the file of that day.
    ///
    /// `starts` is `true` when the samples follow the file of an earlier day. The
    /// method then adds a hole at the start of the day, as [`mark_start`] states.
    fn import_day(
        &self,
        day: i64,
        mut samples: Joined,
        starts: bool,
        faults: &mut Vec<DayFault>,
    ) -> io::Result<()> {
        let found = self.read_day(day, Timestamp::MIN, Timestamp::MAX);
        let has_no_copy = matches!(found.fault, Some(DayFault::Damaged { copy: None, .. }));
        faults.extend(found.fault);
        found.length?;
        if has_no_copy {
            return Err(io::Error::other(
                "The file is damaged, and the program could not write a copy of it.",
            ));
        }
        if starts {
            mark_start(day, &mut samples, &found.scan.samples);
        }
        let held = found.scan.samples;
        let joined = days::join(&samples, &held);
        drop(samples);
        if days::are_same(&joined, &held) {
            // A program that stopped can have left bytes that no sync covered.
            return self.disk.append(&days::file_of(&self.path, day))?.sync();
        }
        drop(held);
        let temp = self.write_temp(&days::chunks_of(&self.key, &joined)?)?;
        if !days::holds(&self.disk.read(&temp, u64::MAX)?, &self.key, &joined) {
            return Err(io::Error::other(
                "The file that the program wrote does not hold each sample.",
            ));
        }
        self.disk.rename(&temp, &days::file_of(&self.path, day))
    }

    /// Takes the store file out of use after the import.
    ///
    /// The first import keeps the file under another name for some days. A person
    /// who returns to an older release can rename it again.
    fn retire(&self) -> io::Result<()> {
        // The names of the day files must reach the disk before the store file
        // goes.
        self.disk.sync_folder(self.folder())?;
        let imported = beside(&self.path, IMPORTED);
        if self.disk.is_free(&imported)? {
            self.disk.rename(&self.path, &imported)?;
        } else {
            self.disk.remove(&self.path)?;
        }
        // The old file must not return after a stop of the machine, because its
        // samples win over those of a day file.
        self.disk.sync_folder(self.folder())
    }
}

/// Adds a hole at the start of the day to the series of the store file.
///
/// `held` holds the samples of the day file. The function changes only a series
/// with no earlier sample there.
/// A series with a sample before it gets its hole from the join of the two files.
fn mark_start(day: i64, series: &mut Joined, held: &Joined) {
    let start = day.saturating_mul(DAY_MS);
    for (name, samples) in series {
        let Some((first, value)) = samples.front() else {
            continue;
        };
        let held = held.get(name).and_then(Samples::front);
        let follows = held.is_some_and(|(at, _)| at <= first);
        if !follows && !value.is_nan() && start < first {
            let hole = std::iter::once((start, f64::NAN));
            *samples = hole.chain(samples.iter()).collect();
        }
    }
}

#[cfg(test)]
#[path = "day_files_tests.rs"]
mod tests;
