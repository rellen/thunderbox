//! Tests of the lift of a top panel.
//!
//! A column that states `lift_by` moves its busy rows up to the top when it
//! gives the order. ADR 0195 in `docs/contributor/adr` records each rule.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, FieldConfig, Frame, Lift, Values};

use crate::{PanelData, SheetPanel, TablePanel, Theme, TopPanel};

/// The names of the eight processes of [`processes`], in the order of the
/// data.
const NAMES: [&str; 8] = [
    "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
];

/// Returns one frame that holds eight processes.
///
/// The column `lazy` puts the rows in the order of [`NAMES`], from 80 down to
/// 10. Each process holds a share of 1 now, except the process `hotel`, which
/// holds `busy`. The column `lazy` names the column `cpu` in its field
/// `lift_by` when `lifts` is `true`.
fn processes(busy: f64, lifts: bool) -> Vec<Frame> {
    let mut cpu = vec![Some(1.0); NAMES.len()];
    cpu[7] = Some(busy);
    vec![Frame::named(
        "processes",
        vec![
            Field {
                name: "name".into(),
                values: Values::Str(NAMES.iter().map(|n| Some((*n).to_string())).collect()),
                ..Default::default()
            },
            Field::f64("cpu", cpu),
            Field::f64(
                "lazy",
                (0..NAMES.len())
                    .map(|i| Some(80.0 - 10.0 * i as f64))
                    .collect(),
            )
            .with_config(FieldConfig {
                lift_by: lifts.then(|| "cpu".to_string()),
                ..Default::default()
            }),
        ],
    )]
}

/// Draws the panel, and returns the names of the processes in the order that
/// the panel drew them. The border takes the first row, and the header takes
/// the second.
fn names_in_order<K>(panel: &SheetPanel<'_, K>, rows: u16) -> Vec<&'static str> {
    let area = Rect::new(0, 0, 40, rows + 3);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    (2..area.height)
        .filter_map(|y| {
            let line: String = (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect();
            NAMES.iter().copied().find(|name| line.contains(name))
        })
        .collect()
}

#[test]
fn a_top_panel_in_the_order_of_a_column_that_states_lift_by_lifts_a_busy_row() {
    let theme = Theme::default();
    let frames = processes(50.0, true);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
    assert_eq!(
        names_in_order(&panel, 8),
        vec![
            "hotel", "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf"
        ],
        "The share 50 of hotel is above the low limit 10, so hotel moves to the top."
    );
}

#[test]
fn the_lift_moves_a_row_that_the_panel_would_drop_into_the_rows_that_fit() {
    let theme = Theme::default();
    let frames = processes(50.0, true);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
    assert_eq!(
        names_in_order(&panel, 3),
        vec!["hotel", "alpha", "bravo"],
        "The panel lifts the rows before it cuts the list to the rows that fit."
    );
}

#[test]
fn a_column_that_states_no_lift_by_gives_the_plain_order() {
    let theme = Theme::default();
    let frames = processes(50.0, false);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
    assert_eq!(names_in_order(&panel, 8), NAMES.to_vec());
}

#[test]
fn a_calm_row_stays_in_the_lazy_order() {
    let theme = Theme::default();
    let frames = processes(9.0, true);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
    assert_eq!(
        names_in_order(&panel, 8),
        NAMES.to_vec(),
        "The share 9 is not above the low limit 10."
    );
}

#[test]
fn a_share_that_is_not_finite_lifts_no_row() {
    let theme = Theme::default();
    for share in [f64::INFINITY, f64::NAN] {
        let frames = processes(share, true);
        let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
        assert_eq!(names_in_order(&panel, 8), NAMES.to_vec(), "{share}");
    }
}

#[test]
fn a_key_that_chooses_the_column_lazy_lifts_the_rows_too() {
    let theme = Theme::default();
    let frames = processes(50.0, true);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("name")
        .choose_sort("lazy");
    assert_eq!(names_in_order(&panel, 8)[0], "hotel");
}

#[test]
fn the_order_of_the_column_name_lifts_no_row() {
    let theme = Theme::default();
    let frames = processes(50.0, true);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("name");
    assert_eq!(
        names_in_order(&panel, 8),
        vec![
            "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel"
        ],
        "The column name states no lift_by, so the order is from A to Z."
    );
}

#[test]
fn the_limits_of_the_panel_replace_the_limits_of_btop() {
    let theme = Theme::default();
    let frames = processes(50.0, true);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("lazy")
        .lift(Lift {
            high: 30.0,
            low: 60.0,
        });
    assert_eq!(
        names_in_order(&panel, 8),
        NAMES.to_vec(),
        "The share 50 is not above the low limit 60."
    );
}

#[test]
fn the_limits_stay_when_the_order_comes_after_them() {
    let theme = Theme::default();
    let frames = processes(50.0, true);
    let limits = Lift {
        high: 30.0,
        low: 60.0,
    };
    let by_sort = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .lift(limits)
        .sort_by("lazy");
    assert_eq!(names_in_order(&by_sort, 8), NAMES.to_vec());
    let by_key = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .lift(limits)
        .choose_sort("lazy");
    assert_eq!(
        names_in_order(&by_key, 8),
        NAMES.to_vec(),
        "The share 50 is not above the low limit 60."
    );
}

#[test]
fn a_lift_by_that_names_no_column_has_no_effect() {
    let theme = Theme::default();
    let mut frames = processes(50.0, true);
    frames[0].fields[2].config.lift_by = Some("load".into());
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
    assert_eq!(names_in_order(&panel, 8), NAMES.to_vec());
}

#[test]
fn a_table_panel_in_the_order_of_the_column_lazy_lifts_no_row() {
    let theme = Theme::default();
    let frames = processes(50.0, true);
    let panel =
        TablePanel::new("processes", PanelData::Frames(&frames), &theme).choose_sort("lazy");
    assert_eq!(
        names_in_order(&panel, 8),
        NAMES.to_vec(),
        "The table panel puts the rows in the plain order of the column."
    );
}

#[test]
fn a_column_that_names_itself_in_lift_by_lifts_no_row() {
    let theme = Theme::default();
    let mut frames = processes(1.0, true);
    // The values 25 down to 18 are calm for the high limit 30. A lift by
    // these values would move the seventh row, which holds 19, above the low
    // limit 10 to the top.
    frames[0].fields[2] = Field::f64(
        "lazy",
        (0..NAMES.len()).map(|i| Some(25.0 - i as f64)).collect(),
    )
    .with_config(FieldConfig {
        lift_by: Some("lazy".into()),
        ..Default::default()
    });
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
    assert_eq!(names_in_order(&panel, 8), NAMES.to_vec());
}
