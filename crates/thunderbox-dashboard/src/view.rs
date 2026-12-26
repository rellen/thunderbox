//! The part that draws a whole dashboard, and that reads a key.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::widgets::Widget;
use thunderbox_core::{Align, Clock, Dashboard, Frame, GridPos, Panel, PanelKind, group};
use thunderbox_widgets::{
    BarGaugePanel, ClockZone, GaugePanel, GridPanel, GridPart, GroupMenu, Marker, PanelData,
    PanelOptions, RowOrder, RowPanel, RowPlace, Scroll, SheetPanel, SortStep, StatPanel,
    StripChart, StripPanel, TablePanel, Theme, TimeLabels, TimeSeriesPanel, TopPanel, Zone,
    draws_a_panel, group_title,
};

use crate::grid::{hidden, owners, places_of_screen};
use crate::kept::KeptAxes;
use crate::snapshot::{PanelState, Snapshot};
use crate::zone::LocalZone;

#[path = "mouse.rs"]
mod mouse;

use mouse::{Drag, LastArea};
pub use mouse::{Mouse, MouseKind};

/// The answer that [`DashboardView::handle_key`] returns.
///
/// The program that holds the dashboard keeps its own key bindings. thunderbox
/// therefore reports whether it used a key. The program acts on every key that
/// thunderbox did not use.
///
/// [`DashboardView::handle_key`]: crate::DashboardView::handle_key
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consumed {
    /// thunderbox used the key. The program must not act on it.
    Yes,
    /// thunderbox did not use the key. The program can act on it.
    No,
}

impl Consumed {
    /// Returns `true` if thunderbox used the key.
    pub fn is_consumed(self) -> bool {
        self == Self::Yes
    }
}

/// The selection and the settings that the code which draws needs.
///
/// This type holds no data. The data arrives in a [`Snapshot`]. A program can
/// therefore hold one view and draw many snapshots.
///
/// The view also keeps the end of each axis that follows a percentile, from
/// one frame to the next. [`DashboardView::render`] states that rule.
#[derive(Debug, Clone)]
pub struct DashboardView {
    theme: Theme,
    marker: Marker,
    selected: usize,
    focused: bool,
    /// The zone of a dashboard that states `clock = "local"`.
    zone: Arc<dyn Zone>,
    /// The end of each axis of a chart that states `max_percentile`, which
    /// the next frame reads (ADR 0167 in `docs/contributor/adr`).
    kept: KeptAxes,
    /// The group that the person chose for each panel, by the position of the
    /// panel. A panel that is not in the map draws the group `all`.
    groups: BTreeMap<usize, String>,
    /// The menu of the groups, while it is open.
    menu: Option<Menu>,
    /// The header of the column that a person chose with a key of the sort.
    /// The map holds one header for each such panel, by its position. A
    /// panel that is not in the map keeps the order of the dashboard file.
    sorts: BTreeMap<usize, String>,
    /// The position of each table panel and top panel whose rows stand in the
    /// reverse order of their column (ADR 0202 in `docs/contributor/adr`).
    reversed: BTreeSet<usize>,
    /// The place of the view of each table panel and top panel, by its
    /// position. A panel that is not in the map follows the data (ADR 0194 in
    /// `docs/contributor/adr`).
    rows: BTreeMap<usize, RowPlace>,
    /// The drag of the thumb of a scroll bar, from the press of the button to
    /// its release.
    drag: Option<Drag>,
    /// The area of the last call of [`DashboardView::render`]. The keys of
    /// the page and the mouse find the place of each panel in it.
    area: LastArea,
}

/// The menu of the groups of one panel, while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Menu {
    /// The position of the panel whose groups the menu lists.
    panel: usize,
    /// The group under the cursor. `None` is the group `all`.
    cursor: Option<String>,
}

impl Default for DashboardView {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            marker: Marker::default(),
            selected: 0,
            focused: true,
            zone: Arc::new(LocalZone::new()),
            kept: KeptAxes::default(),
            groups: BTreeMap::new(),
            menu: None,
            sorts: BTreeMap::new(),
            reversed: BTreeSet::new(),
            rows: BTreeMap::new(),
            drag: None,
            area: LastArea::default(),
        }
    }
}

impl DashboardView {
    /// Returns a view that uses the default theme and the default marker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the colours.
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Sets the marker of the dashboard, which is the glyph that a chart draws a
    /// point with.
    ///
    /// A chart whose panel states a marker draws with that marker, and the key
    /// `m` does not change it. A program that starts with the marker of the
    /// dashboard file passes [`thunderbox_core::Dashboard::marker_in_effect`]
    /// here. ADR 0138 in `docs/contributor/adr` states the rule.
    pub fn with_marker(mut self, marker: Marker) -> Self {
        self.marker = marker;
        self
    }

    /// Returns the marker of the dashboard. A chart whose panel states no
    /// marker draws with it.
    pub fn marker(&self) -> Marker {
        self.marker
    }

    /// Sets the zone that gives the local time of a dashboard.
    ///
    /// The view reads the zone only for a dashboard that states
    /// `clock = "local"`. The default is [`LocalZone::new`], which is the zone
    /// of this machine. A program can give the zone of another place, and a
    /// test gives a zone that it invents. ADR 0137 in `docs/contributor/adr`
    /// records the rule.
    pub fn with_zone(mut self, zone: impl Zone + 'static) -> Self {
        self.zone = Arc::new(zone);
        self
    }

