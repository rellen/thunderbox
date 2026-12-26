//! The runtime that runs the queries and holds the state.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ratatui_core::layout::{Rect, Size};
use thunderbox_core::{
    Align, ChartAxis, Dashboard, Panel, PanelKind, Query, Result, StepWidth, TimeLabelPlace,
    TimeRange, Timestamp, max_data_points, now_ms, parse_duration_ms,
};
use thunderbox_source::Registry;
use thunderbox_widgets::{Marker, draws_a_panel};
use tokio::runtime::Handle;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;

use crate::grid::{CollapsedRows, fill_panel, hidden, panel_width, places_of_screen};
use crate::query::{PanelJob, PanelQueries, load_choices, run_all};
use crate::snapshot::{PanelState, Snapshot};
use crate::variable::{Choices, Variables};

/// The width of the area that holds the panels, in terminal cells, before the
/// first draw.
///
/// The runtime divides this width onto the panels of the dashboard, as
/// [`crate::DashboardView`] divides the real width. It replaces this number as
/// soon as a caller reports a real area.
///
/// The runtime holds no height of its own before that report. It asks a data
/// source about every panel of the dashboard until a caller reports an area. A
/// height that this crate guessed could be too small, and the first picture
/// would then hold no panel at all. A caller that never reports an area, such
/// as a program that draws nothing, also keeps every panel under this rule.
const ASSUMED_WIDTH: u16 = 80;

/// The time that a new area must stand still before the runtime uses it.
///
/// A caller reports the area of the panels on each wake. A wake is one pass of
/// the loop of the caller. The caller wakes also when it draws no frame, so it
/// reports the area at least as often as it draws. A person who drags the edge
/// of a terminal window therefore reports a new area many times each second.
/// The runtime holds such an area for this time, so that person sends one set
/// of queries and not one set for each wake.
///
/// The program that runs alone and the example `full_embed` each wake at least
/// ten times each second. This time covers more than two wakes of such a
/// program, and it does not grow with the refresh interval.
pub const AREA_QUIET_TIME: Duration = Duration::from_millis(250);

/// The longest time that the runtime holds a new area.
///
/// An area that changes on each wake never stands still for
/// [`AREA_QUIET_TIME`]. A panel area that grows and shrinks by one cell is one
/// example, and a scroll bar that appears and disappears makes one. The runtime
/// would hold such an area for as long as it moved, and the point limit would
/// stay wrong for that whole time. This value ends that wait.
///
/// The value is four times the quiet time. A person who drags the corner of a
/// terminal window therefore still sends few sets of queries. An area that
/// never stands still reaches the data source as well.
pub const AREA_MAX_HOLD: Duration = Duration::from_millis(1000);

/// What the runtime does with the answers that the panels hold.
///
/// A set of queries is the whole group of queries that one refresh sends. The
/// runtime keeps the answers of the set before, unless those answers describe
/// another window.
///
/// A window is the pair of moments that a time range names, and the moment
/// that named them. The range `the last five minutes` names a new window on
/// each refresh, and the runtime keeps the answers of such a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    /// The runtime keeps the answer of each panel.
    ///
    /// A panel that the renderer drops keeps its answer as well. The new set of
    /// queries asks no data source about that panel, and it writes the answer
    /// back. A panel that holds an error is the one exception, because no later
    /// set of queries can clear such an error. [`kept_state`] states that rule.
    Answers,
    /// The runtime puts every panel back to the state that has no answer.
    Nothing,
}

/// The runtime of one dashboard.
///
/// This type behaves as a library. It never makes an async runtime, it never
/// owns the terminal, it never owns the key bindings, and it never changes
/// anything outside itself. ADR 0015 in `docs/contributor/adr` states those rules in
/// full.
///
/// The runtime holds no lock that the code which draws must wait for. A set of
/// queries runs in a background task, and it publishes a whole [`Snapshot`]
/// when it finishes. [`DashboardRuntime::snapshot`] reads the most recent
/// snapshot and returns at once.
pub struct DashboardRuntime {
    dashboard: Dashboard,
    sources: Registry,
    handle: Handle,
    marker: Marker,
    /// The newest area whose point limits the set of queries that runs now
    /// carries.
    ///
    /// The runtime divides this area onto the panels, and each panel then holds
    /// a size of its own. [`DashboardRuntime::point_limits`] holds that step.
    ///
    /// The field holds `None` while no caller has reported an area. The runtime
    /// then asks a data source about every panel, at the width `ASSUMED_WIDTH`.
    ///
    /// An area that changes no point limit reaches this field without a set of
    /// queries. [`DashboardRuntime::take_area`] holds that step. The point
    /// limits of this field always match the point limits of the set of queries
    /// that runs now. The area itself can be a later one.
    area: Option<Size>,
    /// An area that a caller reported, and that no set of queries has used yet.
    ///
    /// The runtime holds `None` here while the newest area equals `area`.
    ///
    /// The width and the height wait together in this one field. A person who
    /// drags the corner of a terminal window changes both numbers. Two fields
    /// would then cost two sets of queries for one drag.
    pending_area: Option<Size>,
    /// The moment when a caller last reported a new area.
    area_changed_at: Instant,
    /// The moment when the wait of an area began, or `None` while no area
    /// waits and the area of the caller stands still.
    ///
    /// The runtime writes this moment when it arms an area that costs a set of
    /// queries and no wait is open. An area that costs none makes no point
    /// limit wrong, so it opens no wait.
    ///
    /// The runtime writes `None` when a set of queries starts, and also when
    /// the area of a caller stands still and no area waits.
    /// [`DashboardRuntime::end_the_wait_of_a_settled_area`] takes that second
    /// step. The runtime leaves the moment as it is at every other step.
    ///
    /// A report that needs no set of queries therefore does not end the wait.
    /// The area of one caller moves between a size that needs a set and a size
    /// that does not. Such a caller would otherwise start this wait again on
    /// every second frame. Neither [`AREA_QUIET_TIME`] nor [`AREA_MAX_HOLD`]
    /// could then pass, and that area would never reach a data source.
    area_wait_since: Option<Instant>,
    /// The row panels that are collapsed now.
    ///
    /// The runtime asks a data source for nothing about a panel that a
    /// collapsed row panel hides. Each snapshot carries a copy of this value,
    /// and the renderer reads that copy. [`DashboardRuntime::toggle_row`]
    /// changes it.
    collapsed: CollapsedRows,
    /// The panel that fills the whole area of the panels, or `None` while the
    /// screen shows every panel.
    ///
    /// The runtime asks a data source for nothing about each other panel in
    /// that state. It asks for the points of the whole area for this panel.
    /// Each snapshot carries a copy of this value, and the renderer
    /// reads that copy. [`DashboardRuntime::set_full_screen`] changes it. The
    /// value never names a row panel, and never a position past the last
    /// panel.
    full_screen: Option<usize>,
    range: TimeRange,
    /// The choices of each variable, and the value that each one holds.
    variables: Variables,
    /// The channel that carries the choices of each variable that states a
    /// query.
    ///
    /// The runtime asks the data sources one time, in a task of its own. The
    /// field holds `None` while no such task runs. That covers a dashboard
    /// which declares no variable of that form, and also the time after
    /// [`DashboardRuntime::tick`] took the answer.
    choices: Option<AskedForChoices>,
    rx: watch::Receiver<Arc<Snapshot>>,
    tx: watch::Sender<Arc<Snapshot>>,
    /// The task that runs the set of queries now.
    ///
    /// The runtime stops the old task before it starts a new one. A task that
    /// already passed its last await point still finishes, and the generation
    /// number then stops it from the publication of its answer.
    task: Option<JoinHandle<()>>,
    /// The number of the set of queries that runs now.
    ///
    /// The runtime raises this number before it starts a new set of queries.
    /// Each task carries the number that started it, and [`publish`] compares
    /// the two numbers. The task runs on another thread, so the number sits in
    /// an atomic value behind an [`Arc`].
    generation: Arc<AtomicU64>,
    /// The time between two refreshes. `None` means that the dashboard
    /// refreshes only when a caller asks.
    interval: Option<Duration>,
    /// The time when the runtime last started a set of queries.
    last_refresh: Instant,
    /// The moment when the interval starts the next refresh.
    ///
    /// The moments of the interval lie one interval apart, on a clock that a
    /// late wake does not move. [`Due`] states the two kinds of that clock. A
    /// runtime with no interval ignores this field.
    due: Due,
}

impl DashboardRuntime {
    /// Returns a runtime, and starts the first set of queries.
    ///
    /// The caller supplies the `Handle`. This type never makes an async runtime
    /// of its own, so a program that already runs tasks can hold a dashboard.
    ///
    /// The caller must supply a `Handle` of an async runtime that holds the
    /// timer of tokio. The dashboard holds each query to a limit, and that
    /// limit reads the timer. `#[tokio::main]` and `Runtime::new` each build
    /// such a runtime. A caller that builds its own runtime calls `enable_time`
    /// or `enable_all` on the builder.
    ///
    /// That runtime must also run a task on a thread other than the thread that
    /// draws. This type starts a task for each panel, and a loop that draws
    /// often waits for a key without an await. Such a loop parks its thread, so
    /// a runtime of the flavour `current_thread` polls no query task. Every
    /// panel then reads `loading…` for ever, and no error and no limit ends
    /// that wait. `Builder::new_multi_thread` builds a runtime that holds this
    /// rule, and both programs of this repository call it.
    ///
    /// # Errors
    ///
    /// This function returns an error if [`Dashboard::validate`] rejects the
    /// dashboard.
    ///
    /// # Panics
    ///
    /// The task of a panel panics when the async runtime of the `Handle` holds
    /// no timer of tokio. This function cannot read that fault, because tokio
    /// offers no way to ask a `Handle` for its timer. The panic ends the task
    /// of that panel, and the panel then holds an error that names the fault.
    /// Every panel reads the timer, so every panel holds that error.
    pub fn new(dashboard: Dashboard, sources: Registry, handle: Handle) -> Result<Self> {
        Self::new_at(dashboard, sources, handle, Moment::now())
    }

    /// Does the work of [`DashboardRuntime::new`] for a start at the moment
    /// `now`.
    ///
    /// A test passes a moment of its own, so a test decides where the start
    /// lies between two whole seconds.
    fn new_at(
        dashboard: Dashboard,
        sources: Registry,
        handle: Handle,
        now: Moment,
    ) -> Result<Self> {
        dashboard.validate()?;
        let range = dashboard.time.clone();
        let interval = match &dashboard.refresh {
            None => None,
            Some(text) => u64::try_from(parse_duration_ms(text)?)
                .ok()
                .map(Duration::from_millis),
        };
        let variables = Variables::new(&dashboard.variables);
        let choices = ask_for_choices(&dashboard, &sources, &handle);
        let collapsed = CollapsedRows::of(&dashboard);
        let marker = dashboard.marker_in_effect();
        let mut first = Snapshot::loading(dashboard.panels.len(), range.clone());
        first.variables = variables.values();
        first.collapsed = collapsed.clone();
        let (tx, rx) = watch::channel(Arc::new(first));
        let mut runtime = Self {
            dashboard,
            sources,
            handle,
            marker,
            area: None,
            pending_area: None,
            area_changed_at: Instant::now(),
            area_wait_since: None,
            collapsed,
            full_screen: None,
            range,
            variables,
            choices,
            rx,
            tx,
            task: None,
            generation: Arc::new(AtomicU64::new(0)),
            interval,
            last_refresh: now.steady,
            due: Due::first(interval, now),
        };
        // The channel already holds a snapshot in which every panel waits for
        // an answer. The first set of queries therefore keeps that snapshot,
        // and it needs no rule of its own.
        runtime.refresh();
        Ok(runtime)
    }

    /// Sets the marker of the dashboard, which is the glyph that a chart draws a
    /// point with.
    ///
    /// The runtime starts with the marker that the field `marker` of the
    /// dashboard states, or with braille when the dashboard states none. A panel
    /// that states a marker of its own draws with that marker, and this method
    /// does not change it. ADR 0138 in `docs/contributor/adr` states the rule.
    ///
    /// The marker decides how many points a panel asks for, so a change here
    /// starts the queries again. The panels keep the answers that they hold,
    /// because the marker changes the number of points and not the window.
    ///
    /// A program can call this method on each wake. Both programs of this
    /// repository do so, also on a wake that draws no frame. The comparison
    /// below is the reason that such a call is safe: an equal marker starts
    /// nothing. Keep that comparison. Without it, ten wakes over 200
    /// milliseconds start ten sets of queries, and no panel ever leaves
    /// [`crate::PanelState::Loading`]. The test
    /// `the_first_wake_of_a_program_that_starts_with_the_marker_of_the_file_starts_no_set_of_queries`
    /// holds this rule.
    pub fn set_marker(&mut self, marker: Marker) {
        if self.marker != marker {
            self.marker = marker;
            self.refresh();
        }
    }

