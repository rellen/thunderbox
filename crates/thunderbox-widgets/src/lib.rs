//! The panel renderers of thunderbox.
//!
//! This crate is the smaller of the two ways to put thunderbox inside another
//! program. A program that already holds its own data can draw a thunderbox panel
//! with this crate alone. The program does not need a terminal backend, an
//! async runtime, or any part of thunderbox that runs a query. This crate depends
//! only on `ratatui-core` and `ratatui-widgets`.
//!
//! ```no_run
//! # use thunderbox_widgets::{PanelData, PanelOptions, Theme, TimeSeriesPanel};
//! # let (frames, theme, area, buf) = (vec![], Theme::default(),
//! #     ratatui_core::layout::Rect::ZERO,
//! #     &mut ratatui_core::buffer::Buffer::empty(ratatui_core::layout::Rect::ZERO));
//! use ratatui_core::widgets::Widget;
//! TimeSeriesPanel::new("CPU", PanelData::Frames(&frames), &theme).render(area, buf);
//! ```
//!
//! # The panels
//!
//! Each panel takes a title, the data, and a theme. Each panel also takes a
//! [`PanelOptions`] value. A grid panel takes it for each value part, and a
//! strip panel takes it for each chart. That value states the unit, the number
//! of decimal places, the scale, the short form, the range of a meter, the
//! thresholds, and the gradient.
//!
//! - [`TimeSeriesPanel`] draws one or more values against time.
//! - [`StatPanel`] draws one large number for each series.
//! - [`GaugePanel`] draws one value against a range, as a meter.
//! - [`BarGaugePanel`] draws one bar for each series, against a range.
//! - [`GridPanel`] draws one cell of small parts for each value of a label, for
//!   example one row of charts for each core of a processor.
//! - [`StripPanel`] draws several charts of values against time, one above the
//!   other, inside one border. The line of the value axis of every chart
//!   stands in one column.
//! - [`SheetPanel`] draws a sheet of rows and columns. It has two row rules,
//!   and each rule has its own name:
//!   - [`TablePanel`] draws the columns of the frames, as rows and columns.
//!   - [`TopPanel`] draws a list of rows in order by one column, with the
//!     largest value first. The program `top` shows the processes of a
//!     machine in this form.
//!
//! [`RowPanel`] draws the line of a row panel. A row panel shows no data, so
//! that renderer takes a title and a theme alone.
//!
//! # The clock of a panel
//!
//! A time series panel, a strip panel, a table panel, and a top panel each
//! write a time of day. Each of the four holds a method `clock` that takes a
//! [`ClockZone`]. The default is the clock of Coordinated Universal Time. A
//! program gives [`ClockZone::Local`] a [`Zone`] to show a local time. This
//! crate reads no zone of a machine, and it holds no library for time zones.
//! ADR 0137 in `docs/contributor/adr` states the rule.
//!
//! # The area of a panel
//!
//! A caller can give a panel any area. The area can reach past the buffer, and
//! the buffer can start away from the origin. Each panel draws only inside the
//! intersection of the area and the buffer. It draws there exactly what it draws
//! when the caller gives it that intersection, and it panics for no area. Each
//! panel asks [`draws_a_panel`] about the intersection, and not about the area.
//! ADR 0070 in `docs/contributor/adr` states this rule.

#![forbid(unsafe_code)]

mod axis;
mod bands;
mod bar;
mod bargauge;
#[cfg(test)]
mod cell_colour_tests;
mod cells;
mod cellvalue;
mod clock;
mod diverging;
mod gauge;
mod grid;
mod legend;
mod linemarker;
mod marker;
mod menu;
mod order;
mod panel;
#[cfg(test)]
mod panel_properties;
mod plan;
mod row;
mod scroll;
mod sheet_panel;
mod smallchart;
mod stat;
mod strip;
mod table;
mod theme;
mod timecolumns;
mod timeseries;
mod top;
#[cfg(test)]
mod unit_color_tests;
mod value;

pub use bargauge::BarGaugePanel;
pub use clock::{ClockZone, FixedZone, Zone};
pub use gauge::GaugePanel;
pub use grid::{GridBorder, GridLimit, GridOrder, GridPanel, GridPart};
pub use marker::Marker;
pub use menu::{GroupMenu, group_title};
pub use order::{RowOrder, SortStep};
pub use panel::{LOADING, NO_DATA, PanelOptions, draws_a_panel};
pub use row::RowPanel;
pub use scroll::{BarPart, RowPlace, Scroll, WHEEL_ROWS};
pub use sheet_panel::{Ranked, Recent, SheetPanel, TablePanel, TopPanel};
pub use stat::StatPanel;
pub use strip::{EmptyChart, StripChart, StripPanel};
pub use theme::Theme;
pub use timeseries::{KeptEnds, TimeLabels, TimeSeriesPanel, last_value};
pub use value::{
    MISSING, NumberFormat, format_clock, format_from_now, format_held_window,
    format_held_window_short, format_time, format_value, format_window,
};

use thunderbox_core::Frame;

/// The data that a panel shows at this moment.
///
/// An error from a data source belongs to one panel. It never stops the
/// dashboard. One query that returns an error therefore changes one panel, and
/// every other panel continues to draw.
#[derive(Debug, Clone, Copy)]
pub enum PanelData<'a> {
    /// The data source has not answered the query yet.
    Loading,
    /// The data source answered the query.
    Frames(&'a [Frame]),
    /// The data source returned an error. The text explains the error.
    Error(&'a str),
}

/// A second name for `ratatui_core`.
///
/// A program that holds a thunderbox panel can read the version of ratatui that
/// thunderbox uses from this name. The program therefore does not need to state
/// that version a second time.
pub use ratatui_core;
