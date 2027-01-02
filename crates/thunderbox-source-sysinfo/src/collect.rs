//! The thread that takes the samples of this machine on its own clock.
//!
//! ADR 0171 in `docs/contributor/adr` records the rules of this module.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use thunderbox_core::{Timestamp, now_ms};

use crate::gaps;
use crate::history::History;
use crate::process::{ProcessList, ProcessSampler};
use crate::sample::{Sampler, Totals};
use crate::unsaved::Unsaved;

/// The time between the wake of the collector and the moment of its grid, in
/// milliseconds.
///
/// The collector reads the machine this time before each moment of its grid.
/// The sample is then in the store when a refresh starts on that moment. One
/// read took up to 126 ms with a read of the sensors, on a machine under load.
/// The value is less than the floor of the option `collect`, so no wake lies
/// on a moment of the grid.
pub const LEAD_MS: Timestamp = 200;

/// The shortest time between two samples, in milliseconds.
const GAP_MS: Timestamp = crate::MIN_SAMPLE_GAP.as_millis() as Timestamp;

/// The samples, and the totals of the newest sample.
#[derive(Debug)]
pub struct Store {
    /// The samples of each series.
    pub history: History,
    /// The samples that the day files do not hold yet, or `None` while the data
    /// source keeps no file.
    pub unsaved: Option<Unsaved>,
    /// The totals of the newest sample. The answer of a query declares them as
    /// the top of an axis.
    pub totals: Totals,
    /// The end of each stack group for the queries of one moment `now`, in
    /// the order of [`crate::stack::GROUPS`]. [`Store::end_of_group`] states
    /// the rule.
    pub ends: [Option<GroupEnd>; crate::stack::GROUPS.len()],
    /// The moment of the last sample of this run, or `None` before the first one.
    last: Option<Timestamp>,
}

/// The newest sample of a stack group that the first query of one moment
/// `now` found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupEnd {
    /// The moment `now` of the query.
    pub now: Timestamp,
    /// The moment of the newest sample of the group, or `None` when the group
    /// held no sample.
    pub newest: Option<Timestamp>,
}

impl Store {
    /// Moves the sample of the moment `at` into the store, and leaves `staged`
    /// empty.
    ///
    /// `interval` is the time between two samples of the collector. It is `None` in
    /// the mode `query`. The method first adds a hole when the last sample of this run
    /// lies too far back. [`gaps::hole_in`] states the limit.
    pub fn add(&mut self, staged: &mut History, at: Timestamp, interval: Option<Timestamp>) {
        if let Some(last) = self.last.replace(at) {
            self.add_hole(last, at, interval);
        }
        self.take_from(staged);
    }

    /// Adds the hole between the samples of two moments, when it needs one.
    ///
    /// Each series that holds a sample of the moment `last` gets the hole. The hole
    /// also goes into the queue of the keeper, so a day file holds it.
    fn add_hole(&mut self, last: Timestamp, next: Timestamp, interval: Option<Timestamp>) {
        let of_queries = || {
            let clock = self.history.samples(gaps::CLOCK);
            clock.map_or(0, gaps::interval_of_queries)
        };
        let Some(hole) = gaps::hole_in(last, next, interval.unwrap_or_else(of_queries)) else {
            return;
        };
        let has_last = |name: &String| self.history.newest(name) == Some(last);
        let names = self.history.series().map(|(name, _)| name);
        let names: Vec<String> = names.filter(|name| has_last(name)).cloned().collect();
        if let Some(unsaved) = &mut self.unsaved {
            unsaved.split();
        }
        for name in names {
            self.history.push(&name, hole.at, f64::NAN);
            if let Some(unsaved) = &mut self.unsaved {
                unsaved.add(&name, hole.at, f64::NAN);
            }
        }
    }

    /// Moves each sample of `staged` into the store, and leaves `staged` empty.
    ///
    /// The method also adds each sample to the queue of the keeper, while one
    /// keeps a file.
    pub fn take_from(&mut self, staged: &mut History) {
        if let Some(unsaved) = &mut self.unsaved {
            for (name, samples) in staged.series() {
                for (at, value) in samples.iter() {
                    unsaved.add(name, at, value);
                }
            }
        }
        self.history.take_from(staged);
    }