    /// Reports the area that holds the panels, in terminal cells.
    ///
    /// The caller must report the area that it gives to
    /// [`crate::DashboardView::render`]. The runtime reads the width and the
    /// height of that area, and it reads nothing else of it. A caller that
    /// reports another area makes the runtime hold a wrong belief about the
    /// screen. The panels of that caller then ask for the wrong points.
    ///
    /// The caller gives the area of every panel, and not the area of one panel.
    /// The runtime divides that area onto the panels of the dashboard, as
    /// [`crate::DashboardView`] divides it. Each panel then asks for one point
    /// for each position that the marker can address inside that panel. A
    /// caller reports the area on each wake, and the runtime reads it on each
    /// wake.
    ///
    /// The runtime asks a data source for nothing for a panel that the renderer
    /// drops. The renderer draws no panel under 3 cells wide or under 3 cells
    /// high, and it drops such a panel. That panel keeps the answer that it
    /// held, until an area that draws it reaches a data source. The panel
    /// holds [`crate::PanelState::Loading`] in place of an error, and in place
    /// of an answer of another window.
    ///
    /// The first area that a caller reports reaches the data source at once,
    /// unless it changes no point limit. The runtime ran its first set of
    /// queries before that report. That set carried the width `ASSUMED_WIDTH`
    /// of 80 cells, and it asked about every panel. The first picture must hold
    /// the correct number of points.
    ///
    /// A later area that changes no point limit and drops no panel costs no
    /// set of queries either. The width of an area decides the point limit of
    /// each panel, and the height decides which panels the renderer drops. A
    /// person who drags the bottom edge of a terminal window therefore reaches
    /// no data source.
    ///
    /// Every other later area waits. The runtime uses such an area when no set
    /// of queries runs, and when one of these two conditions holds:
    ///
    /// - the area has stood still for [`AREA_QUIET_TIME`];
    /// - the area has waited for [`AREA_MAX_HOLD`].
    ///
    /// [`DashboardRuntime::tick`] takes that step, and a caller that drives
    /// `tick` needs no other call. A person who drags the corner of a terminal
    /// window therefore sends one set of queries, and not one set for each
    /// frame. The second condition serves a caller whose area never stands
    /// still.
    ///
    /// Each start of a set of queries also takes the area that waits, whatever
    /// started that set. A change of the marker after a change of the area
    /// therefore sends one set of queries that carries both.
    ///
    /// The panels keep the answers that they hold, because the area changes the
    /// number of points and not the window.
    pub fn set_panel_area(&mut self, area: Size) {
        if self.area.is_none() {
            self.area = Some(area);
            // A first area that changes no point limit and drops no panel asks
            // for nothing. The set of queries that runs already carries the
            // answer that this area needs.
            if self.limits_for(Some(area)) != self.limits_for(None) {
                self.refresh();
            }
            return;
        }
        if self.newest_area() == Some(area) {
            return;
        }
        let now = Instant::now();
        self.area_changed_at = now;
        // An area that returns to the area of the set that runs asks for
        // nothing. A person who drags the corner of a window back to the place
        // where it started therefore sends no set of queries.
        self.pending_area = (Some(area) != self.area).then_some(area);
        // The wait of an area holds the time that a point limit stays wrong to
        // one length. An area that changes no point limit makes no point limit
        // wrong, so it starts no wait. A caller can move through such areas
        // for longer than [`AREA_MAX_HOLD`]. Such a caller would otherwise
        // leave a wait open. The next area that changes a point limit would
        // then reach a data source at once.
        //
        // The wait of an area starts when the first such area arrives, and a
        // later change does not start it again. An area that changes on every
        // frame therefore still reaches the data source.
        if self.area_wait_since.is_none() && self.pending_area_costs_a_set() {
            self.area_wait_since = Some(now);
        }
    }

    /// Returns the newest area of the panels, which is the area that the next
    /// set of queries carries.
    ///
    /// The method returns `None` while no caller has reported an area.
    fn newest_area(&self) -> Option<Size> {
        self.pending_area.or(self.area)
    }

    /// Returns `true` when an area that waits must reach the data source now.
    ///
    /// The runtime uses such an area when it has stood still for
    /// [`AREA_QUIET_TIME`], or when it has waited for [`AREA_MAX_HOLD`]. The
    /// second condition serves a caller whose area never stands still, and it
    /// holds the wait of an area to a known length.
    ///
    /// Both conditions also ask that no set of queries runs. A new set would
    /// otherwise stop the set that runs before its answer arrived.
    fn area_is_due(&self) -> bool {
        let quiet = self.area_changed_at.elapsed() >= AREA_QUIET_TIME;
        let waited = self
            .area_wait_since
            .is_some_and(|since| since.elapsed() >= AREA_MAX_HOLD);
        self.pending_area.is_some() && (quiet || waited) && !self.is_refreshing()
    }

    /// Returns `true` when the area that waits needs a set of queries.
    ///
    /// The height of an area decides which panels the renderer drops, and the
    /// width decides the point limit of each panel. An area that changes
    /// neither asks a data source for exactly what the set of queries before
    /// asked. A person who drags the bottom edge of a terminal window therefore
    /// starts no set of queries.
    ///
    /// The method reads the panels that the new area draws, and it reads no
    /// other panel. A panel that the new area drops asks a data source for
    /// nothing, so a point limit that it loses costs no set of queries. A
    /// height that hides one panel of a column therefore leaves every other
    /// panel of that column with the answer that it holds.
    ///
    /// A panel that the new area draws and that the area before dropped costs a
    /// set of queries. The runtime holds no point limit for such a panel, so it
    /// cannot know whether the answer that the panel holds has the right shape.
    ///
    /// The method returns `false` when no area waits. No caller reads it in
    /// that state, because [`DashboardRuntime::area_is_due`] asks that an area
    /// waits.
    fn pending_area_costs_a_set(&self) -> bool {
        let Some(area) = self.pending_area else {
            return false;
        };
        let before = self.limits_for(self.area);
        self.limits_for(Some(area))
            .into_iter()
            .zip(before)
            .any(|(after, before)| after.is_some() && after != before)
    }

    /// Takes the area that waits into the field that holds the area in use.
    ///
    /// [`DashboardRuntime::tick`] calls this method for an area that costs no
    /// set of queries. [`DashboardRuntime::start`] calls it for an area that a
    /// set of queries carries.
    ///
    /// The runtime holds the area of the set of queries that runs now, and it
    /// reads that area for each later comparison. An area that costs no set of
    /// queries must therefore still reach that field.
    ///
    /// The method leaves the wait of that area open.
    /// [`DashboardRuntime::end_the_wait_of_a_settled_area`] states which step
    /// ends it.
    fn take_area(&mut self) {
        if let Some(area) = self.pending_area.take() {
            self.area = Some(area);
        }
    }

    /// Clears the error of each panel that the area in use drops.
    ///
    /// A set of queries writes that state through [`kept_state`]. A tick that
    /// takes an area without a set of queries must write it as well. The
    /// runtime asks no data source about a panel that the renderer drops, so no
    /// later set of queries could clear such an error.
    /// [`Snapshot::error_count`] would count it, and the status row of a
    /// program would name a fault that nobody can repair.
    ///
    /// The method writes into the channel only when it changes a panel. A tick
    /// that changes nothing therefore wakes no reader of that channel.
    fn clear_the_error_of_each_panel_that_the_area_drops(&mut self) {
        let limits = self.point_limits();
        self.tx.send_if_modified(|held| {
            let drops_a_panel_that_holds_an_error = limits
                .iter()
                .enumerate()
                .any(|(index, limit)| limit.is_none() && held.panel(index).error().is_some());
            if !drops_a_panel_that_holds_an_error {
                return false;
            }
            let held = Arc::make_mut(held);
            for (index, limit) in limits.iter().enumerate() {
                if limit.is_none() && held.panels[index].error().is_some() {
                    held.panels[index] = PanelState::Loading;
                }
            }
            true
        });
    }

    /// Ends the wait of an area that stands still, and that waits for nothing.
    ///
    /// Two steps leave no area in the wait. [`DashboardRuntime::tick`] takes an
    /// area that costs no set of queries. [`DashboardRuntime::set_panel_area`]
    /// drops the area that waits when a caller reports the area in use again.
    /// Neither step ends the wait by itself, because a caller that still moves
    /// would then start that wait again on its next report.
    ///
    /// This method reads the same quiet time that
    /// [`DashboardRuntime::area_is_due`] reads. A caller that stands still for
    /// [`AREA_QUIET_TIME`] has settled, so no area waits and the wait ends. A
    /// caller that still moves keeps the wait, and [`AREA_MAX_HOLD`] therefore
    /// still holds the whole of that movement to one length.
    fn end_the_wait_of_a_settled_area(&mut self) {
        if self.pending_area.is_none() && self.area_changed_at.elapsed() >= AREA_QUIET_TIME {
            self.area_wait_since = None;
        }
    }

    /// Collapses an expanded row panel, or expands a collapsed one.
    ///
    /// The value `index` is the position of the row panel in the dashboard.
    /// The method does nothing for a position that holds no row panel.
    /// [`crate::row_key`] maps a key to that position.
    ///
    /// The method writes the new state into the snapshot that the channel
    /// holds, so the next frame draws it. It then compares the point limit of
    /// each panel before and after the change:
    ///
    /// - A panel that now draws, and that drew nothing before, starts a set of
    ///   queries. An expanded row panel shows such panels. A collapse can show
    ///   one too, because each panel that remains grows. The runtime asked no
    ///   data source about such a panel, so the answer that it holds can be
    ///   old.
    /// - A change that only hides panels starts no set of queries. A width
    ///   decides the point limit of a panel, and a collapse changes no width.
    ///   The runtime clears the error of each panel that it hides, because no
    ///   later set of queries reaches such a panel.
    ///
    /// A program calls this method from a key press. The method starts at most
    /// one set of queries for each call. A key that a person holds down
    /// therefore costs one set for each repeat.
    pub fn toggle_row(&mut self, index: usize) {
        if self.dashboard.panels.get(index).map(|p| p.kind) != Some(PanelKind::Row) {
            return;
        }
        let before = self.point_limits();
        self.collapsed.toggle(index);
        let collapsed = self.collapsed.clone();
        self.tx
            .send_modify(|held| Arc::make_mut(held).collapsed = collapsed);
        let appears = self
            .point_limits()
            .iter()
            .zip(&before)
            .any(|(after, before)| after.is_some() && before.is_none());
        if appears {
            self.refresh();
        } else {
            self.clear_the_error_of_each_panel_that_the_area_drops();
        }
    }

    /// Returns the row panels that are collapsed now.
    pub fn collapsed_rows(&self) -> &CollapsedRows {
        &self.collapsed
    }

    /// Shows one panel on the whole area of the panels, or every panel.
    ///
    /// The full screen is the state in which one panel fills the whole area of
    /// the panels. The value `Some(panel)` shows the panel at that position
    /// alone, and the value `None` shows every panel again.
    /// [`crate::full_screen_key`] maps a key to this value. The method does
    /// nothing for a row panel, which shows no data, and for a position past
    /// the last panel. It also does nothing for a value that equals the state
    /// that the runtime holds, so a program can pass the same state again.
    ///
    /// The method writes the new state into the snapshot that the channel
    /// holds, so the next frame draws it. A set of queries that started before
    /// the change keeps the new state when it answers. The method then compares
    /// the point limit of each panel before and after the change:
    ///
    /// - A panel that the new screen draws, and whose point limit changed,
    ///   starts a set of queries at once. The panel of the full screen takes
    ///   the width of the whole area, so its point limit grows. The panels that
    ///   a return to the dashboard shows held no point limit, so they count as
    ///   well. Each panel keeps the answer that it holds, and it draws that
    ///   answer at the new size until the set answers.
    /// - A change that only hides panels starts no set of queries. A panel
    ///   that holds the whole width of the grid already asks for the points of
    ///   the whole area. The runtime clears the error of each panel that it
    ///   hides, because no later set of queries reaches such a panel.
    ///
    /// The change starts its set of queries at once, and it does not wait as a
    /// new area waits. The program reports the same area of the panels in both
    /// states. One key is also one change, and not a stream of areas. A key
    /// that a person holds down therefore costs one set for each repeat, as a
    /// key of a row panel does.
    ///
    /// On the full screen, the runtime asks a data source for nothing about
    /// each other panel. Each such panel keeps the answer that it holds, as a
    /// panel that a collapsed row panel hides does. A return to the dashboard
    /// therefore draws those answers at once.
    ///
    /// The panel of the full screen fills the area also when a collapsed row
    /// panel hides it. [`crate::full_screen_key`] never asks for such a panel,
    /// and a later collapse changes no place on the full screen.
    pub fn set_full_screen(&mut self, panel: Option<usize>) {
        if panel.is_some() && fill_panel(&self.dashboard, panel).is_none() {
            return;
        }
        if panel == self.full_screen {
            return;
        }
        let before = self.point_limits();
        self.full_screen = panel;
        self.tx
            .send_modify(|held| Arc::make_mut(held).full_screen = panel);
        let changed = self
            .point_limits()
            .iter()
            .zip(&before)
            .any(|(after, before)| after.is_some() && after != before);
        if changed {
            self.refresh();
        } else {
            self.clear_the_error_of_each_panel_that_the_area_drops();
        }
    }

    /// Returns the panel that fills the whole area of the panels, or `None`
    /// while the screen shows every panel.
    pub fn full_screen(&self) -> Option<usize> {
        self.full_screen
    }

    /// Sets the time range that every panel shares, and starts the queries
    /// again.
    ///
    /// The runtime puts every panel back to the state that has no answer when
    /// the new range differs from the range before. Those answers describe
    /// another window, and a reader would misread them.
    ///
    /// The runtime compares the two expressions of the range, and not the two
    /// windows that they name. A range that says `the last five minutes` names
    /// a later window on each refresh, and the panels keep their answers.
    ///
    /// The method starts a new set of queries on every call, even when the new
    /// range equals the range before. A caller therefore calls this method
    /// from a key press, and never on each wake. A caller that pushed a range
    /// on each wake would stop and start a set of queries on each wake.
    pub fn set_time_range(&mut self, range: TimeRange) {
        let kept = if self.range == range {
            Kept::Answers
        } else {
            Kept::Nothing
        };
        self.range = range;
        self.start(kept);
    }

    /// Starts the queries again when the next refresh is due.
    ///
    /// The caller drives this method from its own event loop. thunderbox starts
    /// no timer of its own, because it owns no event loop. A caller can call
    /// this method as often as it wants, and the method does nothing until the
    /// refresh is due.
    ///
    /// The refreshes follow a clock that a late wake does not move. A late
    /// wake therefore delays one refresh and no later refresh. A wake that
    /// comes more than one interval late starts one refresh. The next one is
    /// due at the first moment of the clock that lies after that wake. The
    /// interval selects one of two clocks.
    ///
    /// An interval that is a whole count of seconds follows the wall clock,
    /// which is the clock that tells the time of day. Each refresh is due at a
    /// moment that is a whole multiple of the interval after the Unix epoch.
    /// An interval of 5 seconds is therefore due at the seconds 0, 5, 10, and
    /// so on of each minute. The first set of queries runs when the runtime
    /// starts. The next one is due at the first such moment after that start.
    /// A set of queries that something else started does not move those
    /// moments. Each of these events starts such a set:
    ///
    /// - the key for a refresh;
    /// - a new value of a variable;
    /// - a new time range;
    /// - a new area;
    /// - a collapsed row;
    /// - a change of the full screen.
    ///
    /// A person can set the wall clock, so it can jump. A wall clock that
    /// jumps forward starts one refresh. A wall clock that jumps back starts
    /// none. The next refresh is then due at the first whole multiple of the
    /// interval after the new time. The runtime therefore starts no burst of
    /// refreshes, and it never waits longer than one interval. ADR 0136 in
    /// `docs/contributor/adr` states these rules.
    ///
    /// Each other interval follows a steady clock, which no person can set.
    /// An interval of 500 milliseconds is an example. The first refresh is due
    /// one interval after the runtime starts. A refresh that the interval
    /// started sets the next due moment to one interval after the last due
    /// moment. A set of queries that something else started sets this clock
    /// again, and the next refresh is then due one interval after that start.
    /// ADR 0114 in `docs/contributor/adr` states these rules.
    ///
    /// A caller that wakes only at its own period starts each refresh up to one
    /// period late, and the error does not add up. A caller can wake at the
    /// due moment when it waits for the time that
    /// [`DashboardRuntime::time_until_refresh`] gives.
    ///
    /// The method starts nothing while a set of queries still waits for an
    /// answer. A data source that answers slower than the interval therefore
    /// finishes one set of queries. The runtime does not stop each set before
    /// the answer arrives.
    ///
    /// A data source that never answers stops no later tick. The runtime holds
    /// each query to a limit, so every set of queries ends. The panel of such a
    /// data source then holds that wait as its error, and this method starts
    /// the next set. [`crate::DEFAULT_ANSWER_LIMIT`] states the limit for a
    /// data source that states none of its own.
    ///
    /// One set of queries runs its panels at the same time. A dashboard of
    /// four panels, each on a data source that never answers, therefore holds
    /// one set for that limit alone. This method starts nothing in that time.
    ///
    /// The method also gives an area that waits to a new set of queries.
    /// [`DashboardRuntime::set_panel_area`] states that rule. This step comes
    /// before the check of the interval, so a dashboard that states no refresh
    /// interval receives a new area as well.
    ///
    /// The method also takes the choices of each variable that states a query.
    /// [`DashboardRuntime::variables`] states that rule. A caller that drives
    /// this method therefore needs no other call for a variable.
    ///
    /// An area that waits and that changes no point limit reaches the runtime
    /// without a set of queries. The method takes such an area and then reads
    /// the interval, exactly as it reads the interval when no area waits.
    ///
    /// The method returns `true` when it started a new set of queries. A tick
    /// that started a set for an area therefore returns `true`. A tick that
    /// started one for the interval or for a variable returns `true` as well.
    /// A tick that took an area and started no set returns `false`.
    pub fn tick(&mut self) -> bool {
        self.tick_at(Moment::now())
    }

