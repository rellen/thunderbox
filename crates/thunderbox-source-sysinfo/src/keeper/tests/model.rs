//! The state model of the keeper.
//!
//! The test makes sequences of actions at random. Four programs of one machine act
//! on one folder. Two of them are of an older release, which reads and writes the
//! store file alone. After each action, the test compares the files with a plain map
//! of the samples.
//!
//! The disk is in memory, and the clock is a number, so no test waits. The
//! three locks are the real ones, in a folder of their own. ADR 0232 in
//! `docs/contributor/adr` records the rules, and what this test cannot prove.

use std::collections::BTreeSet;

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::{RngSeed, contextualize_config};

use super::locks::ask;
use super::*;
use crate::day_files::DayFault;
use crate::days::{DAY_MS, day_of, day_of_name};
use crate::disk::DiskFile;
use crate::file::Limits;
use crate::history::{MAX_HISTORY_MS, Samples};
use crate::logger::HISTORY_MS;
use crate::test_disk::{Kind, Machine, MemoryDisk, Plan};

/// Noon of 2026-12-31 in UTC.
const START: Timestamp = 1_798_718_400_000;

const SERIES: [&str; 2] = ["cpu", "memory"];

/// The index of a series, and a moment.
type Key = (usize, Timestamp);

/// A step that does not end.
#[derive(Debug, Clone, Copy)]
struct Stop {
    after: u32,
    how: How,
    part: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// The step returns an error.
    Error,
    /// The program stops.
    Program,
    /// The machine stops. The number chooses what the disk loses.
    Power(u64),
}

#[derive(Debug, Clone)]
enum Action {
    /// The program that runs takes samples, one each `step` seconds.
    Take { count: u8, step: u8 },
    /// The thread of the program writes.
    Save(Option<Stop>),
    /// A program tries to start.
    Start(u8, Option<Stop>),
    /// The program stops in order.
    End(Option<Stop>),
    /// The program or the machine stops between two writes.
    Halt(How),
    /// A dashboard program starts or stops to ask a logger for the files.
    Ask,
    /// The logger reads the request.
    Serve,
    /// The clock jumps.
    Clock(Timestamp),
    /// The clock reaches a later day.
    NextDay(u8),
    /// A bit of a day file changes.
    Damage(Index, Index, u8),
    /// A day file loses its end.
    Cut(Index, Index),
    /// A bit of the store file changes.
    DamageStore(Index, u8),
    /// A person, or a later release, puts a file at the name of a day.
    Foreign(i8, bool),
}

/// One program of the four.
struct Run {
    disk: MemoryDisk,
    shared: Arc<Shared>,
    /// The files of a program of this release, or `None` for an older one.
    files: Option<DayFiles<MemoryDisk>>,
    request: Option<Request>,
    _locks: Held,
    /// The day of the start. A hole of the start can wait for the file of that day.
    first_day: i64,
    /// The samples of this release that no write reported as saved.
    pending: Vec<Pending>,
    /// The samples that an older program holds in its memory.
    memory: BTreeMap<Key, f64>,
    /// The moment of the last sample of this run, and its value.
    last: Option<(Timestamp, f64)>,
    /// The day of the last sample before each long time with no sample. The hole of
    /// that time can wait for the file of that day.
    gap_days: BTreeSet<i64>,
}

/// Some samples that wait for a write. They are in one day, and their moments rise.
struct Pending {
    samples: Vec<(Timestamp, f64)>,
    /// `true` after a write with an error, which can have saved these samples.
    is_tried: bool,
    /// `true` when such a write can have saved them before the test damaged the
    /// file.
    is_unsure: bool,
}

impl Pending {
    fn day(&self) -> i64 {
        day_of(self.samples[0].0)
    }
}

/// The programs 0 and 1 are of this release, and 2 and 3 are older. The odd ones
/// are loggers.
const PROGRAMS: u8 = 4;

