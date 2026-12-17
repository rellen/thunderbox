//! The panel that draws a sheet, which is a list of rows and columns, in a
//! border.
//!
//! The table panel and the top panel are one struct, [`SheetPanel`]. The two
//! panels hold the same fields and the same builder methods, and they draw the
//! same layout. They differ in one thing only, which is the rule that selects
//! the rows:
//!
//! - The row rule of the table panel keeps the order of the data, and it
//!   shows the last rows that fit. The module `table` holds it.
//! - The row rule of the top panel puts the rows in order by one column, and
//!   it shows the first rows that fit. The module `top` holds it.
//!
//! A type parameter marks the rule, so a method that only one rule can use
//! exists for that rule alone. ADR 0174 in `docs/contributor/adr` records the
//! decision.
//!
//! A person can put the rows of either panel in order by another column with
//! a key. The program keeps the choice, and it gives the choice to
//! [`SheetPanel::choose_sort`]. [`SheetPanel::order_after`] returns the order
//! that the next key chooses. ADR 0188 in `docs/contributor/adr` records the
//! rules.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::text::{Line, Span};
use ratatui_core::widgets::Widget;

use crate::order::{RowOrder, SortStep, step_from};
use crate::panel::{NO_DATA, frames_or_message, panel_block, render_message};
use crate::table::{Counted, Sheet, collect, draw_sheet, dropped_text, headers_of};
use crate::top::{columns_of, home_column, rank};
use crate::{ClockZone, PanelData, PanelOptions, Theme, draws_a_panel};

/// The rows that a row rule selects, and the count of the rows that it drops.
#[derive(Debug, Clone)]
pub(crate) struct Selected {
    /// The rows that fit.
    pub(crate) sheet: Sheet,
    /// The count of the rows that do not fit.
    pub(crate) dropped: usize,
}

/// The mark of the table panel. It is the type parameter of a [`SheetPanel`]
/// that keeps the order of the data and shows the last rows that fit.
#[derive(Debug, Clone, Copy)]
pub struct Recent;

/// The mark of the top panel. It is the type parameter of a [`SheetPanel`]
/// that puts the rows in order by one column and shows the first rows that
/// fit.
#[derive(Debug, Clone, Copy)]
pub struct Ranked;

/// The row rule of a panel.
#[derive(Debug, Clone, Copy)]
enum Rule<'a> {
    /// Keep the order of the data, and show the last rows that fit. A person
    /// can choose a column with a key, and `chosen` then names it. The rows
    /// then follow the order of that column, and the panel shows the first
    /// rows that fit.
    Recent { chosen: Option<&'a str> },
    /// Put the rows in order by the column that `sort` names, or by the first
    /// series when `sort` is `None`. A column that a person chose with a key
    /// wins over both, and `chosen` names it.
    Largest {
        sort: Option<&'a str>,
        chosen: Option<&'a str>,
    },
}

/// A panel that draws a sheet, which is a list of rows and columns.
///
/// Use the type [`TablePanel`] or the type [`TopPanel`]. Each is this struct
/// with one row rule. The panel takes frames. It does not take a data source.
/// A program that already holds its own data can therefore draw this panel,
/// and needs no part of thunderbox that runs a query.
pub struct SheetPanel<'a, K> {
    /// The title that the border shows.
    title: &'a str,
    /// The data that the panel draws at this moment.
    data: PanelData<'a>,
    /// The colours that the panel uses.
    theme: &'a Theme,
    /// The settings that the panel uses to show a number. The top panel uses
    /// them for the column that gives the order.
    options: PanelOptions<'a>,
    /// The row rule of the panel.
    rule: Rule<'a>,
    /// The headers of the columns that stand at the left.
    left: &'a [String],
    /// The number of cells of each column that the dashboard file names.
    widths: Option<&'a BTreeMap<String, u16>>,
    /// The headers of the columns that a key of the sort can select. The
    /// value `None` gives every column.
    sortable: Option<&'a [String]>,
    /// The border changes colour when a person selects the panel.
    focused: bool,
    /// The clock that writes each cell of a time column.
    clock: ClockZone<'a>,
    /// The mark of the row rule.
    kind: PhantomData<K>,
}

/// A panel that draws every value of the frames, as a table of rows and
/// columns.
///
/// The panel shows the last rows that fit, in the order of the data.
pub type TablePanel<'a> = SheetPanel<'a, Recent>;

/// A panel that draws a list of rows in order by one column, with the largest
/// value first.
///
/// The panel takes frames. It does not take a data source. A program that
/// already holds its own data can therefore draw this panel, and needs no part
/// of thunderbox that runs a query.
///
/// # Examples
///
/// ```
/// use ratatui_core::buffer::Buffer;
/// use ratatui_core::layout::Rect;
/// use ratatui_core::widgets::Widget;
/// use thunderbox_core::{Field, Frame, Values};
/// use thunderbox_widgets::{PanelData, Theme, TopPanel};
///
/// let frames = vec![Frame::new(vec![
///     Field {
///         name: "name".into(),
///         values: Values::Str(vec![Some("idle".into()), Some("busy".into())]),
///         ..Default::default()
///     },
///     Field::f64("cpu", vec![Some(1.0), Some(90.0)]),
/// ])];
/// let theme = Theme::default();
/// let area = Rect::new(0, 0, 20, 5);
/// let mut buf = Buffer::empty(area);
/// TopPanel::new("processes", PanelData::Frames(&frames), &theme)
///     .sort_by("cpu")
///     .render(area, &mut buf);
/// // The border takes the first row, and the header takes the second row.
/// let first: String = (0..20).map(|x| buf[(x, 2)].symbol().to_string()).collect();
/// assert!(first.contains("busy"));
/// ```
pub type TopPanel<'a> = SheetPanel<'a, Ranked>;