    /// Does the work of [`DashboardRuntime::tick`] for a wake at the moment
    /// `now`.
    ///
    /// A test passes a moment of its own, so a test drives the two clocks of
    /// the refreshes without a wait.
    fn tick_at(&mut self, now: Moment) -> bool {
        if self.take_choices() {
            return true;
        }
        if self.area_is_due() {
            // An area that changes no point limit and drops no panel asks for
            // nothing. The set of queries that ran already carries the answer
            // that this area needs, so the runtime takes the area and starts
            // no set.
            if self.pending_area_costs_a_set() {
                self.refresh();
                return true;
            }
            self.take_area();
            self.clear_the_error_of_each_panel_that_the_area_drops();
        }
        self.end_the_wait_of_a_settled_area();
        let Some(interval) = self.interval else {
            return false;
        };
        // A wall clock that moved back takes its new due moment here. The
        // runtime must keep that moment, because a later wake compares the
        // clock with it.
        self.due = self.due.settled(now, interval);
        if !self.due.until(now, interval).is_zero() {
            return false;
        }
        if self.is_refreshing() {
            return false;
        }
        let next = self.due.after_a_refresh(now, interval);
        self.refresh();
        // The call of `refresh` set a steady clock again from its own start.
        // A refresh of the interval keeps the clock instead.
        self.due = next;
        true
    }

    /// Returns the time until the interval starts the next refresh.
    ///
    /// The method returns `None` when the interval can start no refresh. This
    /// happens for a dashboard that states no field `refresh`. It also happens
    /// while a set of queries runs, because [`DashboardRuntime::tick`]
    /// starts nothing then. The method returns zero when the refresh is due
    /// now or late. The time is never longer than one interval.
    ///
    /// A program that waits for an event can wait no longer than this time. It
    /// then wakes at the due moment, and each refresh starts when it is due.
    /// A program must not wait for zero time for ever. A refresh that is
    /// due starts at the next call of `tick`, and the time then grows again.
    pub fn time_until_refresh(&self) -> Option<Duration> {
        self.time_until_refresh_at(Moment::now())
    }

    /// Does the work of [`DashboardRuntime::time_until_refresh`] for the moment
    /// `now`.
    fn time_until_refresh_at(&self, now: Moment) -> Option<Duration> {
        let interval = self.interval?;
        if self.is_refreshing() {
            return None;
        }
        Some(self.due.until(now, interval))
    }

    /// Returns the time between two refreshes.
    ///
    /// The method returns `None` for a dashboard that states no field
    /// `refresh`. Such a dashboard does not refresh on a clock.
    /// [`Dashboard::validate`] returns an error for a refresh of 0, so a
    /// period of zero never reaches this value.
    pub fn refresh_interval(&self) -> Option<Duration> {
        self.interval
    }

    /// Returns the time range that every panel shares.
    pub fn time_range(&self) -> &TimeRange {
        &self.range
    }

    /// Returns the choices of each variable, and the value that each one
    /// holds.
    ///
    /// The method returns a state that holds nothing for a dashboard which
    /// declares no variable. A program reads this state to draw the variables,
    /// and it also passes it to [`crate::variable_key`].
    ///
    /// The runtime asks the data source of each variable that states a query
    /// one time, when it starts. [`DashboardRuntime::tick`] takes that answer,
    /// so this method returns the choices of such a variable only after a
    /// caller has driven `tick`. The choices of a variable that states
    /// `options` are there from the first call.
    pub fn variables(&self) -> &Variables {
        &self.variables
    }

    /// Takes a new selection, and starts the queries again when a value
    /// changed.
    ///
    /// The caller reads the state from [`DashboardRuntime::variables`], and it
    /// asks [`crate::variable_key`] for the new state. A program therefore
    /// calls this method from a key press.
    ///
    /// The method starts a new set of queries only when a value differs from
    /// the value before. A key that moves the cursor from one variable to
    /// another asks a data source for nothing.
    ///
    /// The runtime puts every panel back to the state that has no answer when
    /// a value changed. The answers of the set before describe another
    /// question, and a reader would misread them.
    pub fn set_variables(&mut self, variables: Variables) {
        let changed = variables.values() != self.variables.values();
        self.variables = variables;
        if changed {
            self.start(Kept::Nothing);
        }
    }

    /// Takes the choices that the data sources returned.
    ///
    /// The method returns `true` when it started a new set of queries. It
    /// starts one only when a value changed, as
    /// [`DashboardRuntime::set_variables`] does. An answer that holds the
    /// value of every variable therefore costs no second set of queries.
    ///
    /// The method reads the channel and returns at once. It never waits for a
    /// data source.
    fn take_choices(&mut self) -> bool {
        let Some(asked) = &mut self.choices else {
            return false;
        };
        let loaded = match asked.rx.try_recv() {
            Ok(loaded) => loaded,
            Err(oneshot::error::TryRecvError::Empty) => return false,
            // The task ended before it sent an answer. The runtime asks no
            // more, and each variable keeps the value that the dashboard
            // states.
            Err(oneshot::error::TryRecvError::Closed) => {
                self.choices = None;
                return false;
            }
        };
        self.choices = None;
        let before = self.variables.values();
        self.variables.take_choices(loaded);
        if self.variables.values() == before {
            return false;
        }
        self.start(Kept::Nothing);
        true
    }

    /// Returns the dashboard that this runtime draws.
    pub fn dashboard(&self) -> &Dashboard {
        &self.dashboard
    }

    /// Returns the most recent snapshot.
    ///
    /// The method returns at once. It never waits for a query. The code that
    /// draws calls this method on each wake, or it waits on the receiver of
    /// [`DashboardRuntime::subscribe`] and calls this method after a change.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.rx.borrow().clone()
    }

    /// Returns `true` while a set of queries waits for an answer.
    ///
    /// The panels then hold the answers of the set of queries before, or they
    /// hold no answer at all. They hold no answer when this is the first set,
    /// and also when the runtime put every panel back because the window
    /// changed.
    pub fn is_refreshing(&self) -> bool {
        self.rx.borrow().is_refreshing()
    }

    /// Returns the time that the set of queries which runs now has waited.
    ///
    /// The method returns `None` when no set of queries runs. The runtime
    /// reads the clock when it starts a set, so this time describes the set
    /// itself. A program that draws therefore reports a data source that
    /// answers slowly, and it does not report the age of its own frames.
    pub fn refresh_age(&self) -> Option<Duration> {
        self.is_refreshing().then(|| self.last_refresh.elapsed())
    }

    /// Returns a receiver that reports each new snapshot.
    ///
    /// A program that draws only after a change reads this receiver. The
    /// program `thunderbox` and the example `full_embed` ask the receiver on
    /// each wake. They draw a frame only when the receiver reports a change, or
    /// when another fact of the frame changed.
    ///
    /// A comparison of two snapshots by the address of their `Arc` is not a
    /// safe replacement. The runtime edits a snapshot in place when no other
    /// owner holds its `Arc`. The address then stays the same. The receiver
    /// reports such an edit.
    pub fn subscribe(&self) -> watch::Receiver<Arc<Snapshot>> {
        self.rx.clone()
    }

    /// Returns the point limit of each panel, in the order of the dashboard.
    ///
    /// The value is `None` for a panel that the renderer drops. The renderer
    /// draws no panel under 3 cells wide or under 3 cells high, and
    /// [`thunderbox_widgets::draws_a_panel`] holds that rule. The runtime asks a
    /// data source for nothing for such a panel.
    ///
    /// Every value is `Some` while no caller has reported an area. The runtime
    /// then knows no height, so it can drop no panel. It reads the width
    /// `ASSUMED_WIDTH` for the point limit of each panel.
    ///
    /// The method reads the place of each panel from [`crate::grid::places`],
    /// which is the function that the renderer reads for the place of that
    /// panel. A panel therefore asks a data source for the points of the width
    /// that it draws, and the two parts drop the same panels.
    ///
    /// The value is `None` for a row panel, which shows no data. It is `None`
    /// as well for a panel that a collapsed row panel hides, with an area or
    /// without one. The runtime knows which row panels are collapsed before
    /// any caller reports an area.
    ///
    /// On the full screen, the value is `None` for each panel except the panel
    /// of the full screen. That panel takes the width of the whole area, or
    /// the width `ASSUMED_WIDTH` while no caller has reported an area.
    /// [`crate::grid::places_of_screen`] holds the place, and the renderer
    /// reads the same function.
    ///
    /// A panel that holds few cells asks for few points. The default dashboard
    /// holds a panel of 8 grid columns of 24, and that panel asked for the
    /// points of the whole area before this rule. It asked for about three
    /// times the points that it draws.
    ///
    /// The width of a panel counts the border of that panel. A panel therefore
    /// asks for a few points more than it draws, and never for fewer.
    fn point_limits(&self) -> Vec<Option<u32>> {
        self.limits_for(self.area)
    }

    /// Returns the point limit that each panel would take on this area.
    ///
    /// The value `None` for `area` states that no caller has reported an area.
    /// [`DashboardRuntime::point_limits`] reads the area that the set of
    /// queries which runs now carries, and this method reads any area. A caller
    /// can therefore ask what an area would cost before it takes that area.
    fn limits_for(&self, area: Option<Size>) -> Vec<Option<u32>> {
        let hidden = hidden(&self.dashboard, &self.collapsed);
        let full = fill_panel(&self.dashboard, self.full_screen);
        let placed = area.map(|area| {
            places_of_screen(
                &self.dashboard,
                &self.collapsed,
                self.full_screen,
                Rect::new(0, 0, area.width, area.height),
            )
        });
        self.dashboard
            .panels
            .iter()
            .enumerate()
            .map(|(index, panel)| {
                if panel.kind == PanelKind::Row {
                    return None;
                }
                let subcells = self.marker_of(panel).horizontal_subcells();
                let Some(placed) = &placed else {
                    // No caller has reported an area. The panel of the full
                    // screen takes the whole assumed width, and the screen
                    // shows no other panel.
                    let width = match full {
                        Some(full) if full == index => ASSUMED_WIDTH,
                        Some(_) => return None,
                        None if hidden[index] => return None,
                        None => panel_width(panel.grid, ASSUMED_WIDTH),
                    };
                    return Some(max_data_points(width, subcells));
                };
                let place = placed[index]?;
                draws_a_panel(place.as_size()).then(|| max_data_points(place.width, subcells))
            })
            .collect()
    }

    /// Returns the marker that gives a panel its points.
    ///
    /// A panel that states a marker draws with it. Each other panel draws with
    /// the marker of the dashboard. A panel that draws a stacked chart takes
    /// braille in place of a line marker ([`Marker::for_chart`]). The point
    /// limit of a panel reads this marker. So does the count of the columns of
    /// dots of a panel. Each of them therefore agrees with the renderer.
    ///
    /// The charts of a strip panel share one grid of time. A strip panel with
    /// a stacked chart therefore takes the points of braille for each of its
    /// charts. A chart that does not stack still draws the line (ADR 0210 in
    /// `docs/contributor/adr`).
    fn marker_of(&self, panel: &Panel) -> Marker {
        panel
            .marker
            .unwrap_or(self.marker)
            .for_chart(panel.draws_a_stack())
    }

    /// Returns the least and the most columns of dots that the plot of a panel
    /// can hold. The method returns `None` for a panel that needs no count.
    ///
    /// Only a time series panel or a strip panel with `step = "round"` needs
    /// the count, because its plot shows more time than its window. Every
    /// chart of a strip has the plot of a time series panel of the same width
    /// (ADR 0149 in `docs/contributor/adr`). [`PanelQueries::plot_dots`] holds
    /// the rule.
    ///
    /// The plot lies inside the border of the panel, to the right of the label
    /// column and of the axis. The chart plans the width of that column when
    /// the first frame arrives. It reads a limit that the frame declares, or
    /// the unit of the frame (ADR 0161 in `docs/contributor/adr`). The runtime
    /// asks before that frame arrives, so it reads each width that the plan
    /// can give. The time that it asks for covers each such plot, so the
    /// request stays the same when the plan arrives:
    ///
    /// - The narrowest column is the `label_width` of the panel, or 1 cell, as
    ///   the label `0` holds. A chart with the time labels below the line holds
    ///   2 cells at least. Its first time label holds 3 characters at least
    ///   (`-2m` or `now`), and the column counts it less one cell.
    /// - The widest column is 12 cells (`999.9Mibit/s`), or the `label_width`
    ///   of the panel when that is wider. Under `align = "column"`, a stack
    ///   gives each of its panels the widest width of the stack. The widest
    ///   `label_width` of the stack therefore counts too.
    /// - A chart gives no more than a third of its width to the labels.
    ///
    /// The argument `budget` is the point limit of the panel, which holds the
    /// width of the panel times the columns of dots of one cell.
    ///
    /// A chart with an axis inside the plot has no label column and no line of
    /// the value axis. The method gives the exact count for such a chart: the
    /// width of the panel less the border, times the columns of dots of one
    /// cell. Both ends of the range hold that count.
    fn plot_dots_of(&self, panel: &Panel, budget: u32) -> Option<(u32, u32)> {
        if !panel.draws_charts() || panel.step != Some(StepWidth::Round) {
            return None;
        }
        let subcells = u32::from(self.marker_of(panel).horizontal_subcells().max(1));
        let width = budget / subcells;
        let inner = width.saturating_sub(2);
        // A chart with an axis inside the plot has no label column and no line
        // of the value axis. Its plot takes the whole inner width, so both ends
        // of the range hold one count (ADR 0126 in docs/contributor/adr).
        if panel.axis.is_some_and(|axis| axis != ChartAxis::Full) {
            return Some((inner * subcells, inner * subcells));
        }
        let stated = panel.label_width.map(u32::from);
        let below = panel.time_labels.unwrap_or_default() == TimeLabelPlace::Below;
        let narrowest = stated.unwrap_or(1).max(if below { 2 } else { 1 });
        let stack = (self.dashboard.align == Align::Column)
            .then(|| {
                self.dashboard
                    .panels
                    .iter()
                    .filter(|other| other.grid.x == panel.grid.x && other.grid.w == panel.grid.w)
                    .filter_map(|other| other.label_width)
                    .max()
            })
            .flatten()
            .map(u32::from);
        let widest = [Some(12), stated, stack]
            .into_iter()
            .flatten()
            .max()
            .unwrap_or(12);
        let widest_label = widest.min(inner / 3);
        let narrowest_label = narrowest.min(widest_label);
        let cells = |label: u32| inner.saturating_sub(label + 1);
        Some((
            cells(widest_label) * subcells,
            cells(narrowest_label) * subcells,
        ))
    }

    /// Returns what the next set of queries does about each panel, in the order
    /// of the dashboard.
    ///
    /// A panel that the renderer draws takes a [`PanelJob::Ask`], which holds
    /// the targets of that panel beside the point limit of that same panel. A
    /// panel that the renderer drops takes a [`PanelJob::Skip`], and the set of
    /// queries asks a data source for nothing about it.
    ///
    /// The list holds one value for each panel, and never fewer. `run_all`
    /// writes the answer of a panel at the position that the dashboard gives
    /// that panel. A list that held no entry for a panel would move every panel
    /// after it.
    ///
    /// A target holds the pattern beside the query. The code that runs the
    /// queries needs both, so this method copies the whole target.
    fn panel_jobs(&self, kept: Kept) -> Vec<PanelJob> {
        let held = self.rx.borrow();
        self.point_limits()
            .into_iter()
            .zip(&self.dashboard.panels)
            .enumerate()
            .map(|(index, (limit, panel))| match limit {
                Some(budget) => PanelJob::Ask(PanelQueries {
                    targets: panel.targets.clone(),
                    budget,
                    plot_dots: self.plot_dots_of(panel, budget),
                    reduce: panel.reduce_of_queries(),
                }),
                // The job carries the state that a panel which the renderer
                // drops keeps. `kept_state` states that rule.
                None => PanelJob::Skip(kept_state(kept, held.panel(index))),
            })
            .collect()
    }

    /// Stops the set of queries that runs now, and starts a new set.
    ///
    /// The new set takes the area that waits, as every other set does.
    /// [`DashboardRuntime::set_panel_area`] states that rule. A caller that
    /// presses the key `r` while a person drags the corner of the window
    /// therefore changes the point limit as well.
    ///
    /// Each panel that the renderer draws keeps the answer that it holds. The
    /// runtime writes `true` into [`Snapshot::refreshing`] instead, and that
    /// field then reports the new answers that are on the way. One task builds
    /// a whole snapshot and publishes it in one step, so two panels never come
    /// from two different sets of queries.
    ///
    /// A panel that the renderer drops keeps the answer that it holds. The new
    /// set asks no data source about that panel, so it writes that answer back.
    /// A set that wrote [`PanelState::Loading`] there instead would draw
    /// `loading…` in that panel until the terminal grows to hold it again.
    ///
    /// The runtime raises the generation number first. A task from an older
    /// generation therefore cannot publish its answers, even when it finishes
    /// after the new task starts. It also reports no end of its own.
    pub fn refresh(&mut self) {
        self.start(Kept::Answers);
    }

    /// Starts a new set of queries, and states what the panels keep.
    ///
    /// The method writes `true` into [`Snapshot::refreshing`] before it starts
    /// the queries, and never inside the task. A caller therefore never reads a
    /// snapshot of the set before that reports no set of queries. A runtime
    /// that holds several threads can let a fast data source answer before this
    /// method returns, and the caller then reads the new answer.
    ///
    /// The method reads the clock once. It gives that moment to `last_refresh`
    /// and to each data source, so the two agree.
    ///
    /// The method takes the area that waits before it reads the point limit.
    /// Every set of queries therefore carries the newest area.
    ///
    /// The method raises the generation number before it stops the task of the
    /// set before. That task then publishes no answer, and it reports no end of
    /// its own. [`ClearOnEnd`] reports the end of a set that ends with no
    /// answer, and a task that the runtime stopped must not reach that report.
    fn start(&mut self, kept: Kept) {
        // An area that waits reaches the data source with this set, whatever
        // started this set. The wait of that area ends here.
        self.take_area();
        self.area_wait_since = None;
        // The number rises before the abort, and never after it. A task that
        // this method stops then finds another number, so it writes nothing
        // into the channel.
        let mine = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.last_refresh = Instant::now();
        // A steady clock starts again here. A clock of the kind `Due::Wall`
        // keeps its moments, so this set of queries moves no later refresh.
        if let (Some(interval), Due::Steady(_)) = (self.interval, self.due) {
            self.due = Due::Steady(self.last_refresh + interval);
        }
        let now = now_ms();

        let panels = self.panel_jobs(kept);
        // The report of the end of this set writes an error into the panels
        // that this set asked about. It writes no error into a panel that the
        // renderer drops, because no query of such a panel ran.
        let asked: Vec<bool> = panels
            .iter()
            .map(|job| matches!(job, PanelJob::Ask(_)))
            .collect();
        let range = self.range.clone();
        let values = self.variables.values();
        let sources = self.sources.clone();
        let tx = self.tx.clone();
        let generation = self.generation.clone();
        let panel_count = self.dashboard.panels.len();

        // No task can write into the channel between the raise of the number
        // above and this report. A task of an older generation reads the number
        // that this method already raised, and the task of this set does not
        // exist yet.
        self.tx.send_if_modified(|held| {
            match kept {
                // The report touches this one field. The panels, the range,
                // and the time of the answer belong to the set of queries
                // before, and they stay together.
                Kept::Answers => Arc::make_mut(held).refreshing = true,
                Kept::Nothing => {
                    let mut no_answer = Snapshot::loading(panel_count, range.clone());
                    no_answer.variables = values.clone();
                    no_answer.collapsed = held.collapsed.clone();
                    no_answer.full_screen = held.full_screen;
                    no_answer.refreshing = true;
                    *held = Arc::new(no_answer);
                }
            }
            true
        });

        self.task = Some(self.handle.spawn(async move {
            // The value `end` reports the end of this set of queries, whether
            // the set answers or not. A data source that panics therefore
            // stops no later tick.
            let end = ClearOnEnd {
                tx,
                generation,
                mine,
                asked,
            };
            let snapshot = run_all(&sources, &panels, &range, now, &values).await;
            publish(&end.tx, &end.generation, end.mine, snapshot);
        }));
    }
}

