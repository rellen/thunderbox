//! The properties of the layout.
//!
//! A property is a rule that must hold for each input of a kind. The library
//! `proptest` makes the inputs at random, and it makes a failed input smaller
//! before it reports it. ADR 0230 in `docs/contributor/adr` records the rules
//! for the seed and for a failure.
//!
//! Each property states a rule of a record or of the comment of a function. No
//! property computes a place itself.

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::{RngSeed, contextualize_config};
use thunderbox_core::Panel;

use super::*;

/// Returns the settings of each property.
///
/// The seed is fixed, so one commit always tests the same inputs. A failure
/// writes no file. The variables `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
/// replace the count and the seed.
fn settings() -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases: 256,
        rng_seed: RngSeed::Fixed(230),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

/// Returns the text of one panel. A row panel ignores the columns.
fn panel(row: Option<bool>, grid: GridPos) -> String {
    let GridPos { x, y, w, h } = grid;
    match row {
        Some(collapsed) => format!(
            "[[panel]]\ntitle = \"row\"\nkind = \"row\"\ncollapsed = {collapsed}\n\
             grid = {{ x = 0, y = {y}, w = {GRID_COLUMNS}, h = 1 }}\n"
        ),
        None => format!(
            "[[panel]]\ntitle = \"chart\"\nkind = \"timeseries\"\n\
             grid = {{ x = {x}, y = {y}, w = {w}, h = {h} }}\n"
        ),
    }
}

/// Returns the dashboard of some panels, or `None` when the parser rejects it.
fn parse(panels: &[String]) -> Option<Dashboard> {
    Dashboard::from_toml(&format!("title = \"test\"\n{}", panels.concat())).ok()
}

/// A dashboard that the parser accepted. Its `Debug` form writes the place and
/// the state of each panel alone, so a failure is short.
#[derive(Clone)]
struct Board(Dashboard);

impl std::fmt::Debug for Board {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let panels = self.0.panels.iter();
        f.debug_list()
            .entries(panels.map(|panel| (panel.kind, panel.collapsed, panel.grid)))
            .finish()
    }
}

/// Returns a dashboard of up to 7 panels at any place that the parser accepts.
/// Two panels can cover one cell of the grid.
fn any_dashboard() -> impl Strategy<Value = Board> {
    let edge = || select(vec![u16::MAX - 1, u16::MAX]);
    let panel_of = (
        proptest::option::weighted(0.3, any::<bool>()),
        (0..GRID_COLUMNS, any::<Index>()),
        prop_oneof![6 => 0..24_u16, 1 => any::<u16>(), 1 => edge()],
        prop_oneof![6 => 1..8_u16, 1 => 1..=u16::MAX, 1 => edge()],
    );
    vec(panel_of, 0..8).prop_map(|drafts| {
        let mut kept: Vec<String> = Vec::new();
        for (row, (x, width), y, h) in drafts {
            let w = 1 + width.index(usize::from(GRID_COLUMNS - x)) as u16;
            kept.push(panel(row, GridPos { x, y, w, h }));
            if parse(&kept).is_none() {
                kept.pop();
            }
        }
        Board(parse(&kept).expect("The parser accepted each panel."))
    })
}

/// A dashboard whose panels cover no cell of the grid two times.
#[derive(Debug, Clone)]
struct Tiled {
    board: Board,
    /// The position of the row panel that holds each panel.
    owners: Vec<Option<usize>>,
}