impl<'a, K> SheetPanel<'a, K> {
    /// Returns a panel with the row rule that `rule` states and the default
    /// settings.
    fn with_rule(title: &'a str, data: PanelData<'a>, theme: &'a Theme, rule: Rule<'a>) -> Self {
        Self {
            title,
            data,
            theme,
            options: PanelOptions::default(),
            rule,
            left: &[],
            widths: None,
            sortable: None,
            focused: false,
            clock: ClockZone::Utc,
            kind: PhantomData,
        }
    }
}

impl<'a> SheetPanel<'a, Recent> {
    /// Returns a panel that uses the default settings.
    pub fn new(title: &'a str, data: PanelData<'a>, theme: &'a Theme) -> Self {
        Self::with_rule(title, data, theme, Rule::Recent { chosen: None })
    }
}

impl<'a> SheetPanel<'a, Ranked> {
    /// Returns a panel that puts its rows in order by its first column of
    /// numbers.
    pub fn new(title: &'a str, data: PanelData<'a>, theme: &'a Theme) -> Self {
        Self::with_rule(
            title,
            data,
            theme,
            Rule::Largest {
                sort: None,
                chosen: None,
            },
        )
    }

    /// Sets the column that puts the rows in order, which is the column of
    /// the dashboard.
    ///
    /// The name is the text that the header of the column shows. A column of
    /// numbers puts the row that holds the largest number first. A time
    /// column puts the newest time first. Every other column puts its text in
    /// the order from A to Z, by the Unicode code points. Two rows that hold the
    /// same value keep the order of the data. A row that holds no value in
    /// that column comes last.
    ///
    /// The settings of [`SheetPanel::options`] describe this column, also
    /// while a key gives the order to another column.
    ///
    /// The panel draws an error in place of the rows when no column shows this
    /// header.
    pub fn sort_by(mut self, column: &'a str) -> Self {
        if let Rule::Largest { chosen, .. } = self.rule {
            self.rule = Rule::Largest {
                sort: Some(column),
                chosen,
            };
        }
        self
    }
}

impl<'a, K> SheetPanel<'a, K> {
    /// Sets the column that a person chose with a key of the sort.
    ///
    /// The name is the text that the header of the column shows. The rows
    /// follow the order of this column, with the rule of
    /// [`TopPanel::sort_by`]. The panel shows the first rows that fit, and a
    /// note at the right of the bottom border counts the rest. The table
    /// panel then leaves the order of the data. A name that no column shows
    /// has no effect: the table panel keeps the order of the data, and the
    /// top panel keeps the column of the dashboard. ADR 0188 in
    /// `docs/contributor/adr` records the rules.
    pub fn choose_sort(mut self, column: &'a str) -> Self {
        self.rule = match self.rule {
            Rule::Recent { .. } => Rule::Recent {
                chosen: Some(column),
            },
            Rule::Largest { sort, .. } => Rule::Largest {
                sort,
                chosen: Some(column),
            },
        };
        self
    }

    /// Limits the columns that a key of the sort can select to the columns
    /// of these headers.
    ///
    /// Each name is the text that the header of a column shows. A panel that
    /// never calls this method lets a key select every column. An empty list
    /// lets a key select no column. A name that no column shows has no
    /// effect. The keys follow the order of the columns on the screen, and
    /// not the order of this list.
    ///
    /// The header of each such column keeps one cell for the arrow of the
    /// order, so no header moves when the order moves.
    pub fn sortable(mut self, headers: &'a [String]) -> Self {
        self.sortable = Some(headers);
        self
    }

    /// Returns `true` when a key of the sort can select the column of this
    /// header.
    fn is_sortable(&self, header: &str) -> bool {
        self.sortable
            .is_none_or(|list| list.iter().any(|name| name == header))
    }