/// The moment of one wake, on the two clocks of the machine.
///
/// A steady clock is a clock that counts the time that passes, and that no
/// person can set. The wall clock is the clock that tells the time of day. A
/// person can set the wall clock, so it can jump forward and back.
///
/// The runtime reads both clocks one time for each wake. A test passes a
/// moment of its own, so a test drives both clocks without a wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Moment {
    /// The moment on the steady clock.
    steady: Instant,
    /// The moment on the wall clock, in milliseconds after the Unix epoch.
    /// [`now_ms`] gives this number, and a data source receives the same
    /// number as the present moment of its query.
    wall: Timestamp,
}

impl Moment {
    /// Reads the two clocks of the machine.
    fn now() -> Self {
        Self {
            steady: Instant::now(),
            wall: now_ms(),
        }
    }
}

/// The moment when the interval starts the next refresh.
///
/// The kind of the clock depends on the interval, and [`Due::first`] selects
/// it. The kind never changes while the runtime lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Due {
    /// A moment of the steady clock, for an interval that is not a whole
    /// count of seconds.
    ///
    /// The moments lie one interval apart, and the first one lies one
    /// interval after the start of the runtime. A set of queries that the
    /// interval did not start sets this moment to one interval after its own
    /// start. ADR 0114 in `docs/contributor/adr` states those rules.
    Steady(Instant),
    /// A moment of the wall clock, for an interval that is a whole count of
    /// seconds. The number counts the milliseconds after the Unix epoch.
    ///
    /// The moment is a whole multiple of the interval, so it lies on a whole
    /// second. A set of queries that the interval did not start does not move
    /// this moment. ADR 0136 in `docs/contributor/adr` states those rules.
    Wall(Timestamp),
}

impl Due {
    /// Returns the first due moment of a runtime that starts at `now`.
    ///
    /// An interval that is a whole count of seconds takes the wall clock. The
    /// first set of queries runs when the runtime starts. The next one is due
    /// at the first whole multiple of the interval after that start.
    ///
    /// Each other interval takes the steady clock. The first set of queries
    /// then sets the due moment to one interval after its own start.
    fn first(interval: Option<Duration>, now: Moment) -> Self {
        match interval.filter(|interval| is_whole_seconds(*interval)) {
            Some(interval) => Self::Wall(next_on_the_grid(now.wall, millis_of(interval))),
            None => Self::Steady(now.steady),
        }
    }

    /// Returns the due moment that holds at the moment `now`.
    ///
    /// A due moment of the wall clock is never later than the first whole
    /// multiple of the interval after `now`. A wall clock that moved back
    /// leaves the due moment far away, and the function then returns that
    /// first multiple. The runtime therefore never waits longer than one
    /// interval. A due moment of the steady clock stays as it is.
    fn settled(self, now: Moment, interval: Duration) -> Self {
        match self {
            Self::Steady(_) => self,
            Self::Wall(due) => Self::Wall(due.min(next_on_the_grid(now.wall, millis_of(interval)))),
        }
    }

    /// Returns the time from `now` until this due moment.
    ///
    /// The function returns zero when the refresh is due now or late. It
    /// reads the due moment that [`Due::settled`] gives, so the time is never
    /// longer than one interval on the wall clock.
    fn until(self, now: Moment, interval: Duration) -> Duration {
        match self.settled(now, interval) {
            Self::Steady(due) => due.saturating_duration_since(now.steady),
            Self::Wall(due) => {
                Duration::from_millis(u64::try_from(due.saturating_sub(now.wall)).unwrap_or(0))
            }
        }
    }

    /// Returns the due moment that follows a refresh which the interval
    /// started at `now`.
    ///
    /// The next moment is the first moment of the same clock that lies after
    /// `now`. A wake that comes late, and a wall clock that jumped forward,
    /// therefore start one refresh, and they start none for each interval
    /// that passed.
    fn after_a_refresh(self, now: Moment, interval: Duration) -> Self {
        match self {
            Self::Steady(due) => Self::Steady(next_due(due, now.steady, interval)),
            Self::Wall(_) => Self::Wall(next_on_the_grid(now.wall, millis_of(interval))),
        }
    }
}

/// Returns `true` for an interval that is a whole count of seconds.
fn is_whole_seconds(interval: Duration) -> bool {
    !interval.is_zero() && interval.subsec_nanos() == 0
}

/// Returns an interval as a count of milliseconds.
///
/// The count is 1 or more, so a caller can divide by it.
fn millis_of(interval: Duration) -> Timestamp {
    Timestamp::try_from(interval.as_millis())
        .unwrap_or(Timestamp::MAX)
        .max(1)
}

/// Returns the first whole multiple of `step` that lies after `now`.
///
/// Both numbers count milliseconds, and `now` counts them after the Unix
/// epoch. A moment that is itself a whole multiple gives the next multiple.
fn next_on_the_grid(now: Timestamp, step: Timestamp) -> Timestamp {
    now.div_euclid(step).saturating_add(1).saturating_mul(step)
}

/// Returns the moment of the next refresh after a refresh of the interval, on
/// the steady clock.
///
/// The function adds one interval to `due`. When that moment is not later than
/// `now`, the wake was one interval late or more. The function then returns the
/// first moment of the same clock that lies after `now`.
fn next_due(due: Instant, now: Instant, interval: Duration) -> Instant {
    let next = due + interval;
    if next > now {
        return next;
    }
    let late = now.duration_since(due).as_nanos() / interval.as_nanos().max(1);
    let steps = u32::try_from(late + 1).unwrap_or(u32::MAX);
    due + interval.saturating_mul(steps)
}

/// Returns the state that a panel which the renderer drops keeps.
///
/// A panel that the renderer drops asks no data source. The panel therefore
/// holds the state that this function returns until the terminal grows again.
/// Two states would mislead a person over that time, and this function returns
/// the state that has no answer in their place.
///
/// The first is an answer of another window. `Kept::Nothing` says that the
/// window changed, and the answers of the set before describe the window
/// before. A chart that drew those frames against the new window would stop
/// before the right edge. A person reads that shape as a data source that
/// died.
///
/// The second is an error. A panel that the renderer drops reaches no data
/// source, so no later set of queries can clear such an error.
/// [`Snapshot::error_count`] would count it, and the status row would name a
/// fault that nobody can repair.
fn kept_state(kept: Kept, held: &PanelState) -> PanelState {
    match (kept, held) {
        (Kept::Nothing, _) | (Kept::Answers, PanelState::Error(_)) => PanelState::Loading,
        (Kept::Answers, other) => other.clone(),
    }
}

impl Drop for DashboardRuntime {
    /// Stops the background task.
    ///
    /// A program that holds a dashboard can drop it and make another one. This
    /// implementation makes sure that the first one leaks no task.
    fn drop(&mut self) {
        // The number rises before the abort, as it does in `start`. The task
        // that this method stops then writes nothing into the channel. A
        // receiver that a caller kept therefore reads no error of a set that
        // the runtime stopped.
        self.generation.fetch_add(1, Ordering::Relaxed);
        if let Some(task) = self.task.take() {
            task.abort();
        }
        if let Some(asked) = self.choices.take() {
            asked.task.abort();
        }
    }
}

