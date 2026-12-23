//! The dashboard runtime of thunderbox.
//!
//! This crate is the larger of the two ways to put thunderbox inside another
//! program. It runs the queries of a dashboard, it refreshes them, and it holds
//! the time range and the state of each panel. The program keeps its terminal,
//! its event loop, and its key bindings.
//!
//! The same type serves the program that runs alone, and another program that
//! holds a thunderbox dashboard. Only the owner of the terminal changes. A
//! server for SSH does not exist yet. ADR 0013 in `docs/contributor/adr` states
//! the plan for it, and that server will use the same type. ADR 0015 and ADR
//! 0016 in `docs/contributor/adr` state the rules that this crate follows.
//!
//! [`time_key`] holds the rule that maps a key to a new time range.
//! [`variable_key`] holds the rule that maps a key to a choice of a variable.
//! [`row_key`] holds the rule that maps a key to the row panel that it
//! collapses or expands. [`full_screen_key`] holds the rule that maps a key to
//! the panel that fills the whole area of the panels. thunderbox consumes no
//! key of these rules, so the program decides which key reaches them. A program
//! that wants another map ignores these functions.
//!
//! The caller gives [`DashboardRuntime::new`] a `Handle` of its own async
//! runtime. That runtime must hold the timer of tokio, because this crate holds
//! each query to a limit and that limit reads the timer. `#[tokio::main]` and
//! `Runtime::new` each build such a runtime, and a caller that builds its own
//! calls `enable_time` or `enable_all` on the builder. That runtime must also
//! run a task on a thread other than the thread that draws. See
//! [`DashboardRuntime::new`] for the reason.
//!
//! [`DashboardView`] holds the group of each time series panel that states the
//! field `group_by`, and the menu that chooses that group. The view consumes the
//! key `Enter` on such a panel, and every key while the menu is open. A program
//! therefore passes each key to [`DashboardView::handle_key`] first while
//! [`DashboardView::menu_is_open`] returns `true`. ADR 0169 in
//! `docs/contributor/adr` states the rules.
//!
//! [`DashboardView`] draws each time of day on the clock that the dashboard
//! file states in its field `clock`. [`LocalZone`] reads the time zone of this
//! machine for a dashboard that states `clock = "local"`. ADR 0137 in
//! `docs/contributor/adr` states the rule.
//!
//! Use [`thunderbox_widgets`] alone when the program already holds its own data.
//! That way needs no async runtime.

#![forbid(unsafe_code)]

mod full_screen;
mod grid;
mod kept;
mod query;
mod row;
mod runtime;
mod snapshot;
mod time;
mod variable;
mod view;
mod zone;

pub use full_screen::full_screen_key;
pub use grid::CollapsedRows;
pub use query::DEFAULT_ANSWER_LIMIT;
pub use row::row_key;
pub use runtime::{AREA_MAX_HOLD, AREA_QUIET_TIME, DashboardRuntime};
pub use snapshot::{PanelState, Snapshot};
pub use time::time_key;
pub use variable::{VariableState, Variables, variable_key};
pub use view::{Consumed, DashboardView, Key, Mouse, MouseKind};
pub use zone::LocalZone;

/// A second name for `thunderbox_widgets`.
///
/// A program that holds a dashboard can read the theme and the marker types
/// from this name.
pub use thunderbox_widgets as widgets;