    /// Returns the order that a key of the sort chooses next.
    ///
    /// The key `.` and the key `>` give [`SortStep::Right`]. The key `,` and
    /// the key `<` give [`SortStep::Left`]. The key selects the next sortable
    /// column in its direction, from the column that gives the order now. The
    /// table panel holds one more place, the order of the data. It reaches
    /// that place after its last sortable column and before its first. The
    /// top panel has no such place, so the key goes from its last column to
    /// its first, and the other way.
    ///
    /// The method returns `None` when the panel holds no frames, and when a
    /// key can select no column. The key then changes nothing.
    pub fn order_after(&self, step: SortStep) -> Option<RowOrder> {
        let PanelData::Frames(frames) = self.data else {
            return None;
        };
        let position = |headers: &[String], name: &str| headers.iter().position(|h| h == name);
        let (headers, current, data) = match self.rule {
            Rule::Recent { chosen } => {
                let headers = headers_of(frames);
                let current = chosen.and_then(|name| position(&headers, name));
                (headers, current, true)
            }
            Rule::Largest { sort, chosen } => {
                let (columns, _) = columns_of(frames);
                let home = home_column(&columns, sort).ok().flatten();
                let headers: Vec<String> = columns.into_iter().map(|c| c.text).collect();
                let current = chosen.and_then(|name| position(&headers, name)).or(home);
                (headers, current, false)
            }
        };
        let sortable: Vec<usize> = (0..headers.len())
            .filter(|index| self.is_sortable(&headers[*index]))
            .collect();
        let next = step_from(&sortable, current, data, step)?;
        Some(match next {
            Some(index) => RowOrder::Column(headers[index].clone()),
            None => RowOrder::Data,
        })
    }

    /// Sets the clock that writes each cell of a time column.
    ///
    /// The default is [`ClockZone::Utc`]. A cell holds the form `HH:MM:SS`
    /// on each clock, and the panel writes no name of the clock. ADR 0137 in
    /// `docs/contributor/adr` records the rule.
    pub fn clock(mut self, clock: ClockZone<'a>) -> Self {
        self.clock = clock;
        self
    }

    /// Gives the columns of these headers a fixed width.
    ///
    /// Each key is the text that the header of a column shows, as for
    /// [`SheetPanel::left`]. Each value is the number of cells that the column
    /// takes. An entry here replaces the `width` that the data source states
    /// for the column. The panel takes the first field of a header, as it does
    /// for the other settings of a column. The columns that have no width
    /// share the rest of the panel in equal shares. A name that matches no
    /// header has no effect.
    pub fn widths(mut self, widths: &'a BTreeMap<String, u16>) -> Self {
        self.widths = Some(widths);
        self
    }

    /// Keeps the columns of these headers at the left.
    ///
    /// The panel stands a column of numbers at the right, header and cells.
    /// Each name is the text that the header of a column shows. That text
    /// starts with the name of the frame and a full stop when the table panel
    /// holds a column of more than one frame. The panel stands such a column
    /// at the left, even when it holds numbers. A name that matches no header
    /// has no effect.
    pub fn left(mut self, headers: &'a [String]) -> Self {
        self.left = headers;
        self
    }

    /// Sets the unit, the number of decimal places, and the thresholds or the
    /// gradient.
    ///
    /// The panel reads no step from these settings. It shows every value, and
    /// it turns no column into one number. It reads the `min` and the `max`
    /// for the range of a gradient alone. The top panel applies the settings
    /// to the column that gives the order. Every other column keeps the
    /// settings that its data source states.
    pub fn options(mut self, options: PanelOptions<'a>) -> Self {
        self.options = options;
        self
    }

    /// States whether a person has selected this panel. The border changes
    /// colour when a person selects a panel.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }
}

impl<K> Widget for SheetPanel<'_, K> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl<K> Widget for &SheetPanel<'_, K> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // The panel draws inside the buffer only. ADR 0070 in docs/contributor/adr
        // states this rule for each panel.
        let area = area.intersection(buf.area);
        if !draws_a_panel(area.as_size()) {
            return;
        }

        let block = panel_block(self.title, self.theme, self.focused, area.width);
        let frames = match frames_or_message(self.data, self.theme) {
            Ok(frames) => frames,
            Err((message, style)) => return render_message(block, message, style, area, buf),
        };

        let inner = block.inner(area);
        // The header takes one row. The data takes every other row.
        let limit = usize::from(inner.height).saturating_sub(1);
        let selected = match self.rule {
            Rule::Recent { chosen } => {
                collect(frames, chosen, &self.options, self.theme, limit, self.clock)
            }
            Rule::Largest { sort, chosen } => {
                match rank(
                    frames,
                    sort,
                    chosen,
                    &self.options,
                    self.theme,
                    limit,
                    self.clock,
                ) {
                    Ok(selected) => selected,
                    Err(text) => {
                        return render_message(block, &text, self.theme.error, area, buf);
                    }
                }
            }
        };
        let Some(Selected { mut sheet, dropped }) = selected else {
            return render_message(block, NO_DATA, self.theme.muted, area, buf);
        };
        sheet.keep_left(self.left);
        sheet.mark_sortable(self.sortable);
        if let Some(widths) = self.widths {
            sheet.fix_widths(widths);
        }

        // The note sits at the right of the bottom border, as a bottom title.
        // It leaves the two corners of the border as they are.
        let block = if dropped > 0 {
            let room = area.width.saturating_sub(2);
            let note = dropped_text(dropped, usize::from(room), Counted::Row);
            if note.is_empty() {
                block
            } else {
                block.title_bottom(Line::from(Span::styled(note, self.theme.muted)).right_aligned())
            }
        } else {
            block
        };
        draw_sheet(&sheet, block, self.theme, area, buf);
    }
}

#[cfg(test)]
#[path = "sort_tests.rs"]
mod sort_tests;
