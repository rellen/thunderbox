//! The events of the mouse, and the place of the rows of a table panel or a
//! top panel.
//!
//! A program passes each event of the mouse to
//! [`DashboardView::handle_mouse`]. A click selects a panel, and the wheel
//! moves the rows of a table panel or a top panel. The scroll bar of such a
//! panel takes a click and a drag. ADR 0194 in `docs/contributor/adr` records
//! the rules.

use std::sync::{Mutex, PoisonError};

use ratatui_core::layout::{Position, Rect};
use thunderbox_core::{Dashboard, PanelKind};
use thunderbox_widgets::{BarPart, RowPlace, Scroll, WHEEL_ROWS, draws_a_panel};

use super::{Consumed, DashboardView, draws_a_row, scrolls};
use crate::Snapshot;
use crate::grid::places_of_screen;

/// An event of the mouse that a program passes to thunderbox.
///
/// This type holds no dependency on a terminal backend. A program converts
/// its own event into this one, as it does for [`super::Key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mouse {
    /// What the mouse did.
    pub kind: MouseKind,
    /// The column of the cell under the pointer, from 0 at the left of the
    /// screen.
    pub column: u16,
    /// The row of the cell under the pointer, from 0 at the top of the
    /// screen.
    pub row: u16,
}

/// What the mouse did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    /// A person pressed the left button.
    Press,
    /// The pointer moved while a person held the left button.
    Drag,
    /// A person released the left button.
    Release,
    /// The wheel moved one step up, away from the person.
    WheelUp,
    /// The wheel moved one step down, toward the person.
    WheelDown,
    /// An event that thunderbox does not name: a move with no button, another
    /// button, or a wheel that moves to the side.
    Other,
}

/// The drag of the thumb of a scroll bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Drag {
    /// The position of the panel whose thumb the person holds.
    panel: usize,
    /// The cell of the thumb that the press took, from 0 at the top of the
    /// thumb.
    grab: u16,
}

/// The area of the last call of [`DashboardView::render`].
///
/// `render` takes `&self`, so the area sits behind a lock, as the ends of the
/// axes do. The lock keeps the view `Send` and `Sync`. A clone of the view
/// copies the area.
#[derive(Debug, Default)]
pub(super) struct LastArea(Mutex<Option<Rect>>);

impl Clone for LastArea {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.get()))
    }
}

impl LastArea {
    /// Returns the area, or `None` before the first call of `render`.
    pub(super) fn get(&self) -> Option<Rect> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the area of this call of `render`.
    pub(super) fn set(&self, area: Rect) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(area);
    }
}

impl DashboardView {
    /// Returns the place of the view of the rows of the panel at this
    /// position.
    ///
    /// The value [`RowPlace::Follow`] is the default place. A table panel in
    /// the order of the data then shows its last rows, and a top panel shows
    /// the first rows of its order. ADR 0194 in `docs/contributor/adr`
    /// records the rules.
    pub fn row_place(&self, panel: usize) -> RowPlace {
        self.rows.get(&panel).copied().unwrap_or_default()
    }

    /// Sets the place of the view of the rows of the panel at this position.
    ///
    /// A program can call this method to start a panel at a place of its own
    /// choice. The view keeps each place in memory alone. The keys `PgUp`,
    /// `PgDn`, `Home`, and `End`, the wheel, and the scroll bar change it. A
    /// new order of the sort returns it to [`RowPlace::Follow`].
    pub fn set_row_place(&mut self, panel: usize, place: RowPlace) {
        match place {
            RowPlace::Follow => {
                self.rows.remove(&panel);
            }
            held => {
                self.rows.insert(panel, held);
            }
        }
    }

    /// Reads an event of the mouse, and reports whether it changed the view.
    ///
    /// The view finds the panel under the pointer in the area of the last
    /// call of [`DashboardView::render`]. Before the first call, the method
    /// does nothing.
    ///
    /// - A press of the left button on a panel selects that panel, as the key
    ///   `Tab` does.
    /// - A press on the scroll bar of a table panel or a top panel moves its
    ///   rows. The button `▲` moves them up by one row, and the button `▼`
    ///   moves them down by one row. The track above the thumb moves them up
    ///   by one page, and the track below the thumb moves them down by one
    ///   page. A press on the thumb starts a drag.
    /// - A drag moves the thumb under the pointer, and the rows follow it.
    ///   The drag continues outside the panel, until the release of the button.
    /// - The wheel moves the rows of the table panel or the top panel under
    ///   the pointer by [`WHEEL_ROWS`] rows for each step. The panel need not
    ///   be the selected panel. The wheel over any other panel does
    ///   nothing.
    ///
    /// The method returns [`Consumed::Yes`] only when the event changed what
    /// the view draws: the selection, or the place of the rows of a panel.
    /// A program can then draw a frame for that event alone. Every other
    /// event returns [`Consumed::No`]. These are such events:
    ///
    /// - a move of the pointer, and a release;
    /// - a press on the thumb of the selected panel;
    /// - a step of the wheel at the end of the rows;
    /// - an event outside every panel.
    ///
    /// The method uses no event while the dashboard does not have the
    /// attention of the person. It also uses no event while the menu of the
    /// groups is open. ADR 0194 in `docs/contributor/adr` records the rules.
    pub fn handle_mouse(
        &mut self,
        mouse: Mouse,
        dashboard: &Dashboard,
        snapshot: &Snapshot,
    ) -> Consumed {
        if !self.focused || self.menu.is_some() {
            self.drag = None;
            return Consumed::No;
        }
        let changed = match mouse.kind {
            MouseKind::Other => false,
            MouseKind::Release => {
                self.drag = None;
                false
            }
            MouseKind::Drag => self.drag_thumb(mouse, dashboard, snapshot),
            MouseKind::WheelUp | MouseKind::WheelDown => {
                let scroll = if mouse.kind == MouseKind::WheelUp {
                    Scroll::Up(WHEEL_ROWS)
                } else {
                    Scroll::Down(WHEEL_ROWS)
                };
                match self.panel_at(mouse, dashboard, snapshot) {
                    Some((index, place)) if dashboard.panels.get(index).is_some_and(scrolls) => {
                        self.scroll(index, scroll, place, dashboard, snapshot)
                    }
                    _ => false,
                }
            }
            MouseKind::Press => self.press(mouse, dashboard, snapshot),
        };
        if changed { Consumed::Yes } else { Consumed::No }
    }