/// Returns a dashboard of up to 4 row panels, with the panels of each one in
/// bands. A band is a set of panels that start at one row of the grid.
///
/// The columns and the rows between the panels can be empty. The file can hold
/// the panels in any order. The list of the order has room for the 84 panels of
/// the largest dashboard.
fn tiled() -> impl Strategy<Value = Tiled> {
    let height = prop_oneof![12 => 1..12_u16, 1 => 1..3_000_u16];
    // Each column of a band holds no panel, one panel, or two panels with one
    // above the other.
    let band = (
        prop_oneof![3 => Just(0), 1 => 1..4_u16],
        height,
        vec(1..GRID_COLUMNS, 0..4),
        vec((0..6_u8, any::<Index>()), 4),
    );
    let section = (any::<bool>(), vec(band, 0..3));
    (vec(section, 1..6), vec(any::<u8>(), 84)).prop_map(|(sections, order)| {
        let mut drafts: Vec<(Option<bool>, GridPos, usize)> = Vec::new();
        let mut y = 0;
        for (number, (collapsed, bands)) in sections.into_iter().enumerate() {
            // The panels of the first section stand above the first row panel.
            if number > 0 {
                let line = GridPos {
                    x: 0,
                    y,
                    w: GRID_COLUMNS,
                    h: 1,
                };
                drafts.push((Some(collapsed), line, number));
                y += 1;
            }
            for (gap, h, mut cuts, columns) in bands {
                y += gap;
                cuts.extend([0, GRID_COLUMNS]);
                cuts.sort_unstable();
                cuts.dedup();
                for (pair, (form, split)) in cuts.windows(2).zip(columns) {
                    let (x, w) = (pair[0], pair[1] - pair[0]);
                    let upper = 1 + split.index(usize::from(h)) as u16;
                    match form {
                        0 => {}
                        1 if upper < h => {
                            let below = GridPos {
                                x,
                                y: y + upper,
                                w,
                                h: h - upper,
                            };
                            drafts.push((None, GridPos { x, y, w, h: upper }, number));
                            drafts.push((None, below, number));
                        }
                        _ => drafts.push((None, GridPos { x, y, w, h }, number)),
                    }
                }
                y += h;
            }
        }
        let mut keyed: Vec<_> = drafts.into_iter().zip(order).collect();
        keyed.sort_by_key(|(_, key)| *key);
        let drafts: Vec<_> = keyed.into_iter().map(|(draft, _)| draft).collect();
        let texts: Vec<String> = drafts
            .iter()
            .map(|(row, grid, _)| panel(*row, *grid))
            .collect();
        let row_of = |number: usize| {
            drafts
                .iter()
                .position(|(row, _, other)| row.is_some() && *other == number)
        };
        Tiled {
            board: Board(parse(&texts).expect("The parser must accept a tiled dashboard.")),
            owners: drafts
                .iter()
                .map(|(row, _, number)| row.map_or_else(|| row_of(*number), |_| None))
                .collect(),
        }
    })
}

/// Returns an area: none, a small one, the size of a terminal, or any size.
fn area() -> impl Strategy<Value = Rect> {
    let start = || prop_oneof![3 => 0..10_u16, 1 => any::<u16>()];
    let size =
        || prop_oneof![2 => 0..6_u16, 6 => 0..250_u16, 1 => any::<u16>(), 1 => Just(u16::MAX)];
    (start(), start(), size(), size()).prop_map(|(x, y, w, h)| Rect::new(x, y, w, h))
}

/// Returns `true` when no cell of the area is outside the other area.
fn is_inside(place: Rect, area: Rect) -> bool {
    place.x >= area.x
        && place.y >= area.y
        && place.right() <= area.right()
        && place.bottom() <= area.bottom()
}

/// Returns each pair of panels that both take a place, with the places.
fn pairs<'a>(
    dashboard: &'a Dashboard,
    placed: &'a [Option<Rect>],
) -> impl Iterator<Item = ((&'a Panel, Rect), (&'a Panel, Rect))> {
    let shown = move || {
        dashboard
            .panels
            .iter()
            .zip(placed)
            .filter_map(|(panel, place)| Some((panel, (*place)?)))
    };
    shown().enumerate().flat_map(move |(i, one)| {
        shown()
            .enumerate()
            .filter(move |(j, _)| *j != i)
            .map(move |(_, other)| (one, other))
    })
}