    /// Returns the clock that writes each time of day of a dashboard.
    ///
    /// The value is [`ClockZone::Utc`] for a dashboard that states no clock,
    /// and for a dashboard that states `clock = "utc"`. It is the zone of this
    /// view for a dashboard that states `clock = "local"`.
    ///
    /// [`DashboardView::render`] gives this clock to each panel. A program
    /// can write a time of day in a row of its own. It reads the clock here,
    /// so one screen never shows two clocks.
    pub fn clock_zone(&self, dashboard: &Dashboard) -> ClockZone<'_> {
        match dashboard.clock {
            Clock::Utc => ClockZone::Utc,
            Clock::Local => ClockZone::Local(self.zone.as_ref()),
        }
    }

    /// Returns the index of the panel that a person has selected.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Selects the panel at this position.
    ///
    /// The selection follows the panel of the full screen. The full screen is
    /// the state in which one panel fills the whole area of the panels. On the
    /// full screen, [`crate::full_screen_key`] takes the keys `Tab` and
    /// `BackTab`, and it names the panel that the screen shows next. The
    /// program passes that panel to this method. The selection then holds the
    /// last panel of the full screen when a person returns to the dashboard.
    ///
    /// A program that does not call this method keeps a correct screen. The
    /// panel of the full screen draws as the selected panel all the same.
    /// After the return, the selection then holds the panel that the key `z`
    /// showed first.
    ///
    /// A position past the last panel selects no panel. The next `Tab` selects
    /// a panel again.
    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }

    /// States whether the dashboard has the attention of the person.
    ///
    /// The program decides this. A program that holds a dashboard beside its
    /// own widgets passes `false` while the person works elsewhere. thunderbox
    /// then uses no key at all.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Returns `true` if the dashboard has the attention of the person.
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Returns the group that the person chose for the panel at this position.
    ///
    /// The value `None` is the group `all`, which every panel draws until the
    /// person chooses another group.
    ///
    /// The view keeps the name that the person chose, also while the answer
    /// of the panel does not hold that group. The panel then draws the next
    /// group, and [`thunderbox_core::group::in_effect`] states that rule. The
    /// group of the person returns when its value returns.
    pub fn group(&self, panel: usize) -> Option<&str> {
        self.groups.get(&panel).map(String::as_str)
    }

    /// Chooses the group that the panel at this position draws.
    ///
    /// The value `None` chooses the group `all`. A program can call this
    /// method to start a panel at a group of its own choice. A program that
    /// never calls it starts each panel at the group `all`.
    pub fn set_group(&mut self, panel: usize, group: Option<&str>) {
        match group {
            Some(group) => {
                self.groups.insert(panel, group.to_string());
            }
            None => {
                self.groups.remove(&panel);
            }
        }
    }

    /// Returns the header of the column that a person chose with a key of the
    /// sort, for the panel at this position.
    ///
    /// The value `None` is the order of the dashboard file. A top panel then
    /// follows its field `sort`, or its first column of numbers. A table panel
    /// then keeps the order of the data. ADR 0188 in `docs/contributor/adr`
    /// records the rules.
    pub fn sort(&self, panel: usize) -> Option<&str> {
        self.sorts.get(&panel).map(String::as_str)
    }

    /// Chooses the column that gives the order of the rows of the panel at
    /// this position.
    ///
    /// The name is the text that the header of the column shows. The value
    /// `None` returns the panel to the order of the dashboard file. A name
    /// that no column of the panel shows has no effect on the screen. A
    /// program can call this method to start a panel in an order of its own
    /// choice. The view never writes the dashboard file.
    ///
    /// A new order returns the view of the rows to [`RowPlace::Follow`],
    /// because a place in the old order names no row of the new order. ADR
    /// 0194 in `docs/contributor/adr` records the rule.
    pub fn set_sort(&mut self, panel: usize, column: Option<&str>) {
        if self.sort(panel) != column {
            self.rows.remove(&panel);
            // A new column starts in its own direction (ADR 0202 in
            // docs/contributor/adr).
            self.reversed.remove(&panel);
        }
        match column {
            Some(column) => {
                self.sorts.insert(panel, column.to_string());
            }
            None => {
                self.sorts.remove(&panel);
            }
        }
    }

    /// Returns `true` while the rows of the panel at this position stand in
    /// the reverse order of the column that gives the order.
    ///
    /// The key `i` sets and clears this state. A new column of the sort
    /// clears it, so each column starts in its own direction. ADR 0202 in
    /// `docs/contributor/adr` records the rules.
    pub fn reversed(&self, panel: usize) -> bool {
        self.reversed.contains(&panel)
    }

    /// Puts the rows of the panel at this position in the reverse order of
    /// its column, or in the order of the column again.
    ///
    /// A table panel in the order of the data has no reverse order, so the
    /// value then has no effect on the screen. A change returns the view of
    /// the rows to [`RowPlace::Follow`], because a place in the old order
    /// names no row of the new order. The view never writes the dashboard
    /// file.
    pub fn set_reversed(&mut self, panel: usize, reversed: bool) {
        if self.reversed(panel) != reversed {
            self.rows.remove(&panel);
        }
        if reversed {
            self.reversed.insert(panel);
        } else {
            self.reversed.remove(&panel);
        }
    }

    /// Returns `true` when a key of the sort can act on the panel that a key
    /// reaches.
    ///
    /// That panel must be a table panel or a top panel whose keys are on.
    ///
    /// The key reaches the panel of the full screen while the snapshot names
    /// one, and the selected panel at every other time. A panel that states
    /// `sortable = []` turns the keys off, and the method then returns
    /// `false`. A program reads this method for a hint that names the keys.
    pub fn selection_sorts(&self, dashboard: &Dashboard, snapshot: &Snapshot) -> bool {
        dashboard
            .panels
            .get(self.key_panel(snapshot))
            .is_some_and(sorts)
    }

    /// Applies a key of the sort to the panel that a key reaches.
    ///
    /// The method builds the panel as [`DashboardView::render`] builds it,
    /// and it asks the panel for the order that the key chooses. A panel that
    /// holds no frames changes nothing.
    fn sort_key(&mut self, step: SortStep, dashboard: &Dashboard, snapshot: &Snapshot) {
        let index = self.key_panel(snapshot);
        let Some(panel) = dashboard.panels.get(index) else {
            return;
        };
        let data = self.data(index, snapshot);
        let order = match panel.kind {
            PanelKind::Table => {
                let mut table = self.table_of(panel, index, data);
                if let Some(list) = &panel.sortable {
                    table = table.sortable(list);
                }
                table.order_after(step)
            }
            PanelKind::Top => {
                let mut top = self.top_of(panel, index, data);
                if let Some(list) = &panel.sortable {
                    top = top.sortable(list);
                }
                top.order_after(step)
            }
            _ => None,
        };
        match order {
            Some(RowOrder::Column(column)) => self.set_sort(index, Some(&column)),
            Some(RowOrder::Data) => self.set_sort(index, None),
            None => {}
        }
    }

    /// Returns `true` while the menu of the groups is open.
    ///
    /// The menu takes every key while it is open. A program therefore passes
    /// every key to [`DashboardView::handle_key`] first while this method
    /// returns `true`, and it acts on none of them. The key `Ctrl+C` is the
    /// one exception that a program can keep. ADR 0169 in
    /// `docs/contributor/adr` records the rule.
    pub fn menu_is_open(&self) -> bool {
        self.menu.is_some()
    }

    /// Returns `true` when the panel that a key reaches states the field
    /// `group_by`.
    ///
    /// The key reaches the panel of the full screen while the snapshot names
    /// one, and the selected panel at every other time. The key `Enter` opens
    /// the menu of the groups of that panel. A program reads this method for a
    /// hint that names the key.
    pub fn selection_has_groups(&self, dashboard: &Dashboard, snapshot: &Snapshot) -> bool {
        dashboard
            .panels
            .get(self.key_panel(snapshot))
            .is_some_and(|panel| panel.group_by.is_some())
    }

    /// Returns the position of the panel that a key reaches.
    ///
    /// The full screen shows the panel that a person selected. A program that
    /// does not call [`DashboardView::select`] can hold another selection, so
    /// the panel on the screen wins.
    fn key_panel(&self, snapshot: &Snapshot) -> usize {
        snapshot.full_screen.unwrap_or(self.selected)
    }

    /// Returns the value of each group that the answer of a panel holds, in
    /// the order of [`thunderbox_core::group::compare_names`].
    ///
    /// A panel that states no `group_by`, and a panel that holds no answer,
    /// give an empty list.
    fn values_of(&self, index: usize, dashboard: &Dashboard, snapshot: &Snapshot) -> Vec<String> {
        let label = dashboard
            .panels
            .get(index)
            .and_then(|panel| panel.group_by.as_deref());
        match (label, snapshot.panel(index)) {
            (Some(label), PanelState::Ready(frames)) => group::values(frames, label),
            _ => Vec::new(),
        }
    }

    /// Returns the group that a panel draws, and the frames of that group.
    ///
    /// The first value is the name of the group, or `None` for the group
    /// `all`. The second value holds the frames of the group. It is `None`
    /// when the panel draws the state of the snapshot as it is: a panel that
    /// states no `group_by`, and a panel that holds no answer. A panel that
    /// holds no answer names the group that the person chose, because no
    /// answer states that the group left.
    fn group_of(
        &self,
        panel: &Panel,
        index: usize,
        snapshot: &Snapshot,
    ) -> (Option<String>, Option<Vec<Frame>>) {
        let Some(label) = panel.group_by.as_deref() else {
            return (None, None);
        };
        match snapshot.panel(index) {
            PanelState::Ready(frames) => {
                let values = group::values(frames, label);
                let shown = group::in_effect(&values, self.group(index)).map(str::to_string);
                let kept = group::frames_of(frames, label, shown.as_deref());
                (shown, Some(kept))
            }
            _ => (self.group(index).map(str::to_string), None),
        }
    }

    /// Applies one key to the open menu, and returns the menu that stays open.
    ///
    /// The keys `Up` and `Down` move the cursor, and the cursor stops at each
    /// end of the list. The key `Enter` chooses the group under the cursor and
    /// closes the menu. The key `Esc` closes the menu with no change. Every
    /// other key changes nothing.
    fn menu_key(
        &mut self,
        menu: Menu,
        key: Key,
        dashboard: &Dashboard,
        snapshot: &Snapshot,
    ) -> Option<Menu> {
        let values = self.values_of(menu.panel, dashboard, snapshot);
        // The list of the menu is the group all, and then each value. The
        // cursor stands on the group that the menu shows, which is the next
        // group when the group under the cursor left the answer.
        let position = cursor_position(&values, menu.cursor.as_deref());
        let at = |position: usize| -> Option<String> {
            position
                .checked_sub(1)
                .and_then(|value| values.get(value).cloned())
        };
        match key {
            Key::Up => Some(Menu {
                cursor: at(position.saturating_sub(1)),
                ..menu
            }),
            Key::Down => Some(Menu {
                cursor: at((position + 1).min(values.len())),
                ..menu
            }),
            Key::Enter => {
                self.set_group(menu.panel, at(position).as_deref());
                None
            }
            Key::Esc => None,
            _ => Some(menu),
        }
    }

    /// Reads a key and reports whether thunderbox used it.
    ///
    /// thunderbox uses these keys only:
    ///
    /// - `Tab` and `BackTab` move the selection between the panels;
    /// - `m` changes the glyph that a chart draws a point with;
    /// - `Enter` opens the menu of the groups of the panel that the key
    ///   reaches, when that panel states the field `group_by`;
    /// - `,` and `<` move the order of the rows to the sortable column at the
    ///   left, and `.` and `>` move it to the right. They act on a table panel
    ///   or a top panel whose keys of the sort are on;
    /// - `i` and `I` put the rows of such a panel in the reverse order of its
    ///   column. A second press gives the order of the column again. On a
    ///   table panel in the order of the data, the key does nothing.
    ///   ADR 0202 in `docs/contributor/adr` records the rules;
    /// - `PgUp` and `PgDn` move the rows of a table panel or a top panel by
    ///   one page. `Home` shows its first rows, and `End` shows its last rows;
    /// - every key while the menu of the groups is open.
    ///
    /// The menu lists the group `all` and each group that the answer of the
    /// panel holds. `Up` and `Down` move the cursor, `Enter` chooses the group
    /// under the cursor, and `Esc` closes the menu with no change. Every other
    /// key does nothing while the menu is open, and the method reports that it
    /// used the key. [`DashboardView::menu_is_open`] states the rule for the
    /// program. The key reaches the panel of the full screen while the
    /// snapshot names one. ADR 0169 in `docs/contributor/adr` records the
    /// rules.
    ///
    /// The keys of the sort reach the panel of the full screen while the
    /// snapshot names one, as `Enter` does. [`DashboardView::selection_sorts`]
    /// states which panels take them. The method reports that it used the key
    /// on such a panel, also when the panel holds no frames yet. It reports
    /// that it did not use the key on every other panel. The view keeps the
    /// order of each panel in memory alone, and [`DashboardView::sort`]
    /// returns it. ADR 0188 in `docs/contributor/adr` records the rules.
    ///
    /// The keys `PgUp`, `PgDn`, `Home`, and `End` reach the panel of the full
    /// screen while the snapshot names one. At every other time, they reach
    /// the selected panel. The method reports that it used such a key on a
    /// table panel or a top panel, also when the rows do not move. It reports
    /// that it did not use the key on every other panel. One page is the
    /// number of rows that the panel showed in the last call of
    /// [`DashboardView::render`]. The keys therefore move no row before that
    /// call. The view keeps the place of each
    /// panel in memory alone, and [`DashboardView::row_place`] returns it.
    /// ADR 0194 in `docs/contributor/adr` records the rules.
    ///
    /// The selection skips each panel that a collapsed row panel hides.
    /// The snapshot states which row panels are collapsed, so this method
    /// reads the snapshot that the program draws.
    ///
    /// thunderbox uses no key while the dashboard does not have the attention of
    /// the person. The program therefore keeps every key for itself at that
    /// time.
    ///
    /// The keys of the time range are not in the list above. The program binds
    /// them, and it passes them to [`crate::time_key`]. This method reports
    /// that it used none of them.
    ///
    /// The keys of a variable are not in the list above either. The program
    /// binds them, and it passes them to [`crate::variable_key`]. This method
    /// reports that it used none of them.
    ///
    /// The program binds the keys `Enter` and `Space` for a row panel, and it
    /// passes them to [`crate::row_key`] first. A row panel states no
    /// `group_by`, so `Enter` on a row panel never reaches the menu. This
    /// method uses `Space` at no time, and it uses `Enter` only for the menu.
    ///
    /// The keys `z` and `Esc` are not in the list above either. The program
    /// binds them, and it passes them to [`crate::full_screen_key`]. This
    /// method reports that it used neither of them. On the full screen, the
    /// program also passes `Tab` and `BackTab` to that function first. That
    /// function takes both keys there, so they never reach this method in
    /// that state.
    pub fn handle_key(&mut self, key: Key, dashboard: &Dashboard, snapshot: &Snapshot) -> Consumed {
        if !self.focused {
            return Consumed::No;
        }
        if let Some(menu) = self.menu.take() {
            self.menu = self.menu_key(menu, key, dashboard, snapshot);
            return Consumed::Yes;
        }
        if key == Key::Enter {
            if !self.selection_has_groups(dashboard, snapshot) {
                return Consumed::No;
            }
            let panel = self.key_panel(snapshot);
            let values = self.values_of(panel, dashboard, snapshot);
            // The cursor starts on the group that the panel draws.
            let cursor = group::in_effect(&values, self.group(panel)).map(str::to_string);
            self.menu = Some(Menu { panel, cursor });
            return Consumed::Yes;
        }
        let step = match key {
            Key::Char(',' | '<') => Some(SortStep::Left),
            Key::Char('.' | '>') => Some(SortStep::Right),
            _ => None,
        };
        if let Some(step) = step {
            if !self.selection_sorts(dashboard, snapshot) {
                return Consumed::No;
            }
            self.sort_key(step, dashboard, snapshot);
            return Consumed::Yes;
        }
        if matches!(key, Key::Char('i' | 'I')) {
            if !self.selection_sorts(dashboard, snapshot) {
                return Consumed::No;
            }
            let index = self.key_panel(snapshot);
            // A top panel always has a column of the sort. A table panel has
            // one only after a key of the sort chose it. The order of the data
            // has no reverse order (ADR 0202 in docs/contributor/adr).
            let has_column = dashboard
                .panels
                .get(index)
                .is_some_and(|panel| panel.kind == PanelKind::Top || self.sort(index).is_some());
            if has_column {
                self.set_reversed(index, !self.reversed(index));
            }
            return Consumed::Yes;
        }
        let scroll = match key {
            Key::PageUp => Some(Scroll::PageUp),
            Key::PageDown => Some(Scroll::PageDown),
            Key::Home => Some(Scroll::First),
            Key::End => Some(Scroll::Last),
            _ => None,
        };
        if let Some(scroll) = scroll {
            let index = self.key_panel(snapshot);
            if !dashboard.panels.get(index).is_some_and(scrolls) {
                return Consumed::No;
            }
            if let Some(place) = self.place_of(index, dashboard, snapshot) {
                self.scroll(index, scroll, place, dashboard, snapshot);
            }
            return Consumed::Yes;
        }
        let count = dashboard.panels.len().max(1);
        let hidden = hidden(dashboard, &snapshot.collapsed);
        // The selection skips each hidden panel. A row panel is never hidden,
        // so the loop ends before it reads any panel a second time.
        let mut step = |forward: bool| {
            for _ in 0..count {
                self.selected = if forward {
                    (self.selected + 1) % count
                } else {
                    (self.selected + count - 1) % count
                };
                if !hidden.get(self.selected).copied().unwrap_or(false) {
                    break;
                }
            }
        };
        match key {
            Key::Tab => {
                step(true);
                Consumed::Yes
            }
            Key::BackTab => {
                step(false);
                Consumed::Yes
            }
            Key::Char('m') => {
                self.marker = self.marker.next();
                Consumed::Yes
            }
            _ => Consumed::No,
        }
    }

    /// Draws every panel of the dashboard.
    ///
    /// The method reads the snapshot and nothing else. It never waits, and it
    /// never runs a query. One exception exists. The default zone of the view
    /// reads the time zone of this machine at the first offset that a panel or
    /// a program asks for. A dashboard that states `clock = "local"` asks for
    /// it. [`DashboardView::clock_zone`] returns the clock of each panel.
    ///
    /// The method keeps the area. [`DashboardView::handle_mouse`] and the
    /// keys of the page then find the place of each panel in it.
    ///
    /// A table panel or a top panel draws its rows at the place that
    /// [`DashboardView::row_place`] returns. It also draws its scroll bar and
    /// the counts of the rows above and below the view. ADR 0194 in
    /// `docs/contributor/adr` records the rules.
    ///
    /// The method draws no panel that a collapsed row panel hides. The field
    /// [`Snapshot::collapsed`] states which row panels are collapsed, and
    /// [`crate::DashboardRuntime`] asks no data source about such a panel.
    ///
    /// The field [`Snapshot::full_screen`] can name one panel. The method then
    /// draws that panel alone, and the panel fills the whole area. The panel
    /// draws with every rule of its kind, at that size. The full screen shows
    /// the panel that a person selected. That panel therefore draws as the
    /// selected panel while the dashboard has the attention of the person.
    /// [`crate::DashboardRuntime`] asks no data source about each other panel
    /// in that state.
    ///
    /// The view keeps the end of the axis of each chart that states
    /// `max_percentile`. It keeps the end of each side of a diverging chart,
    /// and of each chart of a strip panel. The end grows at once when the percentile
    /// passes it, and it shrinks only when the percentile falls below half
    /// of it. [`thunderbox_widgets::TimeSeriesPanel::kept_ends`] states the
    /// rules. A panel that the method does not draw keeps its end, so the
    /// full screen and the dashboard show the same end. A snapshot of a new
    /// time range, of a new value of a variable, or of another dashboard
    /// starts each chart from the first rule. The ends change no query.
    /// ADR 0167 in `docs/contributor/adr` records the decision.
    ///
    /// A panel that states `group_by` draws the series of one group, and its
    /// top border names that group. The group `all` keeps the title alone.
    /// The open menu of the groups stands over the panel, and the method draws
    /// it after every panel. ADR 0169 in `docs/contributor/adr` records the
    /// rules.
    pub fn render(&self, dashboard: &Dashboard, snapshot: &Snapshot, area: Rect, buf: &mut Buffer) {
        self.area.set(area);
        self.kept.start_frame(dashboard, snapshot);
        // A panel of groups keeps the ends of the group that it draws.
        // Another group therefore starts its chart from the first rule. ADR
        // 0169 in docs/contributor/adr records the rule.
        for (index, panel) in dashboard.panels.iter().enumerate() {
            if panel.group_by.is_some() {
                let values = self.values_of(index, dashboard, snapshot);
                let shown = match snapshot.panel(index) {
                    PanelState::Ready(_) => group::in_effect(&values, self.group(index)),
                    _ => self.group(index),
                };
                self.kept.start_group(index, shown);
            }
        }
        let placed = places_of_screen(dashboard, &snapshot.collapsed, snapshot.full_screen, area);
        let owners = owners(dashboard);
        let widths = self.label_widths(dashboard, snapshot, &placed);
        let clock = self.clock_zone(dashboard);
        for (index, panel) in dashboard.panels.iter().enumerate() {
            let Some(place) = placed[index] else {
                continue;
            };
            if panel.kind == PanelKind::Row {
                if !draws_a_row(place) {
                    continue;
                }
                let held = owners.iter().filter(|owner| **owner == Some(index)).count();
                RowPanel::new(panel.title.as_str(), &self.theme)
                    .collapsed(snapshot.collapsed.contains(index))
                    .hidden(held)
                    .focused(self.focused && index == self.selected)
                    .render(place, buf);
                continue;
            }
            if !draws_a_panel(place.as_size()) {
                continue;
            }
            let width = widths.get(&column_of(panel.grid)).copied();
            self.render_panel(panel, index, snapshot, clock, place, width, buf);
        }
        // The menu stands over the panels, so the view draws it last.
        if let Some(menu) = &self.menu {
            let values = self.values_of(menu.panel, dashboard, snapshot);
            let cursor = cursor_position(&values, menu.cursor.as_deref());
            let mut names = vec![group::ALL.to_string()];
            names.extend(values);
            let widget = GroupMenu::new(&names, cursor, &self.theme);
            let panel = placed.get(menu.panel).copied().flatten();
            if let Some(place) = widget.place(panel, area) {
                widget.render(place, buf);
            }
        }
    }

    /// Returns the number of panels that the renderer drops in this area.
    ///
    /// The renderer draws no panel under 3 cells wide or under 3 cells high.
    /// This crate calls such a panel a panel that the renderer drops. The
    /// method reads the rule that [`DashboardView::render`] reads, so the count
    /// describes the screen that the same area draws.
    ///
    /// A program reports this count to a person, in a row of its own. A
    /// terminal that is too small holds panels that nobody can see, and
    /// [`crate::DashboardRuntime`] asks a data source for none of them. A
    /// person who reads an empty screen learns nothing without that report.
    ///
    /// The count holds no panel that a collapsed row panel hides, because a
    /// person chose to hide it. It holds a row panel that takes no line of the
    /// terminal.
    ///
    /// On the full screen, the count describes that screen too. It holds the
    /// panel of the full screen when the whole area is under 3 cells in a
    /// direction, and it holds no other panel. A terminal that is too small for
    /// the dashboard can therefore show one panel, and the count is then 0.
    pub fn dropped_panels(&self, dashboard: &Dashboard, snapshot: &Snapshot, area: Rect) -> usize {
        places_of_screen(dashboard, &snapshot.collapsed, snapshot.full_screen, area)
            .into_iter()
            .zip(&dashboard.panels)
            .filter(|(place, panel)| match place {
                None => false,
                Some(place) if panel.kind == PanelKind::Row => !draws_a_row(*place),
                Some(place) => !draws_a_panel(place.as_size()),
            })
            .count()
    }

    /// Returns the width that the labels of each stack need.
    ///
    /// A stack is the set of panels that hold the same columns of the grid, one
    /// above another. The key of the map is the pair of grid columns that a
    /// stack holds.
    ///
    /// The method returns an empty map for a dashboard that states
    /// [`Align::None`]. A dashboard that states no rule uses that rule. The
    /// method measures every chart panel of a dashboard that states
    /// [`Align::Column`], and it keeps the widest measurement of each stack.
    ///
    /// The method measures the panels that the renderer draws. A panel that is
    /// too small for a chart therefore widens no other panel. A chart with an axis
    /// inside the plot has no label column, and its measurement is 0. It therefore
    /// widens no other panel (ADR 0126 in `docs/contributor/adr`).
    ///
    /// A strip panel measures each chart that it draws, and it reports the
    /// widest width. It then takes the width of its stack, as a time series
    /// panel does (ADR 0149 and ADR 0161 in `docs/contributor/adr`). A panel
    /// that states the field `label_width` reports that width, so a stack is
    /// never narrower than the width that one of its panels states.
    fn label_widths(
        &self,
        dashboard: &Dashboard,
        snapshot: &Snapshot,
        placed: &[Option<Rect>],
    ) -> BTreeMap<(u16, u16), u16> {
        let mut widths = BTreeMap::new();
        if dashboard.align != Align::Column {
            return widths;
        }
        let clock = self.clock_zone(dashboard);
        for (index, panel) in dashboard.panels.iter().enumerate() {
            if !panel.draws_charts() {
                continue;
            }
            let Some(place) = placed[index] else {
                continue;
            };
            if !draws_a_panel(place.as_size()) {
                continue;
            }
            let need = if panel.kind == PanelKind::Strip {
                let charts = self.strip_charts(panel, index);
                let targets = frame_targets(self.data(index, snapshot));
                self.strip(panel, index, snapshot, clock, &charts, &targets)
                    .measure_label_width_in(place)
            } else {
                // The measurement reads the series that the panel draws, so a
                // panel of groups measures its group alone.
                let (_, frames) = self.group_of(panel, index, snapshot);
                let data = frames
                    .as_deref()
                    .map_or_else(|| self.data(index, snapshot), PanelData::Frames);
                self.time_series(
                    panel,
                    index,
                    &panel.title,
                    data,
                    snapshot,
                    clock,
                    false,
                    None,
                )
                .measure_label_width_in(place)
            };
            let width = widths.entry(column_of(panel.grid)).or_insert(0);
            *width = (*width).max(need);
        }
        widths
    }

    /// Returns the chart panel that draws one panel of the dashboard.
    ///
    /// The renderer builds this value two times for one panel of a dashboard
    /// that gives one width to a stack. It measures the labels first, and it
    /// draws second. The value borrows the data, and it copies nothing.
    ///
    /// The caller gives the title and the data. A panel of groups draws the
    /// frames of one group, and its title names that group.
    #[allow(clippy::too_many_arguments)]
    fn time_series<'p>(
        &'p self,
        panel: &'p Panel,
        index: usize,
        title: &'p str,
        data: PanelData<'p>,
        snapshot: &'p Snapshot,
        clock: ClockZone<'p>,
        selected: bool,
        label_width: Option<u16>,
    ) -> TimeSeriesPanel<'p> {
        let mut chart = TimeSeriesPanel::new(title, data, &self.theme)
            .marker(panel.marker.unwrap_or(self.marker))
            .options(PanelOptions::from_panel(panel))
            .value_labels(panel.value_labels.unwrap_or_default())
            .axis(panel.axis.unwrap_or_default())
            .time_label_place(panel.time_labels.unwrap_or_default())
            .step(panel.step.unwrap_or_default())
            .gradient(panel.gradient.as_ref())
            // A panel diverges when one of its targets draws below the zero
            // line. The chart also reads that fact from each series. The panel
            // states it here too, so the zero line keeps its place while such a
            // target holds no series. ADR 0111 in docs/contributor/adr records
            // the rule.
            .diverging(panel.diverges())
            // A panel that states `stack_series = true` draws each series on top
            // of the sum of the series before it. ADR 0140 in
            // docs/contributor/adr records the rules.
            .stack_series(panel.stacks())
            // A panel can set the top of its axis of values to a percentile of
            // the values in the window. ADR 0157 in docs/contributor/adr records
            // the rules.
            .max_percentile(panel.max_percentile)
            // The chart keeps the end of that axis from the frame before. ADR 0167
            // in docs/contributor/adr records the rules. A panel of groups keeps
            // the ends of the group that it draws (ADR 0169).
            .kept_ends(Some(self.kept.of(index, 0)))
            // A panel that states no legend draws the box of today. ADR 0159 in
            // docs/contributor/adr records the other places.
            .legend(panel.legend.unwrap_or_default())
            // A legend in the border can write its values as whole numbers
            // (ADR 0173 in docs/contributor/adr).
            .legend_decimals(panel.legend_decimals)
            .focused(selected);
        // The panel draws the window that a person asked for, and not the
        // window that the data happens to cover. A snapshot that holds no
        // answer yet names no window, and that panel draws a message in place
        // of an axis.
        if let Some(window) = snapshot.window() {
            chart = chart.window(window);
        }
        // A window that stands still names the same moments on each refresh.
        // Its labels state those moments, because a distance from the present
        // moment would count further into the past while the trace stays
        // still. ADR 0091 in docs/contributor/adr records the rule. The
        // measurement and the renderer both read this value, so both use one
        // mode.
        if !snapshot.range.moves_with_the_clock() {
            chart = chart.time_labels(TimeLabels::Clock).clock(clock);
        }
        // The width of a stack wins over the width that the panel states,
        // because the stack measured that width too. A panel that states the
        // field `label_width` gives the chart that width (ADR 0161 in
        // docs/contributor/adr).
        if let Some(width) = label_width.or(panel.label_width) {
            chart = chart.label_width(width);
        }
        chart
    }

    /// Returns the strip panel that draws one panel of the dashboard.
    ///
    /// The panel takes the fields of the whole panel, the window, the kind of
    /// the time labels, and the clock of the dashboard. A time series panel
    /// takes the same values. The caller states the
    /// selection and the width of the label column. ADR 0149 in
    /// `docs/contributor/adr` records the rules.
    fn strip<'p>(
        &'p self,
        panel: &'p Panel,
        index: usize,
        snapshot: &'p Snapshot,
        clock: ClockZone<'p>,
        charts: &'p [StripChart<'p>],
        targets: &'p [Option<&'p str>],
    ) -> StripPanel<'p> {
        let mut strip = StripPanel::new(
            panel.title.as_str(),
            self.data(index, snapshot),
            &self.theme,
        )
        .charts(charts)
        .targets(targets)
        .marker(panel.marker.unwrap_or(self.marker))
        .value_labels(panel.value_labels.unwrap_or_default())
        .axis(panel.axis.unwrap_or_default())
        .time_label_place(panel.time_labels.unwrap_or_default())
        .step(panel.step.unwrap_or_default())
        .empty_chart(panel.empty_chart.unwrap_or_default());
        if let Some(window) = snapshot.window() {
            strip = strip.window(window);
        }
        // A window that stands still names the same moments on each refresh
        // (ADR 0091 in docs/contributor/adr), as the time series panel above
        // states.
        if !snapshot.range.moves_with_the_clock() {
            strip = strip.time_labels(TimeLabels::Clock).clock(clock);
        }
        // A panel that states the field `label_width` gives each chart that
        // width. The width of a stack replaces it in `render_panel` (ADR 0161
        // in docs/contributor/adr).
        if let Some(width) = panel.label_width {
            strip = strip.label_width(width);
        }
        strip
    }

    /// Returns the charts of the strip panel at the position `index`.
    ///
    /// A chart takes each field that it leaves out from the panel
    /// ([`thunderbox_core::StripChart::fields_in`]). Each chart also takes the
    /// ends that it kept from the frame before (ADR 0167 in
    /// `docs/contributor/adr`).
    fn strip_charts<'p>(&self, panel: &'p Panel, index: usize) -> Vec<StripChart<'p>> {
        panel
            .charts
            .iter()
            .enumerate()
            .map(|(chart, fields)| {
                StripChart::from_chart(fields, panel).kept_ends(Some(self.kept.of(index, chart)))
            })
            .collect()
    }

    /// Returns the data that one panel shows at this moment.
    fn data<'p>(&self, index: usize, snapshot: &'p Snapshot) -> PanelData<'p> {
        match snapshot.panel(index) {
            PanelState::Loading => PanelData::Loading,
            PanelState::Error(text) => PanelData::Error(text),
            PanelState::Ready(frames) => PanelData::Frames(frames),
        }
    }

    /// Returns the table panel at the position `index`, with the order of
    /// the sort and the place of the view that the person chose.
    ///
    /// [`DashboardView::render`] and each key and event of the mouse build
    /// the panel here, so they act on the same rows.
    fn table_of<'p>(
        &'p self,
        panel: &'p Panel,
        index: usize,
        data: PanelData<'p>,
    ) -> TablePanel<'p> {
        let mut table = TablePanel::new(&panel.title, data, &self.theme)
            .row_place(self.row_place(index))
            .reverse(self.reversed(index));
        // A key of the sort chose this column (ADR 0188 in
        // docs/contributor/adr).
        if let Some(column) = self.sort(index) {
            table = table.choose_sort(column);
        }
        table
    }

    /// Returns the top panel at the position `index`.
    ///
    /// The panel takes the column of the dashboard, the order of the sort,
    /// and the place of the view that the person chose.
    fn top_of<'p>(&'p self, panel: &'p Panel, index: usize, data: PanelData<'p>) -> TopPanel<'p> {
        let mut top = TopPanel::new(&panel.title, data, &self.theme)
            .row_place(self.row_place(index))
            .reverse(self.reversed(index))
            .threshold_columns(&panel.threshold_columns);
        if let Some(column) = panel.sort.as_deref() {
            top = top.sort_by(column);
        }
        if let Some(column) = self.sort(index) {
            top = top.choose_sort(column);
        }
        // The field lift of the panel replaces the limits of btop
        // (ADR 0195 in docs/contributor/adr).
        if let Some(lift) = panel.lift {
            top = top.lift(lift);
        }
        top
    }

    /// Draws one panel.
    ///
    /// The argument `clock` is the clock of the dashboard, which
    /// [`DashboardView::clock_zone`] returns. Every panel of one dashboard
    /// takes the same clock.
    #[allow(clippy::too_many_arguments)]
    fn render_panel(
        &self,
        panel: &Panel,
        index: usize,
        snapshot: &Snapshot,
        clock: ClockZone<'_>,
        area: Rect,
        label_width: Option<u16>,
        buf: &mut Buffer,
    ) {
        let data = self.data(index, snapshot);
        // The renderer draws one panel alone on the full screen, and that
        // panel is the panel that a person selected. The field names only a
        // panel that shows data, and this method draws no row panel.
        let selected =
            self.focused && (index == self.selected || snapshot.full_screen == Some(index));
        let options = PanelOptions::from_panel(panel);
        let title = panel.title.as_str();
        match panel.kind {
            PanelKind::TimeSeries => {
                // A panel of groups draws the frames of one group, and its top
                // border names that group (ADR 0169 in docs/contributor/adr).
                let (shown, frames) = self.group_of(panel, index, snapshot);
                let data = frames.as_deref().map_or(data, PanelData::Frames);
                let title = match shown.as_deref() {
                    Some(group) => group_title(&panel.title, group, area.width),
                    None => panel.title.clone(),
                };
                let chart = self.time_series(
                    panel,
                    index,
                    &title,
                    data,
                    snapshot,
                    clock,
                    selected,
                    label_width,
                );
                // The next frame reads the ends of this frame (ADR 0167 in
                // docs/contributor/adr).
                if let Some(ends) = chart.ends_to_keep() {
                    self.kept.keep(index, 0, ends);
                }
                chart.render(area, buf);
            }
            PanelKind::Stat => {
                let mut stat = StatPanel::new(title, data, &self.theme)
                    .marker(self.marker)
                    .options(options)
                    .focused(selected);
                // The small chart of a tile shows the window that a person
                // asked for, from its left edge to its right edge. ADR 0155 in
                // docs/contributor/adr records the rule.
                if let Some(window) = snapshot.window() {
                    stat = stat.window(window);
                }
                stat.render(area, buf);
            }
            // The field range_row can give the range row to the bar (ADR 0199
            // in docs/contributor/adr).
            PanelKind::Gauge => GaugePanel::new(title, data, &self.theme)
                .options(options)
                .show_range(panel.draws_range_row())
                .focused(selected)
                .render(area, buf),
            PanelKind::BarGauge => BarGaugePanel::new(title, data, &self.theme)
                .options(options)
                .bar(panel.bar.unwrap_or_default())
                .focused(selected)
                .render(area, buf),
            PanelKind::Table => {
                let table = self.table_of(panel, index, data);
                sheet(table, panel, options, clock, selected).render(area, buf);
            }
            PanelKind::Top => {
                let top = self.top_of(panel, index, data);
                sheet(top, panel, options, clock, selected).render(area, buf);
            }
            PanelKind::Grid => {
                let parts: Vec<GridPart> = panel.parts.iter().map(GridPart::from_part).collect();
                // The grid joins each part to the frames of one target.
                let targets = frame_targets(data);
                let mut grid = GridPanel::new(title, data, &self.theme)
                    .by(panel.by.as_deref().unwrap_or(""))
                    .order(panel.order.unwrap_or_default())
                    .parts(&parts)
                    .targets(&targets)
                    .marker(self.marker)
                    .focused(selected);
                if let Some(columns) = panel.columns {
                    grid = grid.columns(columns);
                }
                if let Some(rows) = panel.rows {
                    grid = grid.rows(rows);
                }
                if let Some(border) = panel.border {
                    grid = grid.border(border);
                }
                // Each small chart shows the window that a person asked for,
                // from its left edge to its right edge (ADR 0155 in
                // docs/contributor/adr).
                if let Some(window) = snapshot.window() {
                    grid = grid.window(window);
                }
                grid.render(area, buf);
            }
            // `render` draws each row panel itself, because a row panel needs
            // the count of the panels that it holds and no data.
            PanelKind::Row => {}
            PanelKind::Strip => {
                // Each chart finds the frames of its targets by their names.
                let charts = self.strip_charts(panel, index);
                let targets = frame_targets(data);
                let mut strip = self
                    .strip(panel, index, snapshot, clock, &charts, &targets)
                    .focused(selected);
                if let Some(width) = label_width {
                    strip = strip.label_width(width);
                }
                // The next frame reads the ends of each chart of this frame
                // (ADR 0167 in docs/contributor/adr).
                for (chart, ends) in strip.ends_to_keep().into_iter().enumerate() {
                    if let Some(ends) = ends {
                        self.kept.keep(index, chart, ends);
                    }
                }
                strip.render(area, buf);
            }
        }
    }
}