    /// Applies a press of the left button, and returns `true` when it
    /// changed the selection or the place of the rows.
    fn press(&mut self, mouse: Mouse, dashboard: &Dashboard, snapshot: &Snapshot) -> bool {
        self.drag = None;
        let Some((index, place)) = self.panel_at(mouse, dashboard, snapshot) else {
            return false;
        };
        let selected = self.selected != index;
        self.selected = index;
        let Some(panel) = dashboard.panels.get(index).filter(|panel| scrolls(panel)) else {
            return selected;
        };
        let data = self.data(index, snapshot);
        let part = match panel.kind {
            PanelKind::Table => {
                self.table_of(panel, index, data)
                    .bar_part(place, mouse.column, mouse.row)
            }
            _ => self
                .top_of(panel, index, data)
                .bar_part(place, mouse.column, mouse.row),
        };
        let scroll = match part {
            Some(BarPart::Up) => Scroll::Up(1),
            Some(BarPart::Down) => Scroll::Down(1),
            Some(BarPart::Above) => Scroll::PageUp,
            Some(BarPart::Below) => Scroll::PageDown,
            Some(BarPart::Thumb { grab }) => {
                self.drag = Some(Drag { panel: index, grab });
                return selected;
            }
            None => return selected,
        };
        self.scroll(index, scroll, place, dashboard, snapshot) || selected
    }

    /// Moves the thumb of the drag under the pointer, and returns `true` when
    /// the place of the rows changed.
    fn drag_thumb(&mut self, mouse: Mouse, dashboard: &Dashboard, snapshot: &Snapshot) -> bool {
        let Some(drag) = self.drag else {
            return false;
        };
        let Some(place) = self.place_of(drag.panel, dashboard, snapshot) else {
            return false;
        };
        let scroll = Scroll::Thumb {
            row: mouse.row,
            grab: drag.grab,
        };
        self.scroll(drag.panel, scroll, place, dashboard, snapshot)
    }

    /// Returns the position and the place of the panel that the screen
    /// draws under the pointer.
    ///
    /// A panel that the renderer drops draws nothing, so the pointer never
    /// finds it.
    fn panel_at(
        &self,
        mouse: Mouse,
        dashboard: &Dashboard,
        snapshot: &Snapshot,
    ) -> Option<(usize, Rect)> {
        let area = self.area.get()?;
        let point = Position::new(mouse.column, mouse.row);
        places_of_screen(dashboard, &snapshot.collapsed, snapshot.full_screen, area)
            .into_iter()
            .zip(&dashboard.panels)
            .enumerate()
            .find_map(|(index, (place, panel))| {
                let place = place?;
                let draws = if panel.kind == PanelKind::Row {
                    draws_a_row(place)
                } else {
                    draws_a_panel(place.as_size())
                };
                (draws && place.contains(point)).then_some((index, place))
            })
    }

    /// Returns the place of the panel at this position, in the area of the
    /// last call of `render`.
    pub(super) fn place_of(
        &self,
        index: usize,
        dashboard: &Dashboard,
        snapshot: &Snapshot,
    ) -> Option<Rect> {
        let area = self.area.get()?;
        places_of_screen(dashboard, &snapshot.collapsed, snapshot.full_screen, area)
            .get(index)
            .copied()
            .flatten()
    }

    /// Applies one move to the rows of the panel at `index`, which stands in
    /// `place`. Returns `true` when the place of the rows changed.
    pub(super) fn scroll(
        &mut self,
        index: usize,
        scroll: Scroll,
        place: Rect,
        dashboard: &Dashboard,
        snapshot: &Snapshot,
    ) -> bool {
        let Some(panel) = dashboard.panels.get(index) else {
            return false;
        };
        let data = self.data(index, snapshot);
        let next = match panel.kind {
            PanelKind::Table => self.table_of(panel, index, data).place_after(scroll, place),
            PanelKind::Top => self.top_of(panel, index, data).place_after(scroll, place),
            _ => None,
        };
        match next {
            Some(next) if next != self.row_place(index) => {
                self.set_row_place(index, next);
                true
            }
            _ => false,
        }
    }
}
