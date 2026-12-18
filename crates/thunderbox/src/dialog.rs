//! The dialog that asks a person to confirm before the program stops.
//!
//! In the dashboard, the keys `q` and `Esc` open the dialog. On the full
//! screen, the key `q` opens it, and the key `Esc` shows every panel again.
//! The dialog takes each key while it shows:
//!
//! - the keys `y`, `Enter`, and `q` stop the program;
//! - the keys `n` and `Esc` close the dialog, and the dashboard stays as it
//!   was;
//! - every other key does nothing.
//!
//! The key `Ctrl+C` and a stop signal stop the program, and no dialog opens.
//! The queries still run while the dialog shows. ADR 0156 in
//! `docs/contributor/adr` records the rules.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Alignment, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Widget};
use thunderbox_widgets::Theme;

/// Returns the question that the dialog asks, for the program `program`.
///
/// The text `Do you want to quit thunderbox?` is an example. The screen names
/// this action with the word of the list of the keys, `quit`. The hint
/// `q/esc quit` and the question then use one term. ADR 0203 in
/// `docs/contributor/adr` records the name of the program.
pub fn question(program: &str) -> String {
    format!("Do you want to quit {program}?")
}

/// The sentence that names the keys that answer the question.
///
/// The keys `Enter`, `q`, and `Esc` also answer. The help text and
/// `docs/user/reference/command-line.md` name each of them.
pub const ANSWER: &str = "Press y to quit, or n to stay.";

/// Returns the short form of the question and its keys, for the program
/// `program`.
///
/// The text `Quit thunderbox? y quit  n stay` is an example. The status row
/// draws this form only when two conditions hold:
///
/// - the area of the panels cannot hold the dialog;
/// - the status row cannot hold the question and the sentence of the keys.
///
/// `CLAUDE.md` lists the form in section 1.5.
pub fn short(program: &str) -> String {
    format!("Quit {program}? y quit  n stay")
}

/// The width of the dialog, in cells.
///
/// The longer sentence is the question of thunderbox, which takes 31 cells.
/// One space stands at each side of it, and the border takes one cell at each
/// side. The question of floc is shorter, and the dialog keeps its width.
pub const WIDTH: u16 = 35;

/// The height of the dialog, in cells. The four rows are the top border, the
/// question, the sentence of the keys, and the bottom border.
pub const HEIGHT: u16 = 4;

/// The state of the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dialog {
    /// The screen shows no dialog, and each key does its usual work.
    #[default]
    Closed,
    /// The dialog shows, and it takes each key. See [`answer`].
    Open,
}

/// Applies one key press to the open dialog, and returns `true` when the key
/// stops the program.
///
/// The keys `y`, `Enter`, and `q` stop the program. The keys `n` and `Esc`
/// close the dialog. Every other key changes nothing. The caller reads the key
/// `Ctrl+C` before it calls this function.
pub fn answer(code: KeyCode, dialog: &mut Dialog) -> bool {
    match code {
        KeyCode::Char('y' | 'q') | KeyCode::Enter => true,
        KeyCode::Char('n') | KeyCode::Esc => {
            *dialog = Dialog::Closed;
            false
        }
        _ => false,
    }
}

/// Returns the area of the dialog in the middle of the area of the panels.
///
/// The function returns `None` when the area of the panels is narrower than
/// [`WIDTH`] or lower than [`HEIGHT`]. An odd count of spare cells puts the
/// extra cell after the dialog, at its right or below it.
pub fn area(body: Rect) -> Option<Rect> {
    let spare_x = body.width.checked_sub(WIDTH)?;
    let spare_y = body.height.checked_sub(HEIGHT)?;
    Some(Rect::new(
        body.x.saturating_add(spare_x / 2),
        body.y.saturating_add(spare_y / 2),
        WIDTH,
        HEIGHT,
    ))
}

/// Returns the text that the status row draws in place of its own text.
///
/// The row draws this text when the area of the panels cannot hold the dialog.
/// The text is the question and the sentence of the keys when the two fit the
/// width. It is the text of [`short`] at every other width. A terminal that is
/// narrower than that form cuts its end. `CLAUDE.md` states the rule for a
/// text that does not fit, in the section `The rule for a short label inside a
/// panel`.
pub fn row_text(program: &str, width: u16) -> String {
    let complete = format!("{} {ANSWER}", question(program));
    if complete.chars().count() <= usize::from(width) {
        complete
    } else {
        short(program)
    }
}

