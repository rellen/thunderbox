//! The core types of thunderbox.
//!
//! This crate depends on no user interface library and on no async runtime. An
//! async runtime is a library that runs concurrent tasks. This crate holds the
//! words that every other crate uses:
//!
//! - [`Frame`] is the data that a data source returns.
//! - [`Query`] is the question that a data source answers.
//! - [`Dashboard`] is the document that states what to draw.
//! - [`legend`] holds the rule that names a series.
//! - [`variable`] holds the rule that puts a selected value into a query.
//! - [`TimeGrid`] is a grid of time that does not move with a window.

#![forbid(unsafe_code)]

mod dashboard;
mod error;
mod frame;
mod gradient;
pub mod group;
mod input;
pub mod legend;
mod lift;
mod marker;
mod query;
mod range_steps;
mod reduce;
mod scale;
mod strip;
pub(crate) mod time;
mod timegrid;
pub mod variable;

pub use dashboard::{
    Align, BarHeight, ChartAxis, ChartLegend, Clock, Dashboard, GRID_COLUMNS, GridBorder,
    GridOrder, GridPos, LabelAlign, Limit, MAX_LABEL_WIDTH, MAX_TITLE_PADDING_CHARS, Panel,
    PanelKind, Part, PartKind, SourceDecl, StepWidth, Target, TimeLabelPlace, TitleBarLine,
    TitlePadding, UNITS, Variable,
};
pub use error::{Error, Result};
pub use frame::{Field, FieldConfig, Frame, Threshold, Values};
pub use gradient::{AxisGradient, COLOR_NAMES, Gradient, GradientColor};
pub use input::{BITS_IN_A_BYTE, INPUT_UNITS, InputUnit};
pub use lift::{DEFAULT_LIFT_HIGH, DEFAULT_LIFT_LOW, LIFT_MOVES, LIFT_TOP_ROWS, Lift};
pub use marker::Marker;
pub use query::{Query, QueryRequest, SourceUid, max_data_points};
pub use range_steps::{DEFAULT_RANGE_STEPS, RangeSteps};
pub use reduce::Reduce;
pub use scale::Scale;
pub use strip::{ChartFields, EmptyChart, StripChart};
pub use time::{
    MAX_SPAN_MS, MIN_SPAN_MS, RelativeTime, TimeRange, TimeWindow, Timestamp, now_ms,
    parse_duration_ms,
};
pub use timegrid::TimeGrid;