    /// Returns the moment of the newest sample of a stack group that the
    /// queries of the moment `now` read.
    ///
    /// A panel sends one query for each series of a stack, one after the
    /// other, with the same moment `now`. The collector can add a sample
    /// between two of them, because each query takes the lock of the store by
    /// itself. The first query of a group at a moment `now` therefore notes
    /// the newest sample of the group. Each later query of that group at the
    /// same moment reads no sample after that one. Every series of the stack
    /// then reads the same samples, so the newest step of each series comes
    /// from one sample. The collector adds each sample after the samples that
    /// the store holds, so the later query reads each sample that the first
    /// query read. ADR 0192 in `docs/contributor/adr` records the rule.
    pub fn end_of_group(&mut self, group: usize, now: Timestamp) -> Option<Timestamp> {
        let slot = self.ends.get_mut(group)?;
        if let Some(end) = slot
            && end.now == now
        {
            return end.newest;
        }
        let newest = crate::stack::GROUPS[group]
            .members
            .iter()
            .filter_map(|member| self.history.newest(member))
            .max();
        *slot = Some(GroupEnd { now, newest });
        newest
    }
}

/// The part that the data source and its collector share.
#[derive(Debug)]
pub struct Shared {
    /// The store. A query reads it, and the collector writes it.
    pub store: Mutex<Store>,
    /// `true` after a query asked for a temperature. The collector then reads
    /// the sensors.
    pub sensors: AtomicBool,
    /// `true` after a query asked for the series of each network interface.
    /// The collector then records those series.
    pub interfaces: AtomicBool,
    /// The list of the processes of the last sample. A query of `processes`
    /// reads it, and the sampler of the list writes it.
    pub list: Mutex<ProcessList>,
    /// `true` when a test asks for a panic in the next read of a thread. The
    /// thread of the store and the thread of the list both read it.
    #[cfg(test)]
    pub panics: AtomicBool,
}

impl Shared {
    /// Returns a part that holds no sample and fills `history`.
    pub fn new(history: History) -> Self {
        Self {
            store: Mutex::new(Store {
                history,
                unsaved: None,
                totals: Totals::default(),
                ends: [None; crate::stack::GROUPS.len()],
                last: None,
            }),
            sensors: AtomicBool::new(false),
            interfaces: AtomicBool::new(false),
            list: Mutex::new(ProcessList::default()),
            #[cfg(test)]
            panics: AtomicBool::new(false),
        }
    }

    /// Panics when a test asked for it. A test then drives the end of a real
    /// thread.
    #[cfg(test)]
    fn panic_when_a_test_asks(&self) {
        assert!(
            !self.panics.load(Ordering::Relaxed),
            "A test asked for this panic."
        );
    }

    /// Reads the machine one time, and moves the sample into the store.
    ///
    /// The sampler writes the sample into `staging`, which holds no lock. The
    /// method then takes the lock of the store, and it moves the samples into
    /// the store.
    /// The lock therefore holds no read of the machine, and a query never
    /// waits for one.
    ///
    /// The sampler starts the reads of the sensors when a query asked for a
    /// temperature before this sample. It starts the records of each network
    /// interface when a query asked for those series before this sample. A
    /// query only sets the flag, so the query takes no sample.
    ///
    /// `interval` is the time between two samples of the collector, or `None` for a
    /// sample that no thread takes. [`Store::add`] states its use.
    pub fn record(
        &self,
        sampler: &mut Sampler,
        staging: &mut History,
        at: Timestamp,
        interval: Option<Timestamp>,
    ) {
        if self.sensors.load(Ordering::Relaxed) {
            sampler.start_sensors();
        }
        if self.interfaces.load(Ordering::Relaxed) {
            sampler.start_interfaces();
        }
        #[cfg(test)]
        self.panic_when_a_test_asks();
        sampler.sample(staging, at);
        // A query that panicked while it held the lock leaves the store as it
        // was. The collector therefore keeps the store and continues.
        let mut store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        store.add(staging, at, interval);
        store.totals = sampler.totals();
    }