/// A key that a program passes to thunderbox.
///
/// This type holds no dependency on a terminal backend. A program converts its
/// own key type into this one, so that this crate needs no backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The tab key. It selects the next panel.
    Tab,
    /// The tab key with the shift key. It selects the panel before.
    BackTab,
    /// The left arrow key.
    ///
    /// [`DashboardView::handle_key`] never uses this key. The program keeps
    /// it, and it can pass the key to [`crate::time_key`].
    Left,
    /// The right arrow key.
    ///
    /// [`DashboardView::handle_key`] never uses this key. The program keeps
    /// it, and it can pass the key to [`crate::time_key`].
    Right,
    /// The up arrow key.
    ///
    /// [`DashboardView::handle_key`] uses this key only while the menu of
    /// the groups is open. The key then moves the cursor up.
    Up,
    /// The down arrow key.
    ///
    /// [`DashboardView::handle_key`] uses this key only while the menu of
    /// the groups is open. The key then moves the cursor down.
    Down,
    /// The key `Enter`.
    ///
    /// [`DashboardView::handle_key`] opens the menu of the groups with this
    /// key, when the panel that the key reaches states `group_by`. In the open
    /// menu, the key chooses a group. A program can pass the key to
    /// [`crate::row_key`] first, which acts on a row panel.
    Enter,
    /// The key `Esc`.
    ///
    /// [`DashboardView::handle_key`] never uses this key. The program keeps
    /// it, and it can pass the key to [`crate::full_screen_key`].
    Esc,
    /// The key `PgUp`. It moves the rows of a table panel or a top panel up
    /// by one page.
    PageUp,
    /// The key `PgDn`. It moves the rows of a table panel or a top panel down
    /// by one page.
    PageDown,
    /// The key `Home`. It shows the first rows of a table panel or a top
    /// panel.
    Home,
    /// The key `End`. It shows the last rows of a table panel or a top panel.
    End,
    /// A key that holds one character.
    Char(char),
    /// A key that thunderbox does not name.
    Other,
}