struct World {
    path: PathBuf,
    machine: Machine,
    now: Timestamp,
    run: Option<Run>,
    asks: Option<LockFile>,
    /// The count of the samples. It gives each sample its own value.
    count: u32,
    /// Each sample that a program took, by its key.
    taken: BTreeMap<Key, Vec<f64>>,
    /// The samples that the store file must hold.
    store: BTreeMap<Key, f64>,
    /// The samples that the day files must hold.
    days: BTreeMap<Key, f64>,
    /// The days whose file the test damaged.
    damaged: BTreeSet<i64>,
    /// The files that are not of this release, with their bytes.
    foreign: BTreeMap<i64, Vec<u8>>,
    /// `true` after the test damaged the store file.
    store_is_damaged: bool,
    /// The two samples of `cpu` on the sides of each long time with no sample, while
    /// a program of this release ran. A step that does not end, and damage, can lose
    /// the hole between them, so each of these forgets the list.
    gaps: Vec<[(Timestamp, f64); 2]>,
}

type Check = Result<(), TestCaseError>;

impl World {
    fn new(path: PathBuf) -> Self {
        let machine = Machine::default();
        machine.now.set(START);
        Self {
            path,
            machine,
            now: START,
            run: None,
            asks: None,
            count: 0,
            taken: BTreeMap::new(),
            store: BTreeMap::new(),
            days: BTreeMap::new(),
            damaged: BTreeSet::new(),
            foreign: BTreeMap::new(),
            store_is_damaged: false,
            gaps: Vec::new(),
        }
    }

    /// Returns each day that has a file, with its bytes.
    fn day_files(&self) -> BTreeMap<i64, Vec<u8>> {
        let paths = self.machine.paths().into_iter();
        paths
            .filter_map(|path| {
                let day = day_of_name(&self.path, path.file_name()?)?;
                Some((day, self.machine.get(&path)?))
            })
            .collect()
    }

    /// Returns the samples of the store file that are no hole, or `None` for a
    /// file that no program can read.
    fn store_file(&self) -> Option<Vec<(Key, f64)>> {
        let Some(bytes) = self.machine.get(&self.path) else {
            return Some(Vec::new());
        };
        let inner = file::decompress(&bytes).ok()?;
        Some(values_of(file::decode(&inner, KEY).ok()?))
    }

    fn act(&mut self, action: &Action) -> Check {
        match *action {
            Action::Take { count, step } => self.take(count, step),
            Action::Save(stop) => self.save(stop),
            Action::Start(who, stop) => self.start(who, stop),
            Action::End(stop) => self.end(stop),
            Action::Halt(how) => {
                self.run = None;
                self.gaps.clear();
                self.power(how);
                Ok(())
            }
            Action::Ask => {
                self.asks = match self.asks.take() {
                    None => Some(ask(&self.path)),
                    Some(_) => None,
                };
                Ok(())
            }
            Action::Serve => {
                let asked = self.run.as_ref().and_then(|run| run.request.as_ref());
                let Some(asked) = asked.map(Request::asked) else {
                    return Ok(());
                };
                prop_assert_eq!(asked, self.asks.is_some(), "The logger reads the request.");
                if asked { self.end(None) } else { Ok(()) }
            }
            Action::Clock(ms) => {
                self.now += ms;
                Ok(())
            }
            Action::NextDay(days) => {
                self.now = (day_of(self.now) + i64::from(days)) * DAY_MS + 30_000;
                Ok(())
            }
            Action::Damage(day, at, bit) => {
                self.change_day(day, |bytes| {
                    let at = at.index(bytes.len());
                    bytes[at] ^= 1 << bit;
                });
                Ok(())
            }
            Action::Cut(day, at) => {
                self.change_day(day, |bytes| bytes.truncate(at.index(bytes.len())));
                Ok(())
            }
            Action::DamageStore(at, bit) => {
                if let Some(mut bytes) = self.machine.get(&self.path) {
                    let at = at.index(bytes.len());
                    bytes[at] ^= 1 << bit;
                    self.machine.put(&self.path, &bytes);
                    if self.store_file().is_none() {
                        self.store_is_damaged = true;
                        self.store.clear();
                    }
                }
                Ok(())
            }
            Action::Foreign(days, is_later) => {
                let day = day_of(self.now) + i64::from(days);
                let path = days::file_of(&self.path, day);
                if self.machine.get(&path).is_none() {
                    let bytes = if is_later {
                        later_version()
                    } else {
                        b"A note of a person.".to_vec()
                    };
                    self.machine.put(&path, &bytes);
                    self.gaps.clear();
                    self.foreign.insert(day, bytes);
                }
                Ok(())
            }
        }
    }