    /// Reads the processes one time at the moment `read`, and gives the list
    /// to the queries.
    ///
    /// The sampler reads the processes with no lock. The method then takes the
    /// lock of the list only to replace the list, so a query of `processes`
    /// never waits for a read.
    pub fn record_processes(&self, sampler: &mut ProcessSampler, read: Timestamp) {
        #[cfg(test)]
        self.panic_when_a_test_asks();
        sampler.sample(read);
        self.publish(sampler.take_list());
    }

    /// Gives a new list of the processes to the queries.
    pub fn publish(&self, list: ProcessList) {
        *self.list.lock().unwrap_or_else(PoisonError::into_inner) = list;
    }
}

/// The grid of the moments of the samples.
///
/// The moments of the grid are the whole multiples of the interval on the wall
/// clock, counted from the Unix epoch. An interval of 1 second gives each
/// whole second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// The interval, in milliseconds. It is [`GAP_MS`] or more.
    interval_ms: Timestamp,
}

impl Plan {
    /// Returns the grid of an interval of `interval_ms` milliseconds.
    ///
    /// The caller checks the range of the value.
    pub fn new(interval_ms: Timestamp) -> Self {
        Self { interval_ms }
    }

    /// Returns the moment of the grid of the next sample.
    ///
    /// `last` is the moment of the last sample, and `now` is the present
    /// moment of the wall clock. The function returns the later of two
    /// moments of the grid:
    ///
    /// - the first moment at or after `last` plus [`GAP_MS`]. The first sample
    ///   of a data source lies off the grid, and this moment keeps the floor
    ///   of 250 ms after it;
    /// - the first moment whose wake lies after `now`. A wake that came late,
    ///   or a wall clock that jumped forward, therefore gives one sample, and
    ///   no sample for each moment that passed.
    ///
    /// A wall clock that jumped back leaves the first moment far ahead of
    /// `now`. The function then returns the second moment alone, so the
    /// collector waits no longer than one interval.
    pub fn next(self, last: Timestamp, now: Timestamp) -> Timestamp {
        let step = self.interval_ms;
        let after_last = first_after(last.saturating_add(GAP_MS - 1), step);
        let after_now = first_after(now.saturating_add(LEAD_MS), step);
        let farthest = step.saturating_add(GAP_MS).saturating_add(LEAD_MS);
        if after_last.saturating_sub(now) > farthest {
            return after_now;
        }
        after_last.max(after_now)
    }

    /// Returns the moment that a sample carries.
    ///
    /// `grid` is the moment of the grid of the sample, and `read` is the
    /// moment when the read of the machine starts. A read that starts inside
    /// the lead before `grid` gives the sample the moment `grid`. A refresh
    /// that starts on that moment then reads the sample, and the newest point
    /// stands at the right edge of a chart. Each other read gives the sample
    /// the moment of the read:
    ///
    /// - a read after `grid`, because the wake came late;
    /// - a read before the lead, because the wall clock moved back during the
    ///   wait.
    ///
    /// The moment of a sample is therefore never earlier than its read, and
    /// never more than [`LEAD_MS`] later. ADR 0171 in `docs/contributor/adr`
    /// records the rule.
    pub fn moment_of(grid: Timestamp, read: Timestamp) -> Timestamp {
        if (grid.saturating_sub(LEAD_MS)..=grid).contains(&read) {
            grid
        } else {
            read
        }
    }
}

/// Returns the first whole multiple of `step` that lies after `moment`.
///
/// Both numbers count milliseconds, and `moment` counts them after the Unix
/// epoch. A moment that is itself a whole multiple gives the next multiple.
/// The function saturates at the limits of the number.
fn first_after(moment: Timestamp, step: Timestamp) -> Timestamp {
    moment
        .div_euclid(step)
        .saturating_add(1)
        .saturating_mul(step)
}

/// The clock that the loop of the collector reads.
///
/// The thread of the collector reads the clock of the machine. A test passes
/// a made-up clock, so it drives the loop with no wait.
pub trait Clock {
    /// Returns the present moment of the wall clock, in milliseconds after the
    /// Unix epoch.
    fn now(&self) -> Timestamp;