/// Sets the builder methods that the table panel and the top panel share.
///
/// The two panels are one struct, so one chain of calls serves both. The
/// widths, the left columns, and the sortable columns come from the panel of
/// the dashboard file.
fn sheet<'p, K>(
    sheet: SheetPanel<'p, K>,
    panel: &'p Panel,
    options: PanelOptions<'p>,
    clock: ClockZone<'p>,
    selected: bool,
) -> SheetPanel<'p, K> {
    let sheet = sheet
        .options(options)
        .clock(clock)
        .left(&panel.left)
        .widths(&panel.widths)
        .ranges(&panel.ranges)
        .focused(selected);
    match &panel.sortable {
        Some(list) => sheet.sortable(list),
        None => sheet,
    }
}

/// Returns `true` for a table panel or a top panel whose keys of the sort
/// are on.
///
/// A panel that states `sortable = []` turns the keys off. ADR 0188 in
/// `docs/contributor/adr` records the rule.
fn sorts(panel: &Panel) -> bool {
    matches!(panel.kind, PanelKind::Table | PanelKind::Top)
        && panel.sortable.as_ref().is_none_or(|list| !list.is_empty())
}

/// Returns `true` for a table panel or a top panel, whose rows a key of the
/// page and the wheel of the mouse move.
fn scrolls(panel: &Panel) -> bool {
    matches!(panel.kind, PanelKind::Table | PanelKind::Top)
}