/// The error that every panel holds when a set of queries ends with no answer.
///
/// A person reads this text in the panel. Each panel runs in a task of its own,
/// and a fault inside one of those tasks reaches that panel alone. This text
/// therefore names no data source. It reports the task that holds the whole set.
/// That task ends with no answer when the async runtime of the caller stops. It
/// also ends that way when the code that runs the set meets a fault.
const NO_ANSWER: &str = "The set of queries ended with no answer. The async runtime stopped, \
                         or the code that runs the set met a fault.";

/// Reports the end of one set of queries when the task of that set ends.
///
/// The task writes `false` into [`Snapshot::refreshing`] together with its
/// answer. A task that ends with no answer writes nothing, so this value writes
/// that `false` in its place. A fault inside the task of the set therefore
/// stops no later call to [`DashboardRuntime::tick`].
///
/// This value also gives the error [`NO_ANSWER`] to every panel that the set
/// asked about. A task that ends with no answer would otherwise change nothing
/// that a person can read. Every panel would keep `loading…` for ever when the
/// first set of queries ended that way. The status row would report no error
/// and no wait.
///
/// This value leaves a panel that the renderer drops as it is. No query of such
/// a panel ran, so [`NO_ANSWER`] would name a fault that it never met.
/// `Snapshot::error_count` would also count a panel that nobody draws. The
/// panel keeps the state that [`DashboardRuntime::start`] gave it. That state
/// is the answer that the panel held, or the state that has no answer when the
/// window changed.
///
/// A data source that panics no longer reaches this value. `run_all` runs each
/// panel in a task of its own, and it reads the end of a task that gives no
/// answer. The panel of that data source holds an error of its own, and the
/// task of the set still publishes a snapshot.
///
/// The value writes nothing while a newer set of queries runs, because the
/// generation number then differs. A task that the runtime stopped therefore
/// leaves the report of the new set as it is. [`DashboardRuntime::start`]
/// raises that number before it stops a task, so a task that the runtime
/// stopped reaches no line below.
struct ClearOnEnd {
    /// The channel that holds the snapshot.
    tx: watch::Sender<Arc<Snapshot>>,
    /// The generation of the set of queries that runs now.
    generation: Arc<AtomicU64>,
    /// The generation of the set of queries that this task runs.
    mine: u64,
    /// `true` for each panel that this set of queries asked about.
    ///
    /// The list holds one value for each panel of the dashboard, in the order
    /// of the dashboard.
    asked: Vec<bool>,
}

impl Drop for ClearOnEnd {
    fn drop(&mut self) {
        self.tx.send_if_modified(|held| {
            if self.generation.load(Ordering::Relaxed) != self.mine || !held.refreshing {
                return false;
            }
            let held = Arc::make_mut(held);
            held.refreshing = false;
            for (index, panel) in held.panels.iter_mut().enumerate() {
                if self.asked.get(index).copied().unwrap_or(false) {
                    *panel = PanelState::Error(NO_ANSWER.to_string());
                }
            }
            true
        });
    }
}

/// Publishes a snapshot, and reports whether the channel took it.
///
/// The number `mine` is the generation of the set of queries that made this
/// snapshot. The function drops the snapshot when that number differs from the
/// generation that runs now. An answer of an older set of queries therefore
/// never replaces a newer answer. It also never reports that a set of queries
/// which still runs has finished.
///
/// The function reads the number and writes the snapshot inside one call to
/// `send_if_modified`. That call holds the lock of the channel for both steps,
/// so no other publisher can come between them. The lock also orders the two
/// threads, and `Relaxed` is therefore enough for the atomic number.
///
/// A channel that holds no receiver takes the snapshot as any other channel
/// does. A runtime that dropped is not an error.
fn publish(
    tx: &watch::Sender<Arc<Snapshot>>,
    generation: &AtomicU64,
    mine: u64,
    mut snapshot: Snapshot,
) -> bool {
    tx.send_if_modified(|held| {
        if generation.load(Ordering::Relaxed) != mine {
            return false;
        }
        // The runtime owns the row panels that are collapsed, and it writes
        // each change into the channel at once. A collapse that only hides
        // panels starts no set of queries, so the set that runs does not stop.
        // Its answer must not carry the state from before that collapse.
        snapshot.collapsed = held.collapsed.clone();
        // The full screen follows the same rule. A change that only hides
        // panels starts no set of queries either.
        snapshot.full_screen = held.full_screen;
        *held = Arc::new(snapshot);
        true
    })
}

/// The question that the runtime asked about the choices of each variable.
///
/// The runtime asks one time, when it starts. It holds this value until
/// [`DashboardRuntime::tick`] takes the answer, and it stops the task when it
/// drops.
struct AskedForChoices {
    /// The channel that carries the answer.
    rx: oneshot::Receiver<Vec<(String, Choices)>>,
    /// The task that asks each data source.
    task: JoinHandle<()>,
}