    /// Waits for `ms` milliseconds.
    ///
    /// The method returns `false` when the data source stopped during the
    /// wait, and the loop then ends.
    fn wait(&mut self, ms: Timestamp) -> bool;
}

/// The clock of the machine, with the channel that stops the collector.
struct MachineClock {
    /// The receiver of the channel. The data source holds the sender, and a
    /// drop of the sender ends the wait.
    stop: Receiver<()>,
}

impl Clock for MachineClock {
    fn now(&self) -> Timestamp {
        now_ms()
    }

    fn wait(&mut self, ms: Timestamp) -> bool {
        let time = Duration::from_millis(u64::try_from(ms).unwrap_or(0));
        matches!(self.stop.recv_timeout(time), Err(RecvTimeoutError::Timeout))
    }
}

/// Runs the loop of a collector until the clock reports a stop.
///
/// `last` is the moment of the last sample, or the moment when the collector
/// started. Each pass waits until the lead before the next moment of the grid,
/// and it then calls `job` with two moments. The first is the moment that
/// [`Plan::moment_of`] gives the sample. The second is the moment of the read.
///
/// The job of the store takes the first moment, so a refresh on the whole
/// second finds the sample of that second. The job of the list of the
/// processes takes the second moment. The list keeps no past, and a query
/// shows the list only when its window holds the moment of the list. A list
/// with a moment after the read could then miss a refresh that starts between
/// the read and the moment of the grid.
pub fn run(
    plan: Plan,
    mut last: Timestamp,
    clock: &mut impl Clock,
    mut job: impl FnMut(Timestamp, Timestamp),
) {
    loop {
        let now = clock.now();
        let grid = plan.next(last, now);
        let wake = grid.saturating_sub(LEAD_MS);
        if !clock.wait(wake.saturating_sub(now).max(0)) {
            return;
        }
        let read = clock.now();
        let at = Plan::moment_of(grid, read);
        job(at, read);
        last = at;
    }
}

/// Returns the job of the thread of the store.
///
/// The job gives the sample the moment of the grid. The function `run` states
/// the reason.
fn store_job(
    shared: Arc<Shared>,
    mut sampler: Sampler,
    plan: Plan,
) -> impl FnMut(Timestamp, Timestamp) {
    let mut staging = History::new();
    move |at, _| shared.record(&mut sampler, &mut staging, at, Some(plan.interval_ms))
}

/// Returns the job of the thread of the list of the processes.
///
/// The job gives the list the moment of its read. The function `run` states
/// the reason.
fn list_job(shared: Arc<Shared>, mut sampler: ProcessSampler) -> impl FnMut(Timestamp, Timestamp) {
    move |_, read| shared.record_processes(&mut sampler, read)
}

/// The thread of a collector that runs.
///
/// A drop of this value stops the thread, and it waits until the thread ends.
#[derive(Debug)]
pub struct Collector {
    /// The sender of the channel that stops the thread.
    stop: Option<Sender<()>>,
    /// The handle of the thread.
    thread: Option<JoinHandle<()>>,
}

impl Collector {
    /// Starts the thread of the collector of the store.
    ///
    /// `first` is the moment of the first sample, which the constructor of
    /// the data source took.
    ///
    /// # Errors
    ///
    /// This function returns an error when the system cannot start a thread.
    pub fn store(
        shared: Arc<Shared>,
        sampler: Sampler,
        plan: Plan,
        first: Timestamp,
    ) -> std::io::Result<Self> {
        Self::start(
            "thunderbox-sysinfo",
            plan,
            first,
            store_job(shared, sampler, plan),
        )
    }

    /// Starts the thread of the collector of the list of the processes.
    ///
    /// The thread takes its first list at the first moment of its grid that
    /// lies at least 250 ms after `start`.
    ///
    /// # Errors
    ///
    /// This function returns an error when the system cannot start a thread.
    pub fn processes(
        shared: Arc<Shared>,
        sampler: ProcessSampler,
        plan: Plan,
        start: Timestamp,
    ) -> std::io::Result<Self> {
        Self::start(
            "thunderbox-processes",
            plan,
            start,
            list_job(shared, sampler),
        )
    }