/// Returns the name of the target of each frame of the data.
///
/// The runtime writes the name of its target on each frame (ADR 0105 in
/// `docs/contributor/adr`). Data with no frames gives an empty list.
fn frame_targets(data: PanelData<'_>) -> Vec<Option<&str>> {
    match data {
        PanelData::Frames(frames) => frames.iter().map(|f| f.target.as_deref()).collect(),
        _ => Vec::new(),
    }
}

/// Returns the position of the cursor in the list of the menu.
///
/// The list is the group `all`, and then each value of `values`. The cursor
/// stands on the group that [`group::in_effect`] gives for `cursor`, so a group
/// that left the answer moves the cursor to the next group.
fn cursor_position(values: &[String], cursor: Option<&str>) -> usize {
    group::in_effect(values, cursor)
        .and_then(|shown| values.iter().position(|value| value == shown))
        .map_or(0, |index| index + 1)
}

/// Returns the pair of grid columns that a panel holds.
///
/// Two panels that hold the same pair stand one above the other, and they cover
/// the same cells across the screen. [`DashboardView::render`] gives one width
/// to the charts of such a pair.
fn column_of(grid: GridPos) -> (u16, u16) {
    (grid.x, grid.w)
}

/// Returns `true` when the place of a row panel holds its line.
///
/// A row panel draws one line, so it needs one line and one cell. A panel that
/// shows data needs more, and [`draws_a_panel`] states how much.
fn draws_a_row(place: Rect) -> bool {
    place.width > 0 && place.height > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CollapsedRows, panel_width, places};

    /// Returns the place of one panel, while every row panel is expanded.
    fn place_of(dashboard: &Dashboard, index: usize, area: Rect) -> Rect {
        places(dashboard, &CollapsedRows::default(), area)[index]
            .expect("No row panel hides a panel while every row panel is expanded.")
    }

    /// A dashboard that holds a panel of each width that the default dashboard
    /// holds. The three panels of the second row start at three grid columns.
    const WIDTHS: &str = r#"