    /// Changes one day file of the programs, and forgets what it must hold.
    fn change_day(&mut self, which: Index, change: impl FnOnce(&mut Vec<u8>)) {
        let mut files = self.day_files();
        files.retain(|day, bytes| !self.foreign.contains_key(day) && !bytes.is_empty());
        if files.is_empty() {
            return;
        }
        self.gaps.clear();
        let day = *which.get(&files.keys().copied().collect::<Vec<_>>());
        let mut bytes = files.remove(&day).unwrap();
        change(&mut bytes);
        self.machine.put(&days::file_of(&self.path, day), &bytes);
        self.days.retain(|(_, at), _| day_of(*at) != day);
        self.damaged.insert(day);
        let pending = self.run.iter_mut().flat_map(|run| &mut run.pending);
        for part in pending.filter(|part| part.day() == day) {
            part.is_unsure |= part.is_tried;
        }
    }

    fn take(&mut self, count: u8, step: u8) -> Check {
        for _ in 0..count {
            self.now += Timestamp::from(step) * 1000;
            let Some(run) = &mut self.run else { continue };
            self.count += 1;
            let mut staging = History::new();
            for (index, name) in SERIES.iter().enumerate() {
                let value = f64::from(self.count) + index as f64 / 2.0;
                staging.push(name, self.now, value);
                let key = (index, self.now);
                self.taken.entry(key).or_default().push(value);
                if run.files.is_none() {
                    let oldest = self.now - MAX_HISTORY_MS;
                    run.memory
                        .retain(|(own, at), _| *own != index || (oldest..=self.now).contains(at));
                    run.memory.insert(key, value);
                }
            }
            let mut store = run.shared.store.lock().unwrap();
            if run.files.is_none() {
                store.take_from(&mut staging);
            } else {
                let interval = Timestamp::from(step) * 1000;
                store.add(&mut staging, self.now, Some(interval));
                let sample = (self.now, f64::from(self.count));
                let last = run.last.replace(sample);
                let gap = last.filter(|(at, _)| self.now - at > (3 * interval).max(10_000));
                run.gap_days.extend(gap.map(|(at, _)| day_of(at)));
                self.gaps.extend(gap.map(|last| [last, sample]));
                let fits = |part: &&mut Pending| {
                    let last = part.samples[part.samples.len() - 1].0;
                    gap.is_none()
                        && !part.is_tried
                        && last <= self.now
                        && day_of(last) == day_of(self.now)
                };
                match run.pending.last_mut().filter(fits) {
                    Some(part) => part.samples.push(sample),
                    None => run.pending.push(Pending {
                        samples: vec![sample],
                        is_tried: false,
                        is_unsure: false,
                    }),
                }
            }
        }
        Ok(())
    }

    /// Applies what the disk loses, after a stop of the power.
    fn power(&mut self, how: How) {
        if let How::Power(seed) = how {
            self.machine.stop_the_power(seed);
            self.read_store_again();
        }
    }

    /// Takes the content of the store file as it is. An older release runs no sync
    /// of the folder, so a stop of the power can return the file before it.
    fn read_store_again(&mut self) {
        let samples = self.store_file();
        self.store_is_damaged = samples.is_none();
        self.store = samples.unwrap_or_default().into_iter().collect();
    }