    /// Returns the text of the fault of a thread that ended, or `None` while
    /// the thread runs.
    ///
    /// The loop of the thread ends only when this value drops, so a thread that
    /// ended before the drop panicked. The fault stands in the middle of the
    /// text, because a panel cuts a long text at both ends. ADR 0225 in
    /// `docs/contributor/adr` records the rule.
    pub fn fault(&self) -> Option<String> {
        let thread = self.thread.as_ref().filter(|thread| thread.is_finished())?;
        let name = thread.thread().name().unwrap_or_default();
        Some(format!(
            "The thread {name} stopped after a panic, and it takes no more samples. \
             Start the program again."
        ))
    }

    /// Starts a thread that runs `job` on the grid of `plan`.
    fn start(
        name: &str,
        plan: Plan,
        last: Timestamp,
        job: impl FnMut(Timestamp, Timestamp) + Send + 'static,
    ) -> std::io::Result<Self> {
        let (stop, wait) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let mut clock = MachineClock { stop: wait };
                run(plan, last, &mut clock, job);
            })?;
        Ok(Self {
            stop: Some(stop),
            thread: Some(thread),
        })
    }
}

impl Drop for Collector {
    /// Stops the thread, and waits until it ends.
    ///
    /// The drop of the sender ends the wait of the thread at once. A thread
    /// that reads the machine at that moment ends that read first.
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            // A thread that panicked ended as well, so the result changes
            // nothing.
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up clock. Each wait moves the clock forward by the time of the
    /// wait, and the clock reports a stop after a count of waits.
    struct MadeUpClock {
        now: Timestamp,
        /// The waits that remain before the stop.
        left: usize,
        /// The moment at the end of each wait.
        wakes: Vec<Timestamp>,
        /// The jump of the clock in the wait that leaves this count of waits.
        jump: (usize, i64),
    }

    impl MadeUpClock {
        fn new(now: Timestamp, waits: usize) -> Self {
            Self {
                now,
                left: waits,
                wakes: Vec::new(),
                jump: (0, 0),
            }
        }
    }

    impl Clock for MadeUpClock {
        fn now(&self) -> Timestamp {
            self.now
        }

        fn wait(&mut self, ms: Timestamp) -> bool {
            if self.left == 0 {
                return false;
            }
            self.left -= 1;
            self.now += ms;
            if self.left == self.jump.0 {
                self.now += self.jump.1;
            }
            self.wakes.push(self.now);
            true
        }
    }

    /// Returns the moment of each sample of the series `cpu`.
    fn moments(shared: &Shared) -> Vec<Timestamp> {
        shared
            .store
            .lock()
            .unwrap()
            .history
            .range("cpu", Timestamp::MIN, Timestamp::MAX, u32::MAX)
            .iter()
            .map(|(at, _)| *at)
            .collect()
    }

    /// The first sample, as a constructor takes it: 350 ms after a whole
    /// minute of the wall clock, so it lies off the grid of each interval.
    const FIRST: Timestamp = 1_700_000_040_350;

    #[test]
    fn the_history_holds_one_sample_for_each_interval_while_no_query_runs() {
        // The first moment of the grid lies at least 250 ms after the first
        // sample.
        for (interval, first_grid) in [
            (250, 1_700_000_040_750),
            (1_000, 1_700_000_041_000),
            (60_000, 1_700_000_100_000),
        ] {
            let shared = Arc::new(Shared::new(History::with_duration(86_400_000)));
            let mut sampler = Sampler::new();
            shared.record(&mut sampler, &mut History::new(), FIRST, None);
            let mut clock = MadeUpClock::new(FIRST + 5, 10);
            let plan = Plan::new(interval);
            let job = store_job(Arc::clone(&shared), sampler, plan);
            run(plan, FIRST, &mut clock, job);

            let expected: Vec<Timestamp> = std::iter::once(FIRST)
                .chain((0..10).map(|k| first_grid + k * interval))
                .collect();
            assert_eq!(
                moments(&shared),
                expected,
                "An interval of {interval} ms must give one sample on each moment of the grid."
            );
        }
    }

