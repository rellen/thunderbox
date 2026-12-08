//! The ends of the axes that a view keeps from one frame to the next.
//!
//! A chart that states `max_percentile` keeps the end of its axis from one
//! frame to the next. The end grows at once when the percentile passes it,
//! and it shrinks only when the percentile falls below half of it.
//! [`crate::DashboardView`] holds the ends of each chart of the dashboard in
//! this module. ADR 0167 in `docs/contributor/adr` records the decision.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use thunderbox_core::{Dashboard, TimeRange};
use thunderbox_widgets::KeptEnds;

use crate::Snapshot;

/// The ends that the charts of one view keep.
///
/// [`crate::DashboardView::render`] takes `&self`, so the ends sit behind a
/// lock. The lock keeps the view `Send` and `Sync`. A clone of the view
/// copies the ends.
#[derive(Debug, Default)]
pub(crate) struct KeptAxes(Mutex<Store>);

/// The ends of each chart, and the frame that they belong to.
#[derive(Debug, Default, Clone)]
struct Store {
    /// The dashboard, the time range, and the variables of the frames that
    /// set the ends. `None` before the first frame.
    owner: Option<Owner>,
    /// The ends of each chart. The key holds the index of the panel and the
    /// index of the chart inside a strip panel. A time series panel takes the
    /// chart index 0.
    ends: BTreeMap<(usize, usize), KeptEnds>,
    /// The group whose series set the ends of each panel of groups, by the
    /// index of the panel. `None` is the group `all`. ADR 0169 in
    /// `docs/contributor/adr` records the rule.
    groups: BTreeMap<usize, Option<String>>,
}

/// The facts of a frame that start each chart from the first rule when they
/// change.
#[derive(Debug, Clone)]
struct Owner {
    dashboard: Dashboard,
    /// The text of `dashboard` in the form of `Debug`.
    text: String,
    range: TimeRange,
    variables: BTreeMap<String, String>,
}

impl Owner {
    /// Returns the owner of the ends of a frame.
    fn of(dashboard: &Dashboard, snapshot: &Snapshot) -> Self {
        Self {
            dashboard: dashboard.clone(),
            text: format!("{dashboard:?}"),
            range: snapshot.range.clone(),
            variables: snapshot.variables.clone(),
        }
    }

    /// Returns `true` when a frame of `dashboard` and `snapshot` belongs to
    /// this owner.
    ///
    /// A TOML file can state `nan` in a number field. Such a number never
    /// equals itself, so `==` finds two equal dashboards different. The
    /// method then compares the two texts of `Debug`, which write each such
    /// number as `NaN`. The comparison of the texts runs only when `==`
    /// finds a difference, so a dashboard with no such number costs no text.
    fn holds(&self, dashboard: &Dashboard, snapshot: &Snapshot) -> bool {
        self.range == snapshot.range
            && self.variables == snapshot.variables
            && (self.dashboard == *dashboard || self.text == format!("{dashboard:?}"))
    }
}

impl KeptAxes {
    /// Forgets every end when the frame belongs to another dashboard, another
    /// time range, or other values of the variables.
    ///
    /// Each chart then starts from the first rule. The panel of the full
    /// screen is not one of these facts, so the full screen reads the ends of
    /// the dashboard.
    pub(crate) fn start_frame(&self, dashboard: &Dashboard, snapshot: &Snapshot) {
        let mut kept = self.lock();
        let same = kept
            .owner
            .as_ref()
            .is_some_and(|owner| owner.holds(dashboard, snapshot));
        if !same {
            kept.ends.clear();
            kept.groups.clear();
            kept.owner = Some(Owner::of(dashboard, snapshot));
        }
    }

    /// Forgets the ends of a panel when it draws another group than the group
    /// that set them.
    ///
    /// A panel of groups draws the series of one group. The series of another
    /// group can lie in another range, so each chart of the panel then starts
    /// from the first rule. A choice of the person and a group that leaves the
    /// answer both change the group that the panel draws. ADR 0169 in
    /// `docs/contributor/adr` records the rule.
    pub(crate) fn start_group(&self, panel: usize, group: Option<&str>) {
        let mut kept = self.lock();
        let group = group.map(str::to_string);
        if kept.groups.get(&panel) != Some(&group) {
            kept.ends.retain(|(owner, _), _| *owner != panel);
            kept.groups.insert(panel, group);
        }
    }

    /// Returns the ends that one chart kept. A chart that kept no end returns
    /// the default value, which starts it from the first rule.
    pub(crate) fn of(&self, panel: usize, chart: usize) -> KeptEnds {
        self.lock()
            .ends
            .get(&(panel, chart))
            .copied()
            .unwrap_or_default()
    }

    /// Keeps the ends of one chart for the next frame.
    pub(crate) fn keep(&self, panel: usize, chart: usize, ends: KeptEnds) {
        self.lock().ends.insert((panel, chart), ends);
    }

    /// Returns the ends behind the lock.
    ///
    /// The lock returns an error after a panic in a thread that held it.
    /// Each change replaces one whole value, so the ends are still correct.
    /// The method therefore reads them.
    fn lock(&self) -> MutexGuard<'_, Store> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Clone for KeptAxes {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.lock().clone()))
    }
}