    /// Writes the new samples, and returns `true` when the program still runs.
    fn write(&mut self, stop: Option<Stop>) -> Result<bool, TestCaseError> {
        let now = self.now;
        let Some(run) = &mut self.run else {
            return Ok(false);
        };
        plan(&run.disk, stop);
        let Some(files) = &mut run.files else {
            return self.write_old(stop);
        };
        let has_damage = |day: i64| {
            let bytes = self.machine.get(&days::file_of(&self.path, day))?;
            let moments = day * DAY_MS..(day + 1) * DAY_MS;
            Some(days::scan(&bytes, KEY, &moments, 0, Limits::default()).is_damaged)
        };
        let before = self.damaged.iter().copied();
        let before: Vec<i64> = before
            .filter(|day| has_damage(*day) == Some(true))
            .collect();
        let result = save(&run.shared, files, now);
        let mut repaired = BTreeSet::new();
        let mut found = BTreeSet::new();
        for fault in files.take_faults() {
            let DayFault::Damaged { file, copy } = &fault else {
                return Err(TestCaseError::fail("A write copies no store file."));
            };
            let day = day_of_name(&self.path, file.file_name().unwrap()).unwrap();
            prop_assert!(self.damaged.contains(&day), "Nobody made {:?}.", fault);
            found.insert(day);
            if copy.is_some() {
                repaired.insert(day);
            }
        }
        if !run.disk.is_dead() {
            for day in before {
                prop_assert!(
                    has_damage(day) != Some(false) || found.contains(&day),
                    "The write hid the damage of the day {}.",
                    day
                );
            }
        }
        let met = run.disk.met_the_plan();
        let is_dead = run.disk.is_dead();
        if met || result.is_err() {
            self.gaps.clear();
        }
        let blocked = |day: i64| self.foreign.contains_key(&day) || self.damaged.contains(&day);
        if let Err(error) = &result
            && !met
        {
            let mut days = run.pending.iter().map(Pending::day);
            let has_cause = blocked(run.first_day)
                || days.any(blocked)
                || run.gap_days.iter().any(|day| blocked(*day));
            prop_assert!(has_cause, "The write returned an error: {}", error);
        }
        let mut rest = Vec::new();
        for mut part in std::mem::take(&mut run.pending) {
            // The chunk replaces the older samples of its time.
            let samples = &part.samples;
            let (first, last) = (samples[0].0, samples[samples.len() - 1].0);
            self.days.retain(|(_, at), _| !(first..=last).contains(at));
            if result.is_err() && (met || blocked(day_of(first))) {
                part.is_tried = true;
                rest.push(part);
            } else if !part.is_unsure {
                for (at, value) in part.samples {
                    for index in 0..SERIES.len() {
                        self.days.insert((index, at), value + index as f64 / 2.0);
                    }
                }
            }
        }
        self.damaged.retain(|day| !repaired.contains(day));
        // After an error of the disk, the model does not know which days the program
        // saved. The next write without an error saves each part that waits.
        run.pending = rest;
        if is_dead {
            self.run = None;
            self.power(stop.map_or(How::Program, |stop| stop.how));
        }
        Ok(!is_dead)
    }