    /// Runs a collector for 6 samples, and moves its clock by `jump` milliseconds
    /// before the fourth one. It returns the moments of `cpu` in the store and in the
    /// queue of the keeper. A hole has its sign changed.
    fn with_jump(keep_ms: i64, interval: i64, jump: i64) -> (Vec<Timestamp>, Vec<Timestamp>) {
        let shared = Arc::new(Shared::new(History::with_duration(keep_ms)));
        shared.store.lock().unwrap().unsaved = Some(Unsaved::new(false));
        let mut clock = MadeUpClock::new(FIRST, 6);
        clock.jump = (2, jump);
        let plan = Plan::new(interval);
        let job = store_job(Arc::clone(&shared), Sampler::new(), plan);
        run(plan, FIRST, &mut clock, job);
        let sign = |(at, value): (Timestamp, f64)| if value.is_nan() { -at } else { at };
        let mut store = shared.store.lock().unwrap();
        let parts = store.unsaved.as_mut().unwrap().take();
        let queue = parts.iter().filter_map(|part| part.series.get("cpu"));
        let queue = queue.flat_map(|samples| samples.iter().map(sign)).collect();
        let held = store.history.samples("cpu").unwrap();
        (held.iter().map(sign).collect(), queue)
    }

    #[test]
    fn a_sleep_gives_one_hole_halfway_in_the_store_and_in_the_queue() {
        let day = crate::history::MAX_HISTORY_MS;
        for (interval, first) in [(1_000, 1_700_000_041_000), (60_000, 1_700_000_100_000)] {
            let last = first + 2 * interval;
            // The read comes 200 ms before the moment of the grid, and it is late.
            let next = last + interval - LEAD_MS + 600_000;
            let later = first_after(next + GAP_MS - 1, interval);
            let expected = vec![
                first,
                first + interval,
                last,
                -(last + (next - last) / 2),
                next,
                later,
                later + interval,
            ];
            let (store, queue) = with_jump(day, interval, 600_000);
            assert_eq!(store, expected);
            assert_eq!(queue, expected, "The queue must hold what the store holds.");
            // A logger keeps one sample of each series, and the same queue.
            let (store, queue) = with_jump(crate::logger::HISTORY_MS, interval, 600_000);
            assert_eq!(store, [later + interval]);
            assert_eq!(queue, expected, "A logger must save the hole too.");
        }
    }

    #[test]
    fn a_late_sample_gives_no_hole() {
        for (interval, late) in [(1_000, 9_000), (60_000, 100_000)] {
            let (store, queue) = with_jump(crate::history::MAX_HISTORY_MS, interval, late);
            assert_eq!(store.len(), 6, "{store:?}");
            assert!(store.iter().all(|at| *at > 0), "{store:?}");
            assert_eq!(queue, store);
        }
    }

    #[test]
    fn a_clock_that_moves_back_gives_no_hole_in_the_store() {
        let (_, queue) = with_jump(crate::history::MAX_HISTORY_MS, 1_000, -600_000);
        assert!(queue.iter().all(|at| *at > 0), "{queue:?}");
    }

    /// Adds a sample of each name at the moment `at`, as the mode `query` does.
    fn add_for_query(store: &mut Store, at: Timestamp, names: &[&str]) {
        let mut staged = History::new();
        for name in names {
            staged.push(name, at, 1.0);
        }
        store.add(&mut staged, at, None);
    }

    /// Returns the moments of the holes of a series.
    fn holes(store: &Store, name: &str) -> Vec<Timestamp> {
        let samples = store.history.samples(name).unwrap().iter();
        let holes = samples.filter(|(_, value)| value.is_nan());
        holes.map(|(at, _)| at).collect()
    }

    #[test]
    fn only_a_series_with_a_sample_before_the_sleep_gets_a_hole() {
        let shared = Shared::new(History::new());
        let mut store = shared.store.lock().unwrap();
        add_for_query(&mut store, 0, &["cpu", "gone", "left"]);
        add_for_query(&mut store, 1_000, &["cpu", "left"]);
        add_for_query(&mut store, 601_000, &["cpu", "gone", "new"]);
        assert_eq!(holes(&store, "cpu"), [301_000]);
        assert_eq!(holes(&store, "left"), [301_000]);
        assert_eq!(holes(&store, "gone"), [] as [Timestamp; 0]);
        assert_eq!(holes(&store, "new"), [] as [Timestamp; 0]);
    }