/// Starts the task that asks for the choices of each variable.
///
/// The function returns `None` for a dashboard in which no variable states a
/// query. The runtime then reads no channel, and it starts no task.
///
/// The runtime asks one time, when it starts. A dashboard that must ask again
/// stops and starts. The choices of a variable change rarely, and a question
/// on each refresh would reach the data source as often as the panels do.
fn ask_for_choices(
    dashboard: &Dashboard,
    sources: &Registry,
    handle: &Handle,
) -> Option<AskedForChoices> {
    let asks: Vec<(String, Query)> = dashboard
        .variables
        .iter()
        .filter_map(|var| var.query.clone().map(|query| (var.name.clone(), query)))
        .collect();
    if asks.is_empty() {
        return None;
    }
    let (tx, rx) = oneshot::channel();
    let sources = sources.clone();
    let task = handle.spawn(async move {
        // The runtime drops the receiver when a person drops the dashboard.
        // The answer then has no reader, and that is not an error.
        let _ = tx.send(load_choices(&sources, asks).await);
    });
    Some(AskedForChoices { rx, task })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::PanelState;

    /// Returns a snapshot whose one panel holds a text as its error.
    ///
    /// A test reads that text back, and it then knows which snapshot the
    /// channel holds.
    fn with_error(text: &str) -> Snapshot {
        let mut snapshot = Snapshot::loading(1, TimeRange::default());
        snapshot.panels[0] = PanelState::Error(text.to_string());
        snapshot
    }

    /// The decision of [`publish`] has no test outside this crate. A task
    /// that lost the race passes its last await point and then publishes. A
    /// test in `tests/` cannot make that happen at a chosen moment, so this
    /// test drives the decision itself.
    ///
    /// This test writes the generation number that it reads. The test
    /// `each_set_of_queries_takes_a_new_number` covers the other half of the
    /// guard, which is the number that the runtime itself writes.
    #[test]
    fn an_answer_of_an_older_set_of_queries_never_replaces_a_newer_answer() {
        let start = Arc::new(Snapshot::loading(1, TimeRange::default()));
        let (tx, _rx) = watch::channel(start);
        let generation = AtomicU64::new(2);

        assert!(
            publish(&tx, &generation, 2, with_error("the new answer")),
            "The runtime must publish the answer of the set of queries that runs now."
        );
        assert!(
            !publish(&tx, &generation, 1, with_error("the old answer")),
            "The runtime must drop the answer of an older set of queries."
        );
        assert_eq!(
            tx.borrow().panel(0).error(),
            Some("the new answer"),
            "The channel must still hold the newer answer."
        );
    }

    #[test]
    fn an_answer_of_an_older_set_never_reports_the_end_of_a_newer_set() {
        let mut waits = Snapshot::loading(1, TimeRange::default());
        waits.refreshing = true;
        let (tx, _rx) = watch::channel(Arc::new(waits));
        let generation = AtomicU64::new(5);

        assert!(
            !publish(&tx, &generation, 4, with_error("the old answer")),
            "The runtime must drop the answer of an older set of queries."
        );
        assert!(
            tx.borrow().is_refreshing(),
            "An older answer must not report that the newer set of queries has finished."
        );
    }

    /// The dashboard of the test below. It holds one panel and no target.
    const ONE_PANEL: &str = r#"
title = "test"
[[panel]]
title = "first"
kind = "timeseries"
grid = { x = 0, y = 0, w = 12, h = 8 }
"#;

    /// `kept_state` must take an error from a panel that the renderer drops.
    ///
    /// Two paths write that state. A set of queries writes it through
    /// `panel_jobs`, and a tick that takes an area writes it through
    /// `clear_the_error_of_each_panel_that_the_area_drops`. This test holds the
    /// rule itself, so it holds both paths to the same words.
    #[test]
    fn kept_state_takes_an_error_from_a_panel_that_the_renderer_drops() {
        let error = PanelState::Error("the machine did not answer".to_string());
        assert!(
            kept_state(Kept::Answers, &error).is_loading(),
            "A panel that holds an error must lose it."
        );
        assert!(
            matches!(
                kept_state(Kept::Answers, &PanelState::Ready(Arc::new(Vec::new()))),
                PanelState::Ready(_)
            ),
            "A panel that holds an answer must keep it."
        );
        assert!(
            kept_state(Kept::Nothing, &PanelState::Ready(Arc::new(Vec::new()))).is_loading(),
            "A new window must take the answer of every panel."
        );
    }

    /// `take_area` must leave the wait of an area open.
    ///
    /// `tick` calls `take_area` for an area that costs no set of queries. A
    /// caller that moves between such an area and an area that costs one would
    /// otherwise lose the wait on every second frame. The area that costs a set
    /// of queries would then reach a data source after two of the longest
    /// holds, and not after one.
    #[tokio::test]
    async fn taking_an_area_leaves_the_wait_of_that_area_open() {
        let dashboard = Dashboard::from_toml(ONE_PANEL).expect("The dashboard must be correct.");
        let mut runtime = DashboardRuntime::new(dashboard, Registry::new(), Handle::current())
            .expect("The runtime must start.");
        let opened = Instant::now();
        runtime.area = Some(Size::new(100, 40));
        runtime.pending_area = Some(Size::new(100, 41));
        runtime.area_wait_since = Some(opened);

        runtime.take_area();
        assert_eq!(
            runtime.area,
            Some(Size::new(100, 41)),
            "The area that waited must reach the field of the area in use."
        );
        assert_eq!(
            runtime.pending_area, None,
            "No area may wait after the runtime took the area that waited."
        );
        assert_eq!(
            runtime.area_wait_since,
            Some(opened),
            "The wait of that area must stay open."
        );
    }

    /// A set of queries that runs holds `area_is_due`, so an area can wait
    /// while the area of the caller stands still.
    /// `end_the_wait_of_a_settled_area` must keep the wait of that area.
    ///
    /// A runtime that ended it would measure the longest hold from a later
    /// moment. The area that waits would then reach a data source up to one
    /// longest hold after the moment that `AREA_MAX_HOLD` states.
    #[tokio::test]
    async fn the_wait_of_an_area_that_still_waits_does_not_end() {
        let dashboard = Dashboard::from_toml(ONE_PANEL).expect("The dashboard must be correct.");
        let mut runtime = DashboardRuntime::new(dashboard, Registry::new(), Handle::current())
            .expect("The runtime must start.");
        // The area of the caller stands still, and an area waits.
        let opened = Instant::now() - AREA_QUIET_TIME * 2;
        runtime.area = Some(Size::new(100, 40));
        runtime.pending_area = Some(Size::new(120, 40));
        runtime.area_changed_at = opened;
        runtime.area_wait_since = Some(opened);

        runtime.end_the_wait_of_a_settled_area();
        assert_eq!(
            runtime.area_wait_since,
            Some(opened),
            "The wait of an area that still waits must not end."
        );

        // The runtime takes that area, so no area waits.
        runtime.pending_area = None;
        runtime.end_the_wait_of_a_settled_area();
        assert!(
            runtime.area_wait_since.is_none(),
            "The wait must end when no area waits and the area of the caller \
             stands still."
        );
    }

    /// The runtime must give each set of queries a new number. The two tests
    /// above give [`publish`] a number of their own, so neither of them reads
    /// the number that the runtime writes.
    #[tokio::test]
    async fn each_set_of_queries_takes_a_new_number() {
        let dashboard = Dashboard::from_toml(ONE_PANEL).expect("The dashboard must be correct.");
        let mut runtime = DashboardRuntime::new(dashboard, Registry::new(), Handle::current())
            .expect("The runtime must start.");
        let first = runtime.generation.load(Ordering::Relaxed);
        runtime.refresh();
        let second = runtime.generation.load(Ordering::Relaxed);
        assert!(
            second > first,
            "A new set of queries must take a new number. Before: {first}. After: {second}."
        );
    }

    /// A task that ends with no answer must report the end of its own set of
    /// queries. The runtime otherwise waits for a set that no longer runs.
    #[test]
    fn the_end_of_a_task_reports_the_end_of_its_own_set_of_queries() {
        let start = Arc::new(Snapshot::loading(1, TimeRange::default()));
        let (tx, _rx) = watch::channel(start);
        let generation = Arc::new(AtomicU64::new(1));
        tx.send_modify(|held| Arc::make_mut(held).refreshing = true);

        drop(ClearOnEnd {
            tx: tx.clone(),
            generation: generation.clone(),
            mine: 1,
            asked: vec![true],
        });
        assert!(
            !tx.borrow().is_refreshing(),
            "The end of the task must report the end of the set of queries."
        );

        tx.send_modify(|held| Arc::make_mut(held).refreshing = true);
        generation.store(2, Ordering::Relaxed);
        drop(ClearOnEnd {
            tx: tx.clone(),
            generation,
            mine: 1,
            asked: vec![true],
        });
        assert!(
            tx.borrow().is_refreshing(),
            "The end of an older task must not report the end of a newer set."
        );
    }

    /// A task that ends with no answer gives an error to each panel that its
    /// set of queries asked about. A panel that the renderer drops met no
    /// fault, because no query of that panel ran. The value must therefore
    /// leave such a panel as it is, and `Snapshot::error_count` must count it
    /// as no error.
    #[test]
    fn the_end_of_a_task_gives_no_error_to_a_panel_that_the_renderer_drops() {
        let start = Arc::new(Snapshot::loading(2, TimeRange::default()));
        let (tx, _rx) = watch::channel(start);
        let generation = Arc::new(AtomicU64::new(1));
        // The second panel holds an answer. A panel that the renderer drops
        // holds such a state after a refresh of the same window.
        tx.send_modify(|held| {
            let held = Arc::make_mut(held);
            held.refreshing = true;
            held.panels[1] = PanelState::Ready(Arc::new(Vec::new()));
        });

        drop(ClearOnEnd {
            tx: tx.clone(),
            generation,
            mine: 1,
            asked: vec![true, false],
        });
        let held = tx.borrow();
        assert_eq!(
            held.panel(0).error(),
            Some(NO_ANSWER),
            "The panel that the set asked about must hold the error."
        );
        assert!(
            matches!(held.panel(1), PanelState::Ready(_)),
            "The panel that the renderer drops must keep its answer. {:?}",
            held.panel(1)
        );
        assert_eq!(
            held.error_count(),
            1,
            "The status row must report one error, and not two."
        );
    }

    /// Returns a runtime with the interval of one second, whose set of queries
    /// has ended. The next refresh of that runtime is due one second after
    /// `base` on the steady clock.
    ///
    /// The program gives the steady clock to an interval that is not a whole
    /// count of seconds. This function gives it to an interval of one second,
    /// so the numbers of each test of ADR 0114 stay round. The steady clock
    /// holds the same rules for each interval.
    async fn runtime_of_one_second(base: Instant) -> DashboardRuntime {
        let mut dashboard =
            Dashboard::from_toml(ONE_PANEL).expect("The dashboard must be correct.");
        dashboard.refresh = Some("1s".into());
        let mut runtime = DashboardRuntime::new(dashboard, Registry::new(), Handle::current())
            .expect("The runtime must start.");
        runtime.due = Due::Steady(base + Duration::from_secs(1));
        settle(&runtime).await;
        runtime
    }

    /// Returns the moment `steady` of the steady clock, with a wall clock
    /// that stands still. A steady clock must ignore the wall clock.
    fn steady(steady: Instant) -> Moment {
        Moment {
            steady,
            wall: MINUTE,
        }
    }

    /// Waits until the set of queries of `runtime` ends.
    async fn settle(runtime: &DashboardRuntime) {
        for _ in 0..2_000 {
            if !runtime.is_refreshing() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        panic!("The set of queries must end.");
    }

    /// The runtime holds the refreshes to a fixed clock.
    ///
    /// The first wake here comes 45 milliseconds after the start. The wakes
    /// then come each 105 milliseconds. A loop that waits 100 milliseconds and
    /// draws comes a little late in the same way. A clock that restarts at
    /// each wake takes 1.05 seconds for each refresh, so the wakes of 60.5
    /// seconds start 57 refreshes. The fixed clock starts 60.
    #[tokio::test]
    async fn sixty_refreshes_of_one_second_take_sixty_seconds_when_each_wake_is_late() {
        let base = Instant::now();
        let mut runtime = runtime_of_one_second(base).await;
        let mut refreshes = 0;
        let mut last_refresh_at = Duration::ZERO;
        for wake in 0..=576_u64 {
            let at = Duration::from_millis(45 + wake * 105);
            if runtime.tick_at(steady(base + at)) {
                refreshes += 1;
                last_refresh_at = at;
                settle(&runtime).await;
            }
        }
        assert_eq!(
            refreshes, 60,
            "The wakes of 60.5 seconds must start 60 refreshes."
        );
        assert!(
            last_refresh_at < Duration::from_millis(60_105),
            "The sixtieth refresh must start less than one wake after 60 seconds."
        );
    }

    /// A wake that comes 80 milliseconds late moves no later due moment.
    #[tokio::test]
    async fn the_due_moments_do_not_move_when_one_wake_is_late() {
        let base = Instant::now();
        let mut runtime = runtime_of_one_second(base).await;
        assert!(
            runtime.tick_at(steady(base + Duration::from_millis(1_080))),
            "The refresh is due at 1 second."
        );
        assert_eq!(
            runtime.due,
            Due::Steady(base + Duration::from_secs(2)),
            "The next refresh must stay due at 2 seconds."
        );
        settle(&runtime).await;
        assert!(
            !runtime.tick_at(steady(base + Duration::from_millis(1_999))),
            "A wake before the due moment must start nothing."
        );
        assert!(
            runtime.tick_at(steady(base + Duration::from_millis(2_000))),
            "A wake at the due moment must start the refresh."
        );
    }

    /// A wake that comes 3.5 intervals late starts one refresh.
    #[tokio::test]
    async fn a_wake_that_comes_three_and_a_half_intervals_late_starts_one_refresh() {
        let base = Instant::now();
        let mut runtime = runtime_of_one_second(base).await;
        let before = runtime.generation.load(Ordering::Relaxed);
        assert!(
            runtime.tick_at(steady(base + Duration::from_millis(4_500))),
            "The refresh is late, and it must start."
        );
        assert_eq!(
            runtime.generation.load(Ordering::Relaxed),
            before + 1,
            "The wake must start one set of queries, and not one for each missed interval."
        );
        assert_eq!(
            runtime.due,
            Due::Steady(base + Duration::from_secs(5)),
            "The next refresh must come at the next moment of the fixed clock."
        );
        settle(&runtime).await;
        assert!(
            !runtime.tick_at(steady(base + Duration::from_millis(4_999))),
            "No second refresh is due before 5 seconds."
        );
        assert!(
            runtime.tick_at(steady(base + Duration::from_millis(5_000))),
            "The refresh at 5 seconds must start."
        );
    }

    /// A wake exactly one interval late still keeps the fixed clock.
    #[tokio::test]
    async fn a_wake_exactly_one_interval_late_gives_the_next_moment_of_the_clock() {
        let base = Instant::now();
        let mut runtime = runtime_of_one_second(base).await;
        assert!(runtime.tick_at(steady(base + Duration::from_millis(2_000))));
        assert_eq!(
            runtime.due,
            Due::Steady(base + Duration::from_secs(3)),
            "The next moment must lie after the wake."
        );
    }

    /// The time until the next refresh falls from the interval to zero.
    #[tokio::test]
    async fn the_time_until_the_next_refresh_falls_from_the_interval_to_zero() {
        let base = Instant::now();
        let runtime = runtime_of_one_second(base).await;
        let until = |millis: u64| {
            runtime.time_until_refresh_at(steady(base + Duration::from_millis(millis)))
        };
        assert_eq!(until(0), Some(Duration::from_secs(1)));
        assert_eq!(until(400), Some(Duration::from_millis(600)));
        assert_eq!(until(999), Some(Duration::from_millis(1)));
        assert_eq!(until(1_000), Some(Duration::ZERO));
        assert_eq!(
            until(2_500),
            Some(Duration::ZERO),
            "A late refresh gives zero, and never a time that wraps."
        );
    }

    /// A dashboard with no interval gives no time.
    #[tokio::test]
    async fn a_dashboard_with_no_interval_gives_no_time_until_a_refresh() {
        let dashboard = Dashboard::from_toml(ONE_PANEL).expect("The dashboard must be correct.");
        let mut runtime = DashboardRuntime::new(dashboard, Registry::new(), Handle::current())
            .expect("The runtime must start.");
        settle(&runtime).await;
        assert_eq!(runtime.time_until_refresh(), None);
        assert!(
            !runtime.tick_at(steady(Instant::now() + Duration::from_secs(3_600))),
            "A dashboard with no interval starts no refresh by itself."
        );
    }

    /// A set of queries that still runs blocks the refresh, so the time is
    /// `None`. A zero there would make a loop that waits for this time spin.
    #[tokio::test]
    async fn the_time_until_a_refresh_is_none_while_a_set_of_queries_runs() {
        let base = Instant::now();
        let mut runtime = runtime_of_one_second(base).await;
        runtime
            .tx
            .send_modify(|held| Arc::make_mut(held).refreshing = true);
        assert_eq!(
            runtime.time_until_refresh_at(steady(base + Duration::from_secs(5))),
            None
        );
        assert!(
            !runtime.tick_at(steady(base + Duration::from_secs(5))),
            "A tick starts nothing while a set runs."
        );
    }

    /// A refresh that the interval did not start sets the clock again from its
    /// own start. This is the rule that the runtime held before the fixed
    /// clock, and it must hold for each such refresh.
    #[tokio::test]
    async fn a_refresh_that_the_interval_did_not_start_sets_the_clock_from_its_own_start() {
        let base = Instant::now();
        let mut runtime = runtime_of_one_second(base).await;
        let far = Due::Steady(base + Duration::from_secs(500));
        runtime.due = far;
        runtime.refresh();
        assert_eq!(
            runtime.due,
            Due::Steady(runtime.last_refresh + Duration::from_secs(1)),
            "The key for a refresh must set the next moment one interval after its start."
        );
        settle(&runtime).await;
        runtime.due = far;
        runtime.set_time_range(TimeRange::default());
        assert_eq!(
            runtime.due,
            Due::Steady(runtime.last_refresh + Duration::from_secs(1)),
            "A new time range must set the next moment one interval after its start."
        );
    }

    /// The function `next_due` keeps the clock for each lateness.
    #[test]
    fn next_due_keeps_the_fixed_clock() {
        let base = Instant::now();
        let second = Duration::from_secs(1);
        let ms = Duration::from_millis;
        assert_eq!(next_due(base, base + ms(45), second), base + second);
        assert_eq!(next_due(base, base + ms(999), second), base + second);
        assert_eq!(next_due(base, base + ms(1_000), second), base + 2 * second);
        assert_eq!(next_due(base, base + ms(3_500), second), base + 4 * second);
    }

    /// A moment of the wall clock that is a whole minute, in milliseconds
    /// after the Unix epoch. The number is made up. It is a whole multiple of
    /// each interval that these tests use.
    const MINUTE: Timestamp = 1_800_000_000_000;

    /// One hour, in milliseconds.
    const HOUR: Timestamp = 3_600_000;

    /// Returns the moment that lies `millis` after [`MINUTE`] on the wall
    /// clock, and `millis` after `base` on the steady clock.
    fn at(base: Instant, millis: u64) -> Moment {
        Moment {
            steady: base + Duration::from_millis(millis),
            wall: MINUTE + Timestamp::try_from(millis).expect("The number must fit."),
        }
    }

    /// Returns the same moment of the steady clock, with a wall clock that a
    /// person moved by `jump` milliseconds.
    fn moved(moment: Moment, jump: Timestamp) -> Moment {
        Moment {
            wall: moment.wall + jump,
            ..moment
        }
    }

    /// Returns a runtime with the refresh interval `refresh` that starts at
    /// the moment `now`, and whose first set of queries has ended.
    async fn runtime_at(refresh: &str, now: Moment) -> DashboardRuntime {
        let mut dashboard =
            Dashboard::from_toml(ONE_PANEL).expect("The dashboard must be correct.");
        dashboard.refresh = Some(refresh.into());
        let runtime = DashboardRuntime::new_at(dashboard, Registry::new(), Handle::current(), now)
            .expect("The runtime must start.");
        settle(&runtime).await;
        runtime
    }

    /// Returns the number of the sets of queries that `runtime` has started.
    fn sets_of(runtime: &DashboardRuntime) -> u64 {
        runtime.generation.load(Ordering::Relaxed)
    }

    /// Drives `runtime` as the loop of a program does, for the next `count`
    /// refreshes. The function returns the moment of the wall clock at which
    /// each one started.
    ///
    /// Each wake waits for the time that `time_until_refresh_at` gives, and no
    /// longer than 100 milliseconds. The wall clock lies `jump` milliseconds
    /// away from the moments that [`at`] gives. The function stops after
    /// `count` refreshes, or when the steady clock passes `end` milliseconds.
    async fn refreshes_of_a_loop(
        runtime: &mut DashboardRuntime,
        base: Instant,
        start: u64,
        end: u64,
        jump: Timestamp,
        count: usize,
    ) -> Vec<Timestamp> {
        let mut started = Vec::new();
        let mut millis = start;
        while millis <= end && started.len() < count {
            let now = moved(at(base, millis), jump);
            if runtime.tick_at(now) {
                started.push(now.wall);
                settle(runtime).await;
            }
            let wait = runtime
                .time_until_refresh_at(now)
                .map_or(100, |until| until.as_millis().min(100));
            millis += u64::try_from(wait).expect("The wait must fit.").max(1);
        }
        started
    }

    /// The first set of queries runs when the runtime starts. The next one is
    /// due at the first whole second after that start.
    #[tokio::test]
    async fn the_first_set_of_queries_runs_at_once_and_the_next_one_is_due_at_the_whole_second() {
        let base = Instant::now();
        let mut dashboard =
            Dashboard::from_toml(ONE_PANEL).expect("The dashboard must be correct.");
        dashboard.refresh = Some("1s".into());
        let mut runtime =
            DashboardRuntime::new_at(dashboard, Registry::new(), Handle::current(), at(base, 250))
                .expect("The runtime must start.");
        assert_eq!(
            sets_of(&runtime),
            1,
            "The start of the runtime must start the first set of queries."
        );
        settle(&runtime).await;
        assert_eq!(
            runtime.time_until_refresh_at(at(base, 250)),
            Some(Duration::from_millis(750)),
            "The next refresh must be due at the whole second, and not one interval after the start."
        );
        assert!(
            !runtime.tick_at(at(base, 999)),
            "A wake before the whole second must start nothing."
        );
        assert!(
            runtime.tick_at(at(base, 1_000)),
            "A wake at the whole second must start the refresh."
        );
        assert_eq!(
            sets_of(&runtime),
            2,
            "The tick must start one set of queries."
        );
    }

    /// A refresh of a whole count of seconds starts at each moment of the wall
    /// clock that is a whole multiple of the interval. The runtime of each
    /// case starts 1,250 milliseconds after a whole minute.
    #[tokio::test]
    async fn a_refresh_of_a_whole_count_of_seconds_starts_at_each_whole_multiple_of_the_interval() {
        for (refresh, step) in [
            ("1s", 1_000),
            ("2s", 2_000),
            ("5s", 5_000),
            ("60s", 60_000),
            ("1m", 60_000),
        ] {
            let base = Instant::now();
            let mut runtime = runtime_at(refresh, at(base, 1_250)).await;
            let before = sets_of(&runtime);
            let started = refreshes_of_a_loop(&mut runtime, base, 1_250, 400_000, 0, 4).await;
            let first = if step == 1_000 { 2_000 } else { step };
            let expected: Vec<Timestamp> = (0..4).map(|n| MINUTE + first + n * step).collect();
            assert_eq!(
                started, expected,
                "The interval {refresh} must start each refresh at a whole multiple of {step} milliseconds."
            );
            assert_eq!(
                sets_of(&runtime),
                before + 4,
                "Each refresh of the interval {refresh} must start one set of queries."
            );
        }
    }

    /// An interval that is not a whole count of seconds keeps the steady clock
    /// of ADR 0114. The first refresh is due one interval after the start of
    /// the first set of queries, and the wall clock moves nothing.
    #[tokio::test]
    async fn an_interval_that_is_not_a_whole_count_of_seconds_keeps_the_steady_clock() {
        for (refresh, millis) in [("500ms", 500), ("1500ms", 1_500)] {
            let base = Instant::now();
            let mut runtime = runtime_at(refresh, at(base, 250)).await;
            let interval = Duration::from_millis(millis);
            let first = runtime.last_refresh + interval;
            assert_eq!(
                runtime.due,
                Due::Steady(first),
                "The interval {refresh} must be due one interval after the start of the first set."
            );
            let before = Moment {
                steady: first - Duration::from_millis(1),
                wall: MINUTE + HOUR,
            };
            assert!(
                !runtime.tick_at(before),
                "A wall clock that moved forward must start no refresh of the interval {refresh}."
            );
            let due = Moment {
                steady: first,
                wall: MINUTE - HOUR,
            };
            assert_eq!(
                runtime.time_until_refresh_at(due),
                Some(Duration::ZERO),
                "A wall clock that moved back must not delay a refresh of the interval {refresh}."
            );
            assert!(
                runtime.tick_at(due),
                "The refresh of the interval {refresh} must start at its moment of the steady clock."
            );
            assert_eq!(
                runtime.due,
                Due::Steady(first + interval),
                "The next refresh of the interval {refresh} must stay on the steady clock."
            );
        }
    }

    /// A wake that comes 80 milliseconds late starts the refresh, and the next
    /// refresh stays due at the next whole second.
    #[tokio::test]
    async fn a_late_wake_does_not_move_the_whole_second_of_the_next_refresh() {
        let base = Instant::now();
        let mut runtime = runtime_at("1s", at(base, 250)).await;
        assert!(
            runtime.tick_at(at(base, 1_080)),
            "The refresh was due at 1 second, so the late wake must start it."
        );
        settle(&runtime).await;
        assert_eq!(
            runtime.time_until_refresh_at(at(base, 1_080)),
            Some(Duration::from_millis(920)),
            "The next refresh must stay due at 2 seconds."
        );
        assert!(
            !runtime.tick_at(at(base, 1_999)),
            "A wake before the whole second must start nothing."
        );
        assert!(
            runtime.tick_at(at(base, 2_000)),
            "A wake at the whole second must start the refresh."
        );
    }

    /// A wake that comes more than one interval late starts one refresh. The
    /// next one is due at the first moment of the grid after that wake.
    #[tokio::test]
    async fn a_wake_that_comes_some_intervals_late_starts_one_refresh_and_keeps_the_grid() {
        let base = Instant::now();
        let mut runtime = runtime_at("1s", at(base, 250)).await;
        let before = sets_of(&runtime);
        assert!(
            runtime.tick_at(at(base, 4_500)),
            "The refresh is 3.5 intervals late, and it must start."
        );
        assert_eq!(
            sets_of(&runtime),
            before + 1,
            "The wake must start one set of queries, and not one for each missed interval."
        );
        settle(&runtime).await;
        assert!(
            !runtime.tick_at(at(base, 4_999)),
            "No second refresh is due before 5 seconds."
        );
        assert!(
            runtime.tick_at(at(base, 5_000)),
            "The refresh at 5 seconds must start."
        );

        let mut slow = runtime_at("5s", at(base, 250)).await;
        assert!(
            slow.tick_at(at(base, 7_300)),
            "The refresh was due at 5 seconds, so the wake at 7.3 seconds must start it."
        );
        settle(&slow).await;
        assert_eq!(
            slow.time_until_refresh_at(at(base, 7_300)),
            Some(Duration::from_millis(2_700)),
            "The next refresh of 5 seconds must be due at 10 seconds."
        );
    }

    /// A wake exactly one interval late gives the moment after that wake.
    #[tokio::test]
    async fn a_wake_exactly_one_interval_late_gives_the_whole_second_after_the_wake() {
        let base = Instant::now();
        let mut runtime = runtime_at("1s", at(base, 250)).await;
        assert!(runtime.tick_at(at(base, 2_000)));
        assert_eq!(
            runtime.due,
            Due::Wall(MINUTE + 3_000),
            "The next moment must lie after the wake."
        );
    }

    /// The time until a refresh on the wall clock falls to zero at the whole
    /// second.
    #[tokio::test]
    async fn the_time_until_a_refresh_falls_to_zero_at_the_whole_second() {
        let base = Instant::now();
        let runtime = runtime_at("1s", at(base, 250)).await;
        let until = |millis: u64| runtime.time_until_refresh_at(at(base, millis));
        assert_eq!(until(250), Some(Duration::from_millis(750)));
        assert_eq!(until(999), Some(Duration::from_millis(1)));
        assert_eq!(until(1_000), Some(Duration::ZERO));
        assert_eq!(
            until(2_500),
            Some(Duration::ZERO),
            "A late refresh gives zero, and never a time that wraps."
        );
    }

    /// A person moves the wall clock one hour forward. The runtime starts one
    /// refresh for that jump. It then starts one refresh for each whole second
    /// of the new time, and it starts no burst.
    #[tokio::test]
    async fn a_wall_clock_that_jumps_forward_starts_one_refresh_and_no_burst() {
        let base = Instant::now();
        let mut runtime = runtime_at("1s", at(base, 250)).await;
        let before = sets_of(&runtime);
        let jumped = moved(at(base, 350), HOUR);
        assert!(
            runtime.tick_at(jumped),
            "The due moment lies behind the new time, so one refresh must start."
        );
        settle(&runtime).await;
        assert!(
            !runtime.tick_at(jumped),
            "A second tick at the same moment must start nothing."
        );
        assert_eq!(
            runtime.time_until_refresh_at(jumped),
            Some(Duration::from_millis(650)),
            "The next refresh must be due at the next whole second of the new time."
        );
        let started = refreshes_of_a_loop(&mut runtime, base, 350, 3_349, HOUR, 100).await;
        assert_eq!(
            started,
            vec![
                MINUTE + HOUR + 1_000,
                MINUTE + HOUR + 2_000,
                MINUTE + HOUR + 3_000
            ],
            "The three seconds after the jump must hold three refreshes."
        );
        assert_eq!(
            sets_of(&runtime),
            before + 4,
            "The jump of one hour must cost one set of queries, and not 3,600."
        );
    }

    /// A person moves the wall clock one hour back. The runtime starts no
    /// refresh for that jump. The next refresh is due at the first whole
    /// multiple of the interval after the new time. The runtime therefore
    /// waits no longer than one interval.
    #[tokio::test]
    async fn a_wall_clock_that_jumps_back_delays_the_next_refresh_by_no_more_than_one_interval() {
        for (refresh, step) in [("1s", 1_000_u64), ("60s", 60_000)] {
            let base = Instant::now();
            let mut runtime = runtime_at(refresh, at(base, 250)).await;
            let before = sets_of(&runtime);
            let jumped = moved(at(base, 350), -HOUR);
            assert!(
                !runtime.tick_at(jumped),
                "A wall clock that moved back must start no refresh of the interval {refresh}."
            );
            assert_eq!(
                runtime.time_until_refresh_at(jumped),
                Some(Duration::from_millis(step - 350)),
                "The interval {refresh} must wait for the first moment of the grid after the new time."
            );
            assert!(
                !runtime.tick_at(moved(at(base, step - 1), -HOUR)),
                "A wake before that moment must start nothing."
            );
            assert!(
                runtime.tick_at(moved(at(base, step), -HOUR)),
                "A wake at that moment must start the refresh of the interval {refresh}."
            );
            assert_eq!(sets_of(&runtime), before + 1);
            assert_eq!(
                runtime.due,
                Due::Wall(
                    MINUTE - HOUR + 2 * Timestamp::try_from(step).expect("The step must fit.")
                ),
                "The next refresh must follow the grid of the new time."
            );
        }
    }

    /// The time until a refresh on the wall clock is never longer than one
    /// interval. The test reads many due moments and many moments of the wall
    /// clock.
    #[test]
    fn the_time_until_a_refresh_on_the_wall_clock_is_never_longer_than_one_interval() {
        let base = Instant::now();
        for step in [1_000, 2_000, 5_000, 60_000] {
            let interval = Duration::from_millis(u64::try_from(step).expect("The step must fit."));
            for due in [MINUTE - HOUR, MINUTE, MINUTE + step, MINUTE + HOUR] {
                for offset in [-HOUR, -step - 1, -step, -1, 0, 1, step - 1, step, HOUR] {
                    let now = Moment {
                        steady: base,
                        wall: MINUTE + offset,
                    };
                    let until = Due::Wall(due).until(now, interval);
                    assert!(
                        until <= interval,
                        "The due moment {due} at the time {} gives a wait of {until:?}, which is \
                         longer than {interval:?}.",
                        now.wall
                    );
                }
            }
        }
    }

    /// The key for a refresh and a new time range each start a set of queries
    /// at once. The whole second of the next refresh does not move. The test
    /// `a_new_value_of_a_variable_does_not_move_the_whole_second` holds the
    /// same rule for a variable.
    #[tokio::test]
    async fn a_set_of_queries_that_the_interval_did_not_start_does_not_move_the_whole_second() {
        let base = Instant::now();
        let mut runtime = runtime_at("1s", at(base, 250)).await;
        let before = sets_of(&runtime);
        runtime.refresh();
        assert_eq!(
            sets_of(&runtime),
            before + 1,
            "The key for a refresh must start a set of queries at once."
        );
        assert_eq!(
            runtime.due,
            Due::Wall(MINUTE + 1_000),
            "The key for a refresh must not move the due moment."
        );
        settle(&runtime).await;
        assert_eq!(
            runtime.time_until_refresh_at(at(base, 400)),
            Some(Duration::from_millis(600)),
            "The next refresh must stay due at the whole second."
        );
        runtime.set_time_range(TimeRange::default());
        assert_eq!(
            sets_of(&runtime),
            before + 2,
            "A new time range must start a set of queries at once."
        );
        assert_eq!(
            runtime.due,
            Due::Wall(MINUTE + 1_000),
            "A new time range must not move the due moment."
        );
        settle(&runtime).await;
        assert!(
            !runtime.tick_at(at(base, 999)),
            "A wake before the whole second must start nothing."
        );
        assert!(
            runtime.tick_at(at(base, 1_000)),
            "The refresh of the interval must still start at the whole second."
        );
    }

    /// The dashboard of the test below. It holds one variable with two
    /// choices, and one panel with no target.
    const ONE_VARIABLE: &str = r#"
title = "test"
refresh = "1s"

[[variable]]
name = "job"
options = ["web", "db"]
current = "web"

[[panel]]
title = "first"
kind = "timeseries"
grid = { x = 0, y = 0, w = 12, h = 8 }
"#;

    /// A new value of a variable starts a set of queries at once. The whole
    /// second of the next refresh does not move. The key of the test is the
    /// key that a person presses for the next choice.
    #[tokio::test]
    async fn a_new_value_of_a_variable_does_not_move_the_whole_second() {
        let base = Instant::now();
        let dashboard = Dashboard::from_toml(ONE_VARIABLE).expect("The dashboard must be correct.");
        let mut runtime =
            DashboardRuntime::new_at(dashboard, Registry::new(), Handle::current(), at(base, 250))
                .expect("The runtime must start.");
        settle(&runtime).await;
        let before = sets_of(&runtime);
        let asked = crate::variable_key(crate::Key::Char(']'), runtime.variables())
            .expect("The key must ask for a choice.");
        runtime.set_variables(asked);
        assert_eq!(
            sets_of(&runtime),
            before + 1,
            "A new value of a variable must start a set of queries at once."
        );
        assert_eq!(
            runtime.due,
            Due::Wall(MINUTE + 1_000),
            "A new value of a variable must not move the due moment."
        );
        settle(&runtime).await;
        assert!(
            !runtime.tick_at(at(base, 999)),
            "A wake before the whole second must start nothing."
        );
        assert!(
            runtime.tick_at(at(base, 1_000)),
            "The refresh of the interval must still start at the whole second."
        );
    }

    /// The interval selects the kind of the clock.
    #[test]
    fn an_interval_of_whole_seconds_takes_the_wall_clock_and_each_other_interval_takes_the_steady_clock()
     {
        let base = Instant::now();
        let now = at(base, 250);
        let first = |millis: u64| Due::first(Some(Duration::from_millis(millis)), now);
        assert_eq!(first(1_000), Due::Wall(MINUTE + 1_000));
        assert_eq!(first(2_000), Due::Wall(MINUTE + 2_000));
        assert_eq!(first(5_000), Due::Wall(MINUTE + 5_000));
        assert_eq!(first(60_000), Due::Wall(MINUTE + 60_000));
        assert_eq!(first(500), Due::Steady(now.steady));
        assert_eq!(first(1_500), Due::Steady(now.steady));
        assert_eq!(first(1), Due::Steady(now.steady));
        assert_eq!(Due::first(None, now), Due::Steady(now.steady));
        assert!(is_whole_seconds(Duration::from_secs(1)));
        assert!(is_whole_seconds(Duration::from_secs(60)));
        assert!(!is_whole_seconds(Duration::from_millis(1_500)));
        assert!(!is_whole_seconds(Duration::ZERO));
    }

    /// The function `next_on_the_grid` gives the first whole multiple after a
    /// moment, also for a moment before the Unix epoch.
    #[test]
    fn next_on_the_grid_gives_the_first_whole_multiple_after_a_moment() {
        assert_eq!(next_on_the_grid(0, 1_000), 1_000);
        assert_eq!(next_on_the_grid(1, 1_000), 1_000);
        assert_eq!(next_on_the_grid(999, 1_000), 1_000);
        assert_eq!(next_on_the_grid(1_000, 1_000), 2_000);
        assert_eq!(next_on_the_grid(MINUTE + 250, 5_000), MINUTE + 5_000);
        assert_eq!(next_on_the_grid(MINUTE, 60_000), MINUTE + 60_000);
        assert_eq!(next_on_the_grid(-1, 1_000), 0);
        assert_eq!(next_on_the_grid(-1_000, 1_000), 0);
        assert_eq!(next_on_the_grid(-1_001, 1_000), -1_000);
        // A moment at the limit of the number must give no panic.
        let _ = next_on_the_grid(Timestamp::MAX, 1_000);
        let _ = next_on_the_grid(Timestamp::MIN, 1_000);
    }

    /// Returns the runtime of a dashboard with two charts, one with each form
    /// of the step, and one gauge.
    fn two_forms_of_the_step() -> Vec<PanelJob> {
        let dashboard = Dashboard::from_toml(
            "title = \"t\"\n[source.one]\nkind = \"testdata\"\n\
             [[panel]]\ntitle = \"a\"\nkind = \"timeseries\"\nstep = \"round\"\n\
             grid = { x = 0, y = 0, w = 24, h = 8 }\n\
             [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n\
             [[panel]]\ntitle = \"b\"\nkind = \"timeseries\"\n\
             grid = { x = 0, y = 8, w = 24, h = 8 }\n\
             [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n\
             [[panel]]\ntitle = \"c\"\nkind = \"gauge\"\n\
             grid = { x = 0, y = 16, w = 24, h = 8 }\n\
             [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n",
        )
        .expect("The dashboard must be correct.");
        let runtime = tokio::runtime::Runtime::new().expect("The test needs a runtime.");
        let mut runtime =
            DashboardRuntime::new(dashboard, Registry::new(), runtime.handle().clone())
                .expect("The runtime must start.");
        runtime.set_panel_area(Size::new(100, 30));
        runtime.panel_jobs(Kept::Answers)
    }

    /// The plot of a panel of 100 cells lies inside the border, to the right of
    /// a label column of 2 to 12 cells and of the axis. It holds 85 to 95
    /// cells, which are 170 to 190 columns of dots with the braille marker.
    /// The first time label below the line holds 3 characters at least, so
    /// the column holds 2 cells at least (ADR 0161 in `docs/contributor/adr`).
    #[test]
    fn a_chart_with_a_round_step_asks_for_the_columns_of_its_plot() {
        let jobs = two_forms_of_the_step();
        let plot_dots = |job: &PanelJob| match job {
            PanelJob::Ask(queries) => queries.plot_dots,
            PanelJob::Skip(_) => panic!("The runtime must ask about this panel."),
        };
        assert_eq!(plot_dots(&jobs[0]), Some((170, 190)));
    }

    /// Returns the jobs of a dashboard of six charts.
    ///
    /// Five charts state a round step. The first has no form of the axes.
    /// Each other chart states one value of `axis`. The last of the five
    /// states the value `inside` and the place `none` of the time labels. The
    /// sixth chart states the exact step and the form `inside`.
    fn one_chart_for_each_form_of_the_axes() -> Vec<PanelJob> {
        let mut text = String::from("title = \"t\"\n[source.one]\nkind = \"testdata\"\n");
        for (i, line) in [
            "step = \"round\"",
            "step = \"round\"\naxis = \"full\"",
            "step = \"round\"\naxis = \"inside\"",
            "step = \"round\"\naxis = \"inside right\"",
            "step = \"round\"\naxis = \"inside\"\ntime_labels = \"none\"",
            "axis = \"inside\"",
        ]
        .into_iter()
        .enumerate()
        {
            text.push_str(&format!(
                "[[panel]]\ntitle = \"p{i}\"\nkind = \"timeseries\"\n{line}\n\
                 grid = {{ x = 0, y = {}, w = 24, h = 8 }}\n\
                 [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n",
                i * 8
            ));
        }
        let dashboard = Dashboard::from_toml(&text).expect("The dashboard must be correct.");
        let runtime = tokio::runtime::Runtime::new().expect("The test needs a runtime.");
        let mut runtime =
            DashboardRuntime::new(dashboard, Registry::new(), runtime.handle().clone())
                .expect("The runtime must start.");
        runtime.set_panel_area(Size::new(100, 60));
        runtime.panel_jobs(Kept::Answers)
    }

    /// The plot of a chart with an axis inside the plot of a panel of 100
    /// cells lies inside the border, so it holds 98 cells. That is 196 columns
    /// of dots with the braille marker. The chart of the form `full` keeps the
    /// range of its label column.
    #[test]
    fn a_chart_with_an_axis_inside_the_plot_asks_for_the_exact_count_of_the_columns() {
        let jobs = one_chart_for_each_form_of_the_axes();
        let plot_dots = |job: &PanelJob| match job {
            PanelJob::Ask(queries) => queries.plot_dots,
            PanelJob::Skip(_) => panic!("The runtime must ask about this panel."),
        };
        assert_eq!(plot_dots(&jobs[0]), Some((170, 190)), "no form");
        assert_eq!(plot_dots(&jobs[1]), Some((170, 190)), "full");
        for (job, form) in jobs[2..5]
            .iter()
            .zip(["inside", "inside right", "inside, no time axis"])
        {
            assert_eq!(plot_dots(job), Some((196, 196)), "{form}");
        }
        assert_eq!(plot_dots(&jobs[5]), None, "the exact step needs no count");
    }

    /// Returns the jobs of a dashboard of one chart for each line of `lines`.
    /// Each chart takes the whole width of a panel area of 100 cells.
    fn jobs_of_charts(lines: &[&str]) -> Vec<PanelJob> {
        let mut text = String::from("title = \"t\"\n[source.one]\nkind = \"testdata\"\n");
        for (i, line) in lines.iter().enumerate() {
            text.push_str(&format!(
                "[[panel]]\ntitle = \"p{i}\"\nkind = \"timeseries\"\n{line}\n\
                 grid = {{ x = 0, y = {}, w = 24, h = 8 }}\n\
                 [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n",
                i * 8
            ));
        }
        let dashboard = Dashboard::from_toml(&text).expect("The dashboard must be correct.");
        let runtime = tokio::runtime::Runtime::new().expect("The test needs a runtime.");
        let mut runtime =
            DashboardRuntime::new(dashboard, Registry::new(), runtime.handle().clone())
                .expect("The runtime must start.");
        runtime.set_panel_area(Size::new(100, 60));
        runtime.panel_jobs(Kept::Answers)
    }

    /// ADR 0161 in `docs/contributor/adr`: a chart with the time labels in the
    /// line counts no time label in its label column. The label `0` holds 1
    /// cell, so the plot of the form `full` holds 85 to 96 cells: 170 to 192
    /// columns of dots.
    #[test]
    fn a_chart_with_the_time_labels_in_the_line_asks_for_a_label_column_of_1_cell_or_more() {
        let jobs = jobs_of_charts(&[
            "step = \"round\"",
            "step = \"round\"\ntime_labels = \"in the line\"",
            "step = \"round\"\naxis = \"inside\"",
            "step = \"round\"\naxis = \"inside\"\ntime_labels = \"in the line\"",
        ]);
        let plot_dots = |job: &PanelJob| match job {
            PanelJob::Ask(queries) => queries.plot_dots,
            PanelJob::Skip(_) => panic!("The runtime must ask about this panel."),
        };
        assert_eq!(plot_dots(&jobs[0]), Some((170, 190)), "full, below");
        assert_eq!(plot_dots(&jobs[1]), Some((170, 192)), "full, in the line");
        assert_eq!(plot_dots(&jobs[2]), Some((196, 196)), "inside, below");
        assert_eq!(plot_dots(&jobs[3]), Some((196, 196)), "inside, in the line");
    }

    /// ADR 0161 in `docs/contributor/adr`: a panel that states `label_width`
    /// plans that width. The runtime reads it as the narrowest column, and as
    /// the widest column when it is wider than 12 cells. A chart with the time
    /// labels below the line still holds 2 cells at least.
    #[test]
    fn a_chart_that_states_a_label_width_asks_for_the_columns_of_each_width_that_it_can_take() {
        let jobs = jobs_of_charts(&[
            "step = \"round\"\nlabel_width = 20",
            "step = \"round\"\nlabel_width = 5\ntime_labels = \"in the line\"",
            "step = \"round\"\nlabel_width = 1",
        ]);
        let plot_dots = |job: &PanelJob| match job {
            PanelJob::Ask(queries) => queries.plot_dots,
            PanelJob::Skip(_) => panic!("The runtime must ask about this panel."),
        };
        assert_eq!(plot_dots(&jobs[0]), Some((154, 154)), "20 cells");
        assert_eq!(plot_dots(&jobs[1]), Some((170, 184)), "5 cells in the line");
        assert_eq!(
            plot_dots(&jobs[2]),
            Some((170, 190)),
            "1 cell below the line"
        );
    }

    /// A stack of `align = "column"` gives each chart of a column the widest
    /// width of the stack. The runtime therefore reads the widest
    /// `label_width` that the dashboard states as the widest column.
    #[test]
    fn a_chart_of_a_stack_asks_for_the_columns_of_the_widest_stated_width() {
        let text = "title = \"t\"\nalign = \"column\"\n[source.one]\nkind = \"testdata\"\n\
                    [[panel]]\ntitle = \"a\"\nkind = \"timeseries\"\nlabel_width = 20\n\
                    grid = { x = 0, y = 0, w = 24, h = 8 }\n\
                    [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n\
                    [[panel]]\ntitle = \"b\"\nkind = \"timeseries\"\nstep = \"round\"\n\
                    grid = { x = 0, y = 8, w = 24, h = 8 }\n\
                    [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n";
        let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
        let runtime = tokio::runtime::Runtime::new().expect("The test needs a runtime.");
        let mut runtime =
            DashboardRuntime::new(dashboard, Registry::new(), runtime.handle().clone())
                .expect("The runtime must start.");
        runtime.set_panel_area(Size::new(100, 60));
        let jobs = runtime.panel_jobs(Kept::Answers);
        let PanelJob::Ask(queries) = &jobs[1] else {
            panic!("The runtime must ask about this panel.");
        };
        assert_eq!(queries.plot_dots, Some((154, 190)));
    }

    /// ADR 0023, ADR 0161, and ADR 0168 in `docs/contributor/adr` state this
    /// rule. The label column of a chart with the time axis inside the plot
    /// counts no time label. The column of a chart with the labels in the line
    /// counts none either. The runtime therefore asks for the columns that it
    /// asks for the place `none`. Its narrowest column holds 1 cell, and the narrowest column of
    /// the labels below the line holds 2 cells.
    #[test]
    fn a_chart_with_the_time_axis_inside_the_plot_asks_for_the_columns_of_the_place_none() {
        let jobs = jobs_of_charts(&[
            "step = \"round\"",
            "step = \"round\"\ntime_labels = \"inside\"",
            "step = \"round\"\ntime_labels = \"none\"",
            "step = \"round\"\ntime_labels = \"in the line\"",
            "step = \"round\"\naxis = \"inside\"",
            "step = \"round\"\naxis = \"inside\"\ntime_labels = \"inside\"",
            "step = \"round\"\naxis = \"inside right\"\ntime_labels = \"inside\"",
        ]);
        let plot_dots = |job: &PanelJob| match job {
            PanelJob::Ask(queries) => queries.plot_dots,
            PanelJob::Skip(_) => panic!("The runtime must ask about this panel."),
        };
        assert_eq!(plot_dots(&jobs[0]), Some((170, 190)), "full, below");
        assert_eq!(plot_dots(&jobs[1]), Some((170, 192)), "full, inside");
        assert_eq!(plot_dots(&jobs[2]), plot_dots(&jobs[1]), "full, none");
        assert_eq!(
            plot_dots(&jobs[3]),
            plot_dots(&jobs[1]),
            "full, in the line"
        );
        assert_eq!(plot_dots(&jobs[4]), Some((196, 196)), "inside, below");
        assert_eq!(plot_dots(&jobs[5]), Some((196, 196)), "inside, inside");
        assert_eq!(
            plot_dots(&jobs[6]),
            Some((196, 196)),
            "inside right, inside"
        );
    }

    #[test]
    fn a_chart_with_the_exact_step_and_a_gauge_ask_for_no_plot() {
        let jobs = two_forms_of_the_step();
        for job in &jobs[1..] {
            let PanelJob::Ask(queries) = job else {
                panic!("The runtime must ask about this panel.");
            };
            assert_eq!(queries.plot_dots, None);
        }
    }

    /// Returns a runtime of two charts side by side, and a row panel below
    /// them. Each chart states a round step and an axis inside the plot.
    fn two_charts_beside_a_row(handle: Handle) -> DashboardRuntime {
        let mut text = String::from("title = \"t\"\n[source.one]\nkind = \"testdata\"\n");
        for i in 0..2_u16 {
            text.push_str(&format!(
                "[[panel]]\ntitle = \"p{i}\"\nkind = \"timeseries\"\n\
                 step = \"round\"\naxis = \"inside\"\n\
                 grid = {{ x = {}, y = 0, w = 12, h = 8 }}\n\
                 [[panel.target]]\nsource = \"one\"\nexpr = \"sine\"\n",
                i * 12
            ));
        }
        text.push_str(
            "[[panel]]\ntitle = \"r\"\nkind = \"row\"\ngrid = { x = 0, y = 8, w = 24, h = 1 }\n",
        );
        let dashboard = Dashboard::from_toml(&text).expect("The dashboard must be correct.");
        DashboardRuntime::new(dashboard, Registry::new(), handle).expect("The runtime must start.")
    }

    /// Returns the columns of dots that a job asks for, or `None` for a job
    /// that asks nothing.
    fn asked_dots(job: &PanelJob) -> Option<Option<(u32, u32)>> {
        match job {
            PanelJob::Ask(queries) => Some(queries.plot_dots),
            PanelJob::Skip(_) => None,
        }
    }

    /// The panel of the full screen asks for the columns of the plot of the
    /// whole area. The plot of an area of 100 cells holds 98 cells inside the
    /// border, which are 196 columns of dots with the braille marker. On the
    /// grid, the panel holds 50 cells, so its plot holds 96 columns of dots.
    /// The other chart asks for nothing.
    #[test]
    fn the_full_screen_gives_the_plot_of_its_panel_the_columns_of_the_whole_area() {
        let async_runtime = tokio::runtime::Runtime::new().expect("The test needs a runtime.");
        let mut runtime = two_charts_beside_a_row(async_runtime.handle().clone());
        runtime.set_panel_area(Size::new(100, 30));
        let jobs = runtime.panel_jobs(Kept::Answers);
        for job in &jobs[..2] {
            assert_eq!(
                asked_dots(job),
                Some(Some((96, 96))),
                "Each chart must ask for the plot of its place on the grid."
            );
        }

        runtime.set_full_screen(Some(1));
        let jobs = runtime.panel_jobs(Kept::Answers);
        assert_eq!(asked_dots(&jobs[0]), None, "The screen does not show p0.");
        assert_eq!(asked_dots(&jobs[1]), Some(Some((196, 196))));
        assert_eq!(asked_dots(&jobs[2]), None, "A row panel asks nothing.");
    }

    /// A caller that reports no area keeps the width `ASSUMED_WIDTH`. The panel
    /// of the full screen takes that whole width, and no other panel asks.
    #[test]
    fn a_runtime_with_no_area_gives_the_panel_of_the_full_screen_the_assumed_width() {
        let async_runtime = tokio::runtime::Runtime::new().expect("The test needs a runtime.");
        let mut runtime = two_charts_beside_a_row(async_runtime.handle().clone());
        assert_eq!(runtime.point_limits(), vec![Some(80), Some(80), None]);
        runtime.set_full_screen(Some(0));
        assert_eq!(
            runtime.point_limits(),
            vec![Some(max_data_points(ASSUMED_WIDTH, 2)), None, None]
        );
    }
}