title = "test"
[[panel]]
title = "wide"
kind = "timeseries"
grid = { x = 0, y = 0, w = 16, h = 7 }
[[panel]]
title = "narrow"
kind = "stat"
grid = { x = 16, y = 0, w = 8, h = 7 }
[[panel]]
title = "left"
kind = "gauge"
grid = { x = 0, y = 7, w = 8, h = 6 }
[[panel]]
title = "middle"
kind = "bargauge"
grid = { x = 8, y = 7, w = 8, h = 6 }
[[panel]]
title = "right"
kind = "timeseries"
grid = { x = 16, y = 7, w = 8, h = 6 }
[[panel]]
title = "whole"
kind = "table"
grid = { x = 0, y = 13, w = 24, h = 6 }
"#;

    /// The renderer draws a panel at the width that [`panel_width`] returns.
    /// The runtime asks the data source for the points of that same width. The
    /// two numbers must therefore agree at every width of a terminal.
    #[test]
    fn the_place_of_a_panel_holds_the_width_that_the_point_limit_reads() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        for width in 0..=300_u16 {
            let area = Rect {
                x: 4,
                y: 2,
                width,
                height: 40,
            };
            for (index, panel) in dashboard.panels.iter().enumerate() {
                assert_eq!(
                    place_of(&dashboard, index, area).width,
                    panel_width(panel.grid, width),
                    "The panel {:?} on an area of {width} cells.",
                    panel.title
                );
            }
        }
    }

    /// The panels of one row cover every cell of the area. The renderer left no
    /// gap and no overlap before this change, and it must leave none now.
    #[test]
    fn the_panels_of_one_row_still_touch_on_the_screen() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        for width in 0..=300_u16 {
            let area = Rect {
                x: 0,
                y: 0,
                width,
                height: 40,
            };
            let row: Vec<Rect> = (2..5)
                .map(|index| place_of(&dashboard, index, area))
                .collect();
            assert_eq!(row[0].x, 0, "The first panel must start at the left edge.");
            assert_eq!(
                row[0].x + row[0].width,
                row[1].x,
                "The second panel must start where the first one ends. {width}"
            );
            assert_eq!(
                row[1].x + row[1].width,
                row[2].x,
                "The third panel must start where the second one ends. {width}"
            );
            assert_eq!(
                row[2].x + row[2].width,
                width,
                "The third panel must end at the right edge. {width}"
            );
        }
    }

    /// Returns `true` if the renderer wrote a cell inside this place.
    ///
    /// The function compares the buffer that the renderer wrote against a
    /// buffer that holds nothing. The renderer writes no cell of the place of a
    /// panel that it drops, so the two buffers agree there.
    fn holds_a_cell(drawn: &Buffer, empty: &Buffer, place: Rect) -> bool {
        for y in place.y..place.y.saturating_add(place.height) {
            for x in place.x..place.x.saturating_add(place.width) {
                if drawn[(x, y)] != empty[(x, y)] {
                    return true;
                }
            }
        }
        false
    }

    /// A program reads [`DashboardView::dropped_panels`] and writes the count
    /// into a row that a person reads. The count must therefore hold the panels
    /// that [`DashboardView::render`] leaves empty, at every size of a
    /// terminal.
    #[test]
    fn the_count_of_the_dropped_panels_holds_the_panels_that_the_renderer_leaves_empty() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let view = DashboardView::default();
        let snapshot = Snapshot::default();
        for width in [0_u16, 1, 3, 8, 11, 24, 47, 80, 130] {
            for height in 0..=42_u16 {
                let area = Rect {
                    x: 0,
                    y: 0,
                    width,
                    height,
                };
                let empty = Buffer::empty(area);
                let mut drawn = Buffer::empty(area);
                view.render(&dashboard, &snapshot, area, &mut drawn);
                let left_empty = (0..dashboard.panels.len())
                    .filter(|index| {
                        let place = place_of(&dashboard, *index, area);
                        !holds_a_cell(&drawn, &empty, place)
                    })
                    .count();
                assert_eq!(
                    view.dropped_panels(&dashboard, &snapshot, area),
                    left_empty,
                    "A terminal of {width} cells by {height} cells."
                );
            }
        }
    }

    /// The renderer drops a panel that holds under 3 cells in each direction.
    /// [`DashboardView::dropped_panels`] must count exactly those panels, and
    /// the count must hold for an area that does not start at the first cell.
    #[test]
    fn the_count_of_the_dropped_panels_holds_the_panels_that_are_under_three_cells() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let view = DashboardView::default();
        for width in 0..=130_u16 {
            for height in 0..=42_u16 {
                let area = Rect {
                    x: 7,
                    y: 5,
                    width,
                    height,
                };
                let small = (0..dashboard.panels.len())
                    .filter(|index| {
                        let place = place_of(&dashboard, *index, area);
                        place.width < 3 || place.height < 3
                    })
                    .count();
                assert_eq!(
                    view.dropped_panels(&dashboard, &Snapshot::default(), area),
                    small,
                    "A terminal of {width} cells by {height} cells."
                );
            }
        }
    }

    /// Returns the text that a buffer holds, one line for each row.
    fn screen_text(buf: &Buffer) -> String {
        (0..buf.area.height)
            .map(|y| {
                (buf.area.x..buf.area.x + buf.area.width)
                    .map(|x| buf[(x, buf.area.y + y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Returns a snapshot of the dashboard of the widths, with this full
    /// screen.
    fn full(dashboard: &Dashboard, full_screen: Option<usize>) -> Snapshot {
        Snapshot {
            full_screen,
            ..Snapshot::loading(dashboard.panels.len(), dashboard.time.clone())
        }
    }

    /// Draws the dashboard of the widths, and returns the buffer.
    fn drawn_with(view: &DashboardView, snapshot: &Snapshot, area: Rect) -> Buffer {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let mut buf = Buffer::empty(area);
        view.render(&dashboard, snapshot, area, &mut buf);
        buf
    }

    /// The full screen draws one panel, and its border holds the four corners
    /// of the area.
    #[test]
    fn the_full_screen_draws_one_panel_on_the_whole_area_and_no_other_title() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let titles: Vec<&str> = dashboard.panels.iter().map(|p| p.title.as_str()).collect();
        for (index, title) in titles.iter().enumerate() {
            let area = Rect::new(3, 1, 80, 24);
            let buf = drawn_with(&DashboardView::new(), &full(&dashboard, Some(index)), area);
            let text = screen_text(&buf);
            assert!(
                text.contains(title),
                "The panel {title:?} must draw. {text}"
            );
            for other in titles.iter().filter(|other| *other != title) {
                assert!(
                    !text.contains(other),
                    "The full screen of {title:?} must not draw {other:?}. {text}"
                );
            }
            for (x, y) in [
                (area.left(), area.top()),
                (area.right() - 1, area.top()),
                (area.left(), area.bottom() - 1),
                (area.right() - 1, area.bottom() - 1),
            ] {
                assert_ne!(
                    buf[(x, y)].symbol(),
                    " ",
                    "The border of {title:?} must reach the corner ({x}, {y}). {text}"
                );
            }
        }
    }

    /// The renderer drops the panel of the full screen only when the whole area
    /// is under 3 cells in a direction. The count then holds that one panel,
    /// and no panel of the dashboard.
    #[test]
    fn the_count_of_the_dropped_panels_on_the_full_screen_counts_the_one_panel() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let view = DashboardView::default();
        for width in 0..=12_u16 {
            for height in 0..=12_u16 {
                let area = Rect::new(2, 2, width, height);
                let expected = usize::from(width < 3 || height < 3);
                assert_eq!(
                    view.dropped_panels(&dashboard, &full(&dashboard, Some(4)), area),
                    expected,
                    "A terminal of {width} cells by {height} cells."
                );
            }
        }
    }

    /// A terminal that is too small for the dashboard still shows one panel on
    /// the whole area. ADR 0139 in `docs/contributor/adr` states the rule.
    #[test]
    fn the_full_screen_draws_a_panel_that_the_dashboard_drops() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let area = Rect::new(0, 0, 40, 5);
        let view = DashboardView::new();
        assert_eq!(
            view.dropped_panels(&dashboard, &full(&dashboard, None), area),
            dashboard.panels.len(),
            "The dashboard must drop every panel on this area."
        );
        let text = screen_text(&drawn_with(&view, &full(&dashboard, Some(1)), area));
        assert!(
            text.contains("narrow"),
            "The full screen must draw the panel. {text}"
        );
        assert_eq!(
            view.dropped_panels(&dashboard, &full(&dashboard, Some(1)), area),
            0
        );
    }

    /// A view that leaves the full screen draws the buffer that it drew before
    /// it entered. ADR 0139 in `docs/contributor/adr` states the rule.
    #[test]
    fn a_view_that_enters_and_leaves_the_full_screen_draws_the_buffer_of_before() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let view = DashboardView::new();
        for (width, height) in [(0, 0), (20, 6), (80, 24), (110, 32), (200, 60)] {
            let area = Rect::new(1, 1, width, height);
            let before = drawn_with(&view, &full(&dashboard, None), area);
            let inside = drawn_with(&view, &full(&dashboard, Some(0)), area);
            let after = drawn_with(&view, &full(&dashboard, None), area);
            assert_eq!(before, after, "The area holds {width} by {height} cells.");
            if width >= 3 && height >= 3 {
                assert_ne!(before, inside, "The area holds {width} by {height} cells.");
            }
        }
    }

    /// The panel of the full screen is the panel that a person selected. It
    /// draws as that panel, also when the program did not move the selection.
    #[test]
    fn the_panel_of_the_full_screen_draws_as_the_selected_panel() {
        let dashboard = Dashboard::from_toml(WIDTHS).expect("The dashboard must be correct.");
        let area = Rect::new(0, 0, 60, 20);
        let mut follows = DashboardView::new();
        follows.select(2);
        assert_eq!(follows.selected(), 2, "The view must take the selection.");
        let behind = DashboardView::new();
        let snapshot = full(&dashboard, Some(2));
        assert_eq!(
            drawn_with(&follows, &snapshot, area),
            drawn_with(&behind, &snapshot, area),
            "The panel must draw as the selected panel in both views."
        );
        let mut elsewhere = DashboardView::new();
        elsewhere.set_focused(false);
        assert_ne!(
            drawn_with(&elsewhere, &snapshot, area),
            drawn_with(&behind, &snapshot, area),
            "A view that does not have the attention selects no panel."
        );
    }
}

#[cfg(test)]
#[path = "group_tests.rs"]
mod group_tests;

#[cfg(test)]
#[path = "sort_tests.rs"]
mod sort_tests;

#[cfg(test)]
#[path = "mouse_tests.rs"]
mod mouse_tests;