    #[test]
    fn a_slow_refresh_in_the_mode_query_gives_no_hole_and_a_sleep_gives_one() {
        let shared = Shared::new(History::with_duration(86_400_000));
        let mut store = shared.store.lock().unwrap();
        for index in 0..10 {
            add_for_query(&mut store, index * 150_000, &["cpu"]);
        }
        assert_eq!(holes(&store, "cpu"), [] as [Timestamp; 0]);
        add_for_query(&mut store, 1_350_000 + 450_000, &["cpu"]);
        assert_eq!(holes(&store, "cpu"), [] as [Timestamp; 0]);
        add_for_query(&mut store, 1_800_000 + 600_000, &["cpu"]);
        assert_eq!(holes(&store, "cpu"), [2_100_000]);
    }

    #[test]
    fn the_collector_wakes_the_lead_before_each_moment_of_the_grid() {
        for (interval, first_grid) in [(250, 1_700_000_040_750), (1_000, 1_700_000_041_000)] {
            let mut clock = MadeUpClock::new(FIRST + 5, 4);
            run(Plan::new(interval), FIRST, &mut clock, |_, _| {});
            let expected: Vec<Timestamp> = (0..4)
                .map(|k| first_grid + k * interval - LEAD_MS)
                .collect();
            assert_eq!(
                clock.wakes, expected,
                "The collector must wake 200 ms before each moment of the grid."
            );
            assert!(
                clock.wakes.iter().all(|wake| wake % interval != 0),
                "No wake may lie on a moment of the grid. {:?}",
                clock.wakes
            );
        }
    }

    #[test]
    fn a_sample_carries_the_moment_of_its_grid_or_the_moment_of_a_late_read() {
        for (read, moment, case) in [
            (9_800, 10_000, "a read at the wake"),
            (9_950, 10_000, "a read inside the lead"),
            (10_000, 10_000, "a read on the moment of the grid"),
            (10_030, 10_030, "a read after the moment of the grid"),
            (60_000, 60_000, "a read after a long sleep"),
            (
                9_799,
                9_799,
                "a read before the wake, after the clock moved back",
            ),
        ] {
            assert_eq!(Plan::moment_of(10_000, read), moment, "{case}");
        }
    }

    #[test]
    fn the_first_moment_of_the_grid_keeps_the_floor_after_the_first_sample() {
        let plan = Plan::new(1_000);
        // 11,000 lies 300 ms after the first sample, so it is the next moment.
        assert_eq!(plan.next(10_700, 10_705), 11_000);
        // 11,000 lies 240 ms after the first sample, so the collector takes
        // the moment after it.
        assert_eq!(plan.next(10_760, 10_765), 12_000);
        // The first query can come long after the constructor.
        assert_eq!(plan.next(10_760, 25_500), 26_000);
    }

    #[test]
    fn the_next_moment_after_a_sample_on_the_grid_is_the_next_moment_of_the_grid() {
        let plan = Plan::new(1_000);
        // The read of the moment 11,000 started at 10,800 and ended 2 ms later.
        assert_eq!(plan.next(11_000, 10_802), 12_000);
        // A read with the sensors ends after the moment of the grid.
        assert_eq!(plan.next(11_000, 11_126), 12_000);
        let fast = Plan::new(250);
        assert_eq!(fast.next(11_000, 10_802), 11_250);
    }

    #[test]
    fn a_late_wake_takes_one_sample_and_no_burst() {
        let plan = Plan::new(1_000);
        // The wake came 3.5 intervals late. The moments 12,000 to 14,000 are
        // gone, and the next sample is the first one whose wake lies ahead.
        assert_eq!(plan.next(11_000, 14_500), 15_000);
        // A wall clock that jumped forward by ten minutes gives the same rule.
        assert_eq!(plan.next(11_000, 611_000), 612_000);
    }