    /// Writes the whole memory of an older program into the store file, as that
    /// release does.
    fn write_old(&mut self, stop: Option<Stop>) -> Result<bool, TestCaseError> {
        let Some(run) = &mut self.run else {
            return Ok(false);
        };
        let snapshot = run.shared.store.lock().unwrap().history.snapshot();
        let series: Vec<(&str, &Samples)> = snapshot
            .iter()
            .map(|(name, samples)| (name.as_str(), samples))
            .collect();
        let mut bytes = Vec::new();
        file::write(KEY, &series, &mut bytes).unwrap();
        let temp = beside(&self.path, ".tmp");
        let result = run.disk.create(&temp).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync()?;
            run.disk.rename(&temp, &self.path)
        });
        let met = run.disk.met_the_plan();
        let is_dead = run.disk.is_dead();
        prop_assert!(result.is_ok() || met);
        if result.is_ok() {
            self.store = run.memory.clone();
            self.store_is_damaged = false;
        }
        if is_dead {
            self.run = None;
            self.power(stop.map_or(How::Program, |stop| stop.how));
        }
        Ok(!is_dead)
    }

    fn save(&mut self, stop: Option<Stop>) -> Check {
        self.write(stop).map(|_| ())
    }

    fn end(&mut self, stop: Option<Stop>) -> Check {
        self.write(stop)?;
        self.run = None;
        Ok(())
    }

    fn start(&mut self, who: u8, stop: Option<Stop>) -> Check {
        let who = who % PROGRAMS;
        let (is_old, is_logger) = (who >= 2, who % 2 == 1);
        let locks = if is_logger {
            take_for_logger(&self.path)
                .unwrap()
                .map(|(LoggerLocks(held), request)| (held, Some(request)))
        } else {
            take_for_dashboard(&self.path, Duration::ZERO)
                .unwrap()
                .map(|held| (held, None))
        };
        if self.run.is_some() || (is_logger && self.asks.is_some()) {
            prop_assert!(
                locks.is_none(),
                "Two programs must never write at one time."
            );
            return Ok(());
        }
        prop_assert!(locks.is_some(), "No program holds the files.");
        let Some((held, request)) = locks else {
            return Ok(());
        };
        if !is_logger {
            self.asks = None;
        }
        let disk = self.machine.program();
        let keep_ms = if is_logger && !is_old {
            HISTORY_MS
        } else {
            MAX_HISTORY_MS
        };
        let history = History::with_duration(keep_ms);
        let shared = Arc::new(Shared::new(history));
        let mut run = Run {
            disk: disk.clone(),
            shared: Arc::clone(&shared),
            files: None,
            request,
            _locks: held,
            first_day: day_of(self.now),
            pending: Vec::new(),
            memory: BTreeMap::new(),
            last: None,
            gap_days: BTreeSet::new(),
        };
        if is_old {
            self.start_old(&mut run);
            self.run = Some(run);
            return Ok(());
        }
        plan(&disk, stop);
        let result = prepare(disk.clone(), &shared, &self.path, KEY, self.now);
        let met = disk.met_the_plan();
        let was_damaged = self.store_is_damaged;
        if self.machine.get(&self.path).is_none() {
            // The samples of the store file are in the day files now, or the
            // program moved a damaged file.
            self.days.append(&mut self.store);
            self.store_is_damaged = false;
        }
        if disk.is_dead() {
            drop(run);
            self.power(stop.map_or(How::Program, |stop| stop.how));
            return Ok(());
        }
        let (state, files) = match result {
            Ok(opened) => opened,
            Err(state) => {
                prop_assert!(met || was_damaged, "{:?}", state);
                if !met {
                    prop_assert!(
                        matches!(
                            state,
                            StoreFileState::NotStoreFile(_) | StoreFileState::CannotMove { .. }
                        ),
                        "{:?}",
                        state
                    );
                    // The program can never use that file, so a person deletes it.
                    self.machine.delete(&self.path);
                    self.store_is_damaged = false;
                }
                return Ok(());
            }
        };
        run.files = Some(files);
        self.run = Some(run);
        let StoreFileState::Kept { moved, days, .. } = state else {
            return Err(TestCaseError::fail("The state must be Kept."));
        };
        prop_assert!(moved.is_none() || was_damaged);
        let mut stays = false;
        for fault in days {
            let (file, is_copied) = match &fault {
                DayFault::Damaged { file, copy } => (file, copy.is_some()),
                DayFault::NotCopied { file, .. } => {
                    stays = true;
                    (file, false)
                }
            };
            let day = day_of_name(&self.path, file.file_name().unwrap());
            let has_cause = day.is_some_and(|day| {
                self.damaged.contains(&day)
                    || (self.foreign.contains_key(&day)
                        && matches!(fault, DayFault::NotCopied { .. }))
            });
            prop_assert!(met || has_cause, "Nobody made this fault: {:?}", fault);
            if let Some(day) = day.filter(|_| is_copied) {
                self.damaged.remove(&day);
            }
        }
        prop_assert!(
            stays || self.machine.get(&self.path).is_none(),
            "A start with no fault must take the store file out of use."
        );
        if met {
            return Ok(());
        }
        let store = shared.store.lock().unwrap();
        let recent = self.now - keep_ms..=self.now;
        for (key, value) in self.required() {
            if recent.contains(&key.1) {
                let found = store.history.range(SERIES[key.0], key.1, key.1, u32::MAX);
                prop_assert!(
                    found.iter().any(|(_, own)| *own == value),
                    "The start must show the saved sample {:?}.",
                    key
                );
            }
        }
        drop(store);
        let today = day_of(self.now);
        let files = self.day_files();
        let own = files
            .keys()
            .filter(|day| !self.foreign.contains_key(day) && !self.damaged.contains(day));
        let (past, later): (Vec<i64>, Vec<i64>) = own.partition(|day| **day <= today);
        prop_assert!(
            past.len() <= 8 && later.len() <= 8,
            "{:?} {:?}",
            past,
            later
        );
        Ok(())
    }

    /// Reads the store file as an older release does. That release moves a file
    /// that it cannot read.
    fn start_old(&mut self, run: &mut Run) {
        if self.store_is_damaged {
            self.machine.delete(&self.path);
            self.store_is_damaged = false;
        }
        let Some(bytes) = self.machine.get(&self.path) else {
            return;
        };
        let saved = file::decode(&file::decompress(&bytes).unwrap(), KEY).unwrap();
        let mut store = run.shared.store.lock().unwrap();
        store.history.restore(saved, self.now);
        let recent = self.now - MAX_HISTORY_MS..=self.now;
        run.memory = self.store.clone();
        run.memory.retain(|(_, at), _| recent.contains(at));
    }

    /// Returns each sample that the files must hold. At a moment of both, the store
    /// file wins over a day file.
    fn required(&self) -> BTreeMap<Key, f64> {
        let mut all = self.days.clone();
        all.extend(&self.store);
        all
    }

    /// Compares the files with the samples.
    fn check(&mut self) -> Check {
        let files = self.day_files();
        for (day, bytes) in &self.foreign {
            prop_assert_eq!(files.get(day), Some(bytes), "A foreign file must stay.");
        }
        let today = day_of(self.now);
        let gone: BTreeSet<i64> = self
            .days
            .keys()
            .map(|(_, at)| day_of(*at))
            .filter(|day| !files.contains_key(day))
            .collect();
        for day in gone {
            let before = if day <= today {
                day + 1..today + 1
            } else {
                today + 1..day
            };
            prop_assert!(
                files.range(before).count() >= 8,
                "The file of the day {} is gone, and it was among the 8.",
                day
            );
            self.days.retain(|(_, at), _| day_of(*at) != day);
        }
        self.damaged.retain(|day| files.contains_key(day));

        let mut held: BTreeMap<Key, Vec<f64>> = BTreeMap::new();
        let mut cpu: Vec<(Timestamp, f64)> = Vec::new();
        for (day, bytes) in &files {
            let moments = day * DAY_MS..(day + 1) * DAY_MS;
            let scan = days::scan(bytes, KEY, &moments, moments.start, Limits::default());
            cpu.extend(scan.samples.get("cpu").into_iter().flat_map(Samples::iter));
            let series = scan.samples.into_iter();
            let series = series.map(|(name, own)| (name, own.iter().collect()));
            for (key, value) in values_of(series.collect()) {
                held.entry(key).or_default().push(value);
            }
        }
        for pair in cpu.windows(2) {
            prop_assert!(
                !self.gaps.iter().any(|gap| gap == pair),
                "The files hold no hole between {:?}.",
                pair
            );
        }
        let mut of_store: BTreeMap<Key, Vec<f64>> = BTreeMap::new();
        for (key, value) in self.store_file().unwrap_or_default() {
            of_store.entry(key).or_default().push(value);
        }
        held.append(&mut of_store);
        for (key, values) in &held {
            let taken = self.taken.get(key).map_or(&[][..], Vec::as_slice);
            for (index, value) in values.iter().enumerate() {
                prop_assert!(taken.contains(value), "Nobody took the sample {:?}.", key);
                prop_assert!(
                    !values[..index].contains(value),
                    "The sample {:?} appears two times.",
                    key
                );
            }
        }
        for (key, value) in self.required() {
            prop_assert!(
                held.get(&key).is_some_and(|values| values.contains(&value)),
                "The saved sample {:?} is lost.",
                key
            );
        }
        Ok(())
    }
}