proptest! {
    #![proptest_config(settings())]

    /// Each place is inside the area, for each dashboard that the parser accepts
    /// and for each area. Each panel has one entry, and the start of the area
    /// moves each place by the same distance.
    #[test]
    fn each_place_of_any_dashboard_is_inside_the_area(
        Board(dash) in any_dashboard(),
        area in area(),
    ) {
        let collapsed = CollapsedRows::of(&dash);
        let placed = places(&dash, &collapsed, area);
        prop_assert_eq!(placed.len(), dash.panels.len());
        let origin = Rect::new(0, 0, area.width, area.height);
        for (place, at_origin) in placed.iter().zip(places(&dash, &collapsed, origin)) {
            if let Some(place) = place {
                prop_assert!(is_inside(*place, area), "{place:?} is not inside {area:?}.");
            }
            let moved = at_origin.map(|p| Rect { x: p.x + area.x, y: p.y + area.y, ..p });
            prop_assert_eq!(*place, moved);
        }
    }

    /// The parser rejects a panel that crosses the line of a row panel, so no
    /// place covers the line of a row panel. ADR 0050 in `docs/contributor/adr`
    /// states the rule.
    #[test]
    fn no_place_covers_the_line_of_a_row_panel(Board(dash) in any_dashboard(), area in area()) {
        let placed = places(&dash, &CollapsedRows::of(&dash), area);
        for ((one, line), (other, place)) in pairs(&dash, &placed) {
            prop_assert!(
                one.kind != PanelKind::Row || !line.intersects(place),
                "{:?} covers {line:?}, the line of a row panel at y = {}.", other.grid, one.grid.y
            );
        }
    }

    /// Two panels that touch on the grid touch on the screen. Two panels that
    /// share no cell of the grid share no cell of the screen.
    #[test]
    fn the_panels_touch_with_no_gap_and_no_overlap(tiled in tiled(), area in area()) {
        let dash = &tiled.board.0;
        let placed = places(dash, &CollapsedRows::of(dash), area);
        for ((one, a), (other, b)) in pairs(dash, &placed) {
            let (g, o) = (one.grid, other.grid);
            prop_assert!(!a.intersects(b), "{g:?} at {a:?} covers {o:?} at {b:?}.");
            if g.x + g.w == o.x {
                prop_assert_eq!(a.right(), b.x, "{:?} touches {:?} on the grid.", g, o);
            }
            if g.y + g.h == o.y {
                prop_assert_eq!(a.bottom(), b.y, "{:?} touches {:?} on the grid.", g, o);
            }
            if g.x == o.x {
                prop_assert_eq!(a.x, b.x);
            }
            if g.y == o.y {
                prop_assert_eq!(a.y, b.y);
            }
        }
    }

    /// Two panels of one size on the grid differ by one cell or less on the
    /// screen. The width of a panel is its share of the area, and so is the
    /// height when the dashboard holds no row panel.
    #[test]
    fn each_panel_takes_its_share_of_the_area(tiled in tiled(), area in area()) {
        let dash = &tiled.board.0;
        let placed = places(dash, &CollapsedRows::of(dash), area);
        let data = |panel: &Panel| panel.kind != PanelKind::Row;
        for ((one, a), (other, b)) in pairs(dash, &placed) {
            if one.grid.w == other.grid.w {
                prop_assert!(a.width.abs_diff(b.width) <= 1, "{a:?} {b:?}");
            }
            if one.grid.h == other.grid.h && data(one) && data(other) {
                prop_assert!(a.height.abs_diff(b.height) <= 1, "{a:?} {b:?}");
            }
        }
        // The share is exact, and a place holds whole cells. The two differ by
        // less than one cell.
        let near = |cells: u16, part: u16, whole: u16, span: u16| {
            let cells = u32::from(cells) * u32::from(whole);
            cells.abs_diff(u32::from(part) * u32::from(span)) < u32::from(whole)
        };
        let no_rows = dash.panels.iter().all(data);
        for (panel, place) in dash.panels.iter().zip(&placed) {
            let (g, Some(place)) = (panel.grid, place) else { continue };
            prop_assert!(near(place.width, g.w, GRID_COLUMNS, area.width), "{g:?} {place:?}");
            prop_assert!(
                !no_rows || near(place.height, g.h, rows_of_grid(dash), area.height),
                "{g:?} {place:?}"
            );
        }
    }

    /// A row panel takes one line, over the whole width. An area with fewer
    /// lines than row panels gives no line to the last row panels, and no
    /// height to each other panel. ADR 0051 in `docs/contributor/adr` states
    /// the rule.
    #[test]
    fn each_row_panel_takes_one_line_while_a_line_remains(tiled in tiled(), area in area()) {
        let dash = &tiled.board.0;
        let placed = places(dash, &CollapsedRows::of(dash), area);
        let mut rows: Vec<(u16, Rect)> = Vec::new();
        let mut others: Vec<Rect> = Vec::new();
        for (panel, place) in dash.panels.iter().zip(&placed) {
            match place {
                Some(place) if panel.kind == PanelKind::Row => rows.push((panel.grid.y, *place)),
                Some(place) => others.push(*place),
                None => prop_assert!(panel.kind != PanelKind::Row, "A row panel never hides."),
            }
        }
        rows.sort_by_key(|(y, _)| *y);
        for (number, (_, line)) in rows.iter().enumerate() {
            prop_assert_eq!(line.height, u16::from(number < usize::from(area.height)));
            prop_assert_eq!((line.x, line.width), (area.x, area.width));
        }
        if rows.len() >= usize::from(area.height) {
            prop_assert!(others.iter().all(|place| place.height == 0), "{others:?}");
        }
    }

    /// A collapsed row panel hides the panels that it holds, and no other panel.
    /// The panels that remain reach the bottom of the area.
    #[test]
    fn a_collapse_hides_the_panels_of_its_row_and_the_others_fill_the_area(
        tiled in tiled(),
        area in area(),
    ) {
        let dash = &tiled.board.0;
        let placed = places(dash, &CollapsedRows::of(dash), area);
        for (owner, place) in tiled.owners.iter().zip(&placed) {
            let hides = owner.is_some_and(|row| dash.panels[row].collapsed == Some(true));
            prop_assert_eq!(place.is_none(), hides);
        }
        let shown = || dash.panels.iter().zip(&placed).filter_map(|(p, place)| Some((p, (*place)?)));
        if shown().any(|(panel, _)| panel.kind != PanelKind::Row) {
            let lowest = shown().max_by_key(|(panel, _)| panel.grid.y + panel.grid.h);
            prop_assert_eq!(lowest.map(|(_, place)| place.bottom()), Some(area.bottom()));
        }
    }

    /// A collapse gives its rows to the panels that remain. The panels below it
    /// move up or stay, and each panel grows or stays. A place holds whole
    /// lines, so one panel can lose one line. ADR 0051 in
    /// `docs/contributor/adr` states the rule.
    #[test]
    fn a_collapse_moves_the_panels_below_it_up(
        tiled in tiled(),
        area in area(),
        which in any::<Index>(),
    ) {
        let dash = &tiled.board.0;
        let rows: Vec<usize> = (0..dash.panels.len())
            .filter(|index| dash.panels[*index].kind == PanelKind::Row)
            .collect();
        if rows.is_empty() {
            return Ok(());
        }
        let row = rows[which.index(rows.len())];
        let mut open = CollapsedRows::of(dash);
        if open.contains(row) {
            open.toggle(row);
        }
        let mut closed = open.clone();
        closed.toggle(row);
        prop_assert!(closed.contains(row) && !open.contains(row));
        let before = places(dash, &open, area);
        let after = places(dash, &closed, area);
        for ((panel, before), after) in dash.panels.iter().zip(before).zip(after) {
            let (Some(before), Some(after)) = (before, after) else { continue };
            prop_assert!(after.height + 1 >= before.height, "{before:?} {after:?}");
            if panel.grid.y > dash.panels[row].grid.y {
                prop_assert!(after.y <= before.y, "{before:?} {after:?}");
            }
        }
    }

    /// The panel of the full screen takes the whole area, and no other panel
    /// takes a place. A row panel and a position with no panel give the places
    /// of the dashboard. ADR 0139 in `docs/contributor/adr` states the rule.
    #[test]
    fn the_full_screen_shows_one_panel_or_the_dashboard(
        Board(dash) in any_dashboard(),
        area in area(),
        full in 0..10_usize,
    ) {
        let state = CollapsedRows::of(&dash);
        let placed = places_of_screen(&dash, &state, Some(full), area);
        if dash.panels.get(full).is_some_and(|panel| panel.kind != PanelKind::Row) {
            prop_assert_eq!(placed.len(), dash.panels.len());
            for (index, place) in placed.into_iter().enumerate() {
                prop_assert_eq!(place, (index == full).then_some(area));
            }
        } else {
            prop_assert_eq!(placed, places(&dash, &state, area));
        }
    }
}