    #[test]
    fn a_wall_clock_that_jumps_back_waits_no_longer_than_one_interval() {
        let plan = Plan::new(1_000);
        // The clock moved back by ten minutes after the sample of 1,000,000.
        let next = plan.next(1_000_000, 400_000);
        assert_eq!(next, 401_000);
        assert!(
            next - LEAD_MS - 400_000 <= 1_000,
            "The wait must be one interval or less."
        );
    }

    /// The job of the store takes the moment of the grid. The job of the list
    /// of the processes takes the moment of the read, which lies 200 ms
    /// earlier on the made-up clock.
    #[test]
    fn the_list_of_the_processes_takes_a_list_at_each_interval_with_the_moment_of_its_read() {
        let shared = Arc::new(Shared::new(History::new()));
        // The first query of `processes` came 5 ms after the first sample.
        let mut clock = MadeUpClock::new(FIRST + 5, 3);
        let mut reads = Vec::new();
        let mut job = list_job(Arc::clone(&shared), ProcessSampler::new());
        run(Plan::new(2_000), FIRST + 5, &mut clock, |at, read| {
            reads.push((at, read));
            job(at, read);
        });
        assert_eq!(
            reads,
            vec![
                (1_700_000_042_000, 1_700_000_041_800),
                (1_700_000_044_000, 1_700_000_043_800),
                (1_700_000_046_000, 1_700_000_045_800),
            ],
            "The list must wake 200 ms before each moment of a grid of 2 seconds."
        );
        let list = shared.list.lock().unwrap();
        assert_eq!(
            list.taken_at(),
            Some(1_700_000_045_800),
            "The list must carry the moment of its read, and never a later moment."
        );
        assert!(
            !list.frame(1_700_000_045_800, 1_700_000_045_800).is_empty(),
            "A window that ends at the moment of the read must hold the list."
        );
    }

    #[test]
    fn a_query_can_take_the_lock_of_the_list_while_the_thread_reads_the_processes() {
        let shared = Arc::new(Shared::new(History::new()));
        let (started, read_runs) = mpsc::channel();
        let mut sampler = ProcessSampler::new();
        sampler.during_read = Some((started, Duration::from_millis(500)));
        let writer = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || shared.record_processes(&mut sampler, 1_000))
        };
        read_runs
            .recv()
            .expect("The read of the processes must start.");
        assert!(
            shared.list.try_lock().is_ok(),
            "A query must take the lock of the list while the thread reads the processes."
        );
        writer.join().expect("The thread must not panic.");
        assert_eq!(
            shared.list.lock().unwrap().taken_at(),
            Some(1_000),
            "The list must reach the queries."
        );
    }

    /// The thread waits on the clock of the machine. A wait that ends by its
    /// time lets the loop continue, and a drop of the sender ends the loop.
    #[test]
    fn the_clock_of_the_machine_waits_for_the_time_and_ends_at_the_stop() {
        let (stop, wait) = mpsc::channel();
        let mut clock = MachineClock { stop: wait };
        assert!(
            clock.wait(1),
            "A wait that reaches its time must let the loop take the next sample."
        );
        assert!(
            clock.wait(0),
            "A wait of zero must let the loop take a sample."
        );
        drop(stop);
        assert!(
            !clock.wait(60_000),
            "A wait after the drop of the sender must end the loop."
        );
    }

    #[test]
    fn a_query_can_take_the_lock_of_the_store_while_the_collector_reads_the_machine() {
        let shared = Arc::new(Shared::new(History::new()));
        let (started, read_runs) = mpsc::channel();
        let mut sampler = Sampler::new();
        sampler.during_read = Some((started, Duration::from_millis(500)));
        let writer = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || {
                shared.record(&mut sampler, &mut History::new(), 1_000, None);
            })
        };
        read_runs
            .recv()
            .expect("The read of the machine must start.");
        assert!(
            shared.store.try_lock().is_ok(),
            "A query must take the lock of the store while the collector reads the machine."
        );
        writer.join().expect("The collector must not panic.");
        assert_eq!(
            moments(&shared),
            vec![1_000],
            "The sample must reach the store."
        );
    }
}