/// Returns the row that shows the question when the area of the panels
/// cannot hold the dialog.
///
/// The row is the status row while the screen holds a status row. The
/// layout of the screen gives the panels three rows before it gives the status
/// row one. A screen of 3 rows or fewer, or of 4 rows or fewer with a row of
/// the variables, therefore holds no status row. The question then takes the
/// last row of `screen`, over the panels, so the person still sees it. A
/// screen of no row gives the question no row.
pub fn question_row(status: Rect, screen: Rect) -> Rect {
    if status.height > 0 {
        return status;
    }
    Rect::new(
        screen.x,
        screen.bottom().saturating_sub(1),
        screen.width,
        screen.height.min(1),
    )
}

/// Draws the dialog over the panels, and returns the text of the status row
/// when the area of the panels cannot hold the dialog.
///
/// The argument `body` is the area of the panels, and `width` is the width of
/// the status row. The dialog clears its own cells first, so no cell of a
/// panel shows through it. Its border is round, as the border of a panel is,
/// and it takes the style of the selected panel. The function draws nothing
/// when [`area`] returns `None`, and it then returns the text of [`row_text`].
/// The argument `program` is the name of the program, which the question
/// names.
pub fn render(program: &str, body: Rect, width: u16, buf: &mut Buffer) -> Option<String> {
    let Some(place) = area(body) else {
        return Some(row_text(program, width));
    };
    Clear.render(place, buf);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Theme::default().border_focused);
    Paragraph::new(vec![Line::from(question(program)), Line::from(ANSWER)])
        .alignment(Alignment::Center)
        .block(block)
        .render(place, buf);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Cell;

    /// Returns the text of one row of a buffer.
    fn row_of(buf: &Buffer, y: u16) -> String {
        (buf.area.left()..buf.area.right())
            .map(|x| buf[(x, y)].symbol().to_string())
            .collect()
    }

    #[test]
    fn the_keys_y_enter_and_q_stop_the_program() {
        for code in [KeyCode::Char('y'), KeyCode::Enter, KeyCode::Char('q')] {
            let mut dialog = Dialog::Open;
            assert!(
                answer(code, &mut dialog),
                "The key {code:?} must stop the program."
            );
        }
    }

    #[test]
    fn the_keys_n_and_esc_close_the_dialog_and_keep_the_program_open() {
        for code in [KeyCode::Char('n'), KeyCode::Esc] {
            let mut dialog = Dialog::Open;
            assert!(
                !answer(code, &mut dialog),
                "The key {code:?} must not stop the program."
            );
            assert_eq!(
                dialog,
                Dialog::Closed,
                "The key {code:?} must close the dialog."
            );
        }
    }

    /// The test names each key that the program binds in the dashboard, and
    /// some keys that it binds nowhere. The capital letters `Y` and `N` are
    /// other keys too.
    #[test]
    fn every_other_key_keeps_the_dialog_open_and_stops_nothing() {
        let mut codes: Vec<KeyCode> = "YNcxrzmvf0-+=[] ".chars().map(KeyCode::Char).collect();
        codes.extend([
            KeyCode::Tab,
            KeyCode::BackTab,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Backspace,
            KeyCode::F(1),
        ]);
        for code in codes {
            let mut dialog = Dialog::Open;
            assert!(
                !answer(code, &mut dialog),
                "The key {code:?} must not stop the program."
            );
            assert_eq!(
                dialog,
                Dialog::Open,
                "The key {code:?} must keep the dialog open."
            );
        }
    }

    /// Each area holds the dialog, and the expected place is the middle. The
    /// areas start at several cells, as the area of the panels does below a
    /// title bar or a row of the variables.
    #[test]
    fn the_dialog_stands_in_the_middle_of_the_area_of_the_panels_at_several_sizes() {
        for (body, want) in [
            (Rect::new(0, 1, 80, 22), Rect::new(22, 10, 35, 4)),
            (Rect::new(0, 1, 110, 30), Rect::new(37, 14, 35, 4)),
            (Rect::new(0, 2, 100, 21), Rect::new(32, 10, 35, 4)),
            (Rect::new(5, 3, 100, 9), Rect::new(37, 5, 35, 4)),
            (Rect::new(0, 2, 35, 4), Rect::new(0, 2, 35, 4)),
            (Rect::new(0, 0, 36, 5), Rect::new(0, 0, 35, 4)),
        ] {
            assert_eq!(area(body), Some(want), "The area of the panels: {body:?}.");
        }
    }

    /// The dialog keeps the same gap at each side, or one more cell at the
    /// right and below. The test reads each size from 0 by 0 to 200 by 60
    /// cells. An area that is too small for the dialog gives no place.
    #[test]
    fn the_dialog_keeps_equal_gaps_at_each_size_and_takes_no_place_in_a_small_area() {
        let mut placed = 0;
        for width in 0..=200 {
            for height in 0..=60 {
                let body = Rect::new(3, 2, width, height);
                let Some(dialog) = area(body) else {
                    assert!(
                        width < WIDTH || height < HEIGHT,
                        "The area {body:?} holds the dialog."
                    );
                    continue;
                };
                placed += 1;
                assert_eq!((dialog.width, dialog.height), (WIDTH, HEIGHT));
                let (left, right) = (dialog.x - body.x, body.right() - dialog.right());
                let (top, bottom) = (dialog.y - body.y, body.bottom() - dialog.bottom());
                assert!(
                    right >= left && bottom >= top && right - left <= 1 && bottom - top <= 1,
                    "The dialog {dialog:?} must stand in the middle of {body:?}."
                );
            }
        }
        assert!(placed > 0, "Some areas must hold the dialog.");
    }

    /// The area of the panels is 41 by 6 cells, so the dialog starts at the
    /// cell 3 of the row 1.
    #[test]
    fn the_dialog_draws_a_round_border_round_the_question_and_the_keys() {
        let body = Rect::new(0, 0, 41, 6);
        let mut buf = Buffer::empty(body);
        assert_eq!(render("thunderbox", body, 41, &mut buf), None);
        let border = "─".repeat(33);
        assert_eq!(row_of(&buf, 1), format!("   ╭{border}╮   "));
        assert_eq!(row_of(&buf, 2), "   │ Do you want to quit thunderbox? │   ");
        assert_eq!(row_of(&buf, 3), "   │ Press y to quit, or n to stay.  │   ");
        assert_eq!(row_of(&buf, 4), format!("   ╰{border}╯   "));
        assert_eq!(row_of(&buf, 0).trim(), "", "The row above stays empty.");
        assert_eq!(row_of(&buf, 5).trim(), "", "The row below stays empty.");
    }

    #[test]
    fn the_border_of_the_dialog_takes_the_style_of_a_selected_panel() {
        let body = Rect::new(0, 0, 41, 6);
        let mut buf = Buffer::empty(body);
        render("thunderbox", body, 41, &mut buf);
        let dialog = area(body).expect("The area holds the dialog.");
        let selected = Theme::default().border_focused;
        for x in dialog.left()..dialog.right() {
            for y in dialog.top()..dialog.bottom() {
                let edge = x == dialog.left()
                    || x == dialog.right() - 1
                    || y == dialog.top()
                    || y == dialog.bottom() - 1;
                if edge {
                    assert_eq!(
                        buf[(x, y)].style().fg,
                        selected.fg,
                        "The border cell ({x}, {y}) must take the colour of a selected panel."
                    );
                }
            }
        }
    }

    /// Each cell of the area starts as `#`, as the text of a panel does. No
    /// text of the dialog holds that character. The dialog must cover each
    /// cell that it takes, and it must leave each other cell.
    #[test]
    fn the_dialog_covers_the_cells_of_the_panels_under_it_and_leaves_every_other_cell() {
        let body = Rect::new(0, 0, 50, 10);
        let mut buf = Buffer::filled(body, Cell::new("#"));
        assert_eq!(render("thunderbox", body, 50, &mut buf), None);
        let dialog = area(body).expect("The area holds the dialog.");
        for x in body.left()..body.right() {
            for y in body.top()..body.bottom() {
                let inside = dialog.contains(ratatui::layout::Position::new(x, y));
                assert_eq!(
                    buf[(x, y)].symbol() == "#",
                    !inside,
                    "The cell ({x}, {y}) is inside the dialog: {inside}."
                );
            }
        }
    }

    /// The first area is too narrow, and the second area is too low.
    #[test]
    fn an_area_too_small_for_the_dialog_draws_nothing_and_gives_the_row_its_text() {
        for (body, width) in [(Rect::new(0, 1, 34, 20), 34), (Rect::new(0, 1, 80, 3), 80)] {
            let mut buf = Buffer::filled(body, Cell::new("x"));
            assert_eq!(
                render("thunderbox", body, width, &mut buf),
                Some(row_text("thunderbox", width)),
                "The area {body:?} cannot hold the dialog."
            );
            assert_eq!(
                buf,
                Buffer::filled(body, Cell::new("x")),
                "The dialog must draw nothing in the area {body:?}."
            );
        }
    }

    /// The first screen holds a status row. The second screen holds 3 rows.
    /// The third screen holds 4 rows, and one of them is the row of the
    /// variables. The panels take three rows first on each of these two
    /// screens, so neither screen holds a status row. The last screen holds
    /// no row at all.
    #[test]
    fn the_question_takes_the_status_row_or_the_last_row_of_a_screen_with_no_status_row() {
        let status = Rect::new(0, 23, 80, 1);
        assert_eq!(question_row(status, Rect::new(0, 0, 80, 24)), status);
        assert_eq!(
            question_row(Rect::new(0, 3, 80, 0), Rect::new(0, 0, 80, 3)),
            Rect::new(0, 2, 80, 1),
            "The question must take the last row of a screen of 3 rows."
        );
        assert_eq!(
            question_row(Rect::new(0, 4, 100, 0), Rect::new(0, 0, 100, 4)),
            Rect::new(0, 3, 100, 1),
            "The question must take the last row of a screen of 4 rows."
        );
        assert_eq!(
            question_row(Rect::new(0, 0, 80, 0), Rect::new(0, 0, 80, 0)).height,
            0,
            "A screen of no row gives the question no row."
        );
    }

    #[test]
    fn the_row_writes_the_complete_sentences_when_they_fit_and_the_short_form_when_they_do_not() {
        let complete = "Do you want to quit thunderbox? Press y to quit, or n to stay.";
        assert_eq!(complete.chars().count(), 62);
        assert_eq!(row_text("thunderbox", 80), complete);
        assert_eq!(row_text("thunderbox", 62), complete);
        assert_eq!(
            row_text("thunderbox", 61),
            "Quit thunderbox? y quit  n stay"
        );
        assert_eq!(
            row_text("thunderbox", 34),
            "Quit thunderbox? y quit  n stay"
        );
        assert_eq!(
            row_text("thunderbox", 10),
            "Quit thunderbox? y quit  n stay",
            "The terminal cuts the end of the short form."
        );
    }

    #[test]
    fn the_width_of_the_dialog_holds_the_longer_sentence_and_one_space_at_each_side() {
        let longer = question("thunderbox")
            .chars()
            .count()
            .max(ANSWER.chars().count());
        assert_eq!(usize::from(WIDTH), longer + 4);
        for program in ["thunderbox", "floc"] {
            assert!(
                question(program).chars().count() + 4 <= WIDTH.into(),
                "The dialog must hold the question of {program}."
            );
            assert!(
                short(program).chars().count() < WIDTH.into(),
                "The short form must be narrower than the dialog, so a terminal too narrow for the dialog can still hold it."
            );
        }
    }

    /// The dialog of floc names floc, and it keeps the width of the dialog of
    /// thunderbox. The question stands in the middle of the dialog.
    #[test]
    fn the_dialog_of_floc_asks_whether_to_quit_floc() {
        let body = Rect::new(0, 0, 41, 6);
        let mut buf = Buffer::empty(body);
        assert_eq!(render("floc", body, 41, &mut buf), None);
        assert_eq!(row_of(&buf, 2), "   │    Do you want to quit floc?    │   ");
        assert_eq!(
            row_text("floc", 80),
            "Do you want to quit floc? Press y to quit, or n to stay."
        );
        assert_eq!(row_text("floc", 40), "Quit floc? y quit  n stay");
    }
}