/// Returns each sample that is no hole.
fn values_of(series: Vec<file::Series>) -> Vec<(Key, f64)> {
    let mut all = Vec::new();
    for (name, samples) in series {
        let index = SERIES.iter().position(|own| *own == name).unwrap();
        let values = samples.into_iter().filter(|(_, value)| !value.is_nan());
        all.extend(values.map(|(at, value)| ((index, at), value)));
    }
    all
}

/// Returns a file of a later release.
fn later_version() -> Vec<u8> {
    let samples: Samples = [(START, 1.0)].into_iter().collect();
    let mut inner = file::encode(KEY, &[("cpu", &samples)]);
    inner[8] = 2;
    let mut out = Vec::new();
    file::compress(&inner, &mut out).unwrap();
    out
}

/// Gives the disk the step that does not end.
fn plan(disk: &MemoryDisk, stop: Option<Stop>) {
    disk.plan(stop.map(|stop| Plan {
        after: stop.after,
        kind: match stop.how {
            How::Error => Kind::Error,
            How::Program | How::Power(_) => Kind::Stop,
        },
        part: stop.part,
    }));
}

fn stops() -> impl Strategy<Value = Option<Stop>> {
    let how = prop_oneof![
        Just(How::Error),
        Just(How::Program),
        any::<u64>().prop_map(How::Power),
    ];
    // Most writes need few steps, and an import needs about 30.
    let after = prop_oneof![0..8_u32, 0..40_u32];
    let stop = (after, how, any::<u8>()).prop_map(|(after, how, part)| Stop { after, how, part });
    prop_oneof![2 => Just(None), 1 => stop.prop_map(Some)]
}

fn actions() -> impl Strategy<Value = Action> {
    const HOUR_MS: i64 = 3_600_000;
    let halt = prop_oneof![Just(How::Program), any::<u64>().prop_map(How::Power),];
    // A jump is never one step of the samples, so no program takes two samples at
    // one moment in a row.
    let jump = prop_oneof![
        -5 * HOUR_MS..-HOUR_MS,
        HOUR_MS..5 * HOUR_MS,
        -40 * 24 * HOUR_MS..40 * 24 * HOUR_MS,
    ]
    .prop_map(|ms| ms / 60_000 * 60_000 - 7_000);
    prop_oneof![
        8 => (1..20_u8, prop_oneof![Just(1_u8), Just(60)])
            .prop_map(|(count, step)| Action::Take { count, step }),
        6 => stops().prop_map(Action::Save),
        8 => (any::<u8>(), stops()).prop_map(|(who, stop)| Action::Start(who, stop)),
        4 => stops().prop_map(Action::End),
        2 => halt.prop_map(Action::Halt),
        1 => Just(Action::Ask),
        1 => Just(Action::Serve),
        2 => jump.prop_map(Action::Clock),
        2 => (1..3_u8).prop_map(Action::NextDay),
        1 => (any::<Index>(), any::<Index>(), 0..8_u8)
            .prop_map(|(day, at, bit)| Action::Damage(day, at, bit)),
        1 => (any::<Index>(), any::<Index>()).prop_map(|(day, at)| Action::Cut(day, at)),
        1 => (any::<Index>(), 0..8_u8).prop_map(|(at, bit)| Action::DamageStore(at, bit)),
        1 => (-1..3_i8, any::<bool>()).prop_map(|(days, later)| Action::Foreign(days, later)),
    ]
}

proptest! {
    #![proptest_config(contextualize_config(ProptestConfig {
        cases: 512,
        rng_seed: RngSeed::Fixed(232),
        failure_persistence: None,
        ..ProptestConfig::default()
    }))]

    /// The comment of the module states the rules.
    #[test]
    fn no_sequence_of_actions_loses_a_saved_sample(
        actions in vec(actions(), 1..60),
    ) {
        let scratch = Scratch::new("model");
        let mut world = World::new(scratch.file());
        for action in &actions {
            world.act(action)?;
            world.check()?;
        }
    }
}
