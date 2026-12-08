use super::app::{unlisted_keys, GoTo, UnlistedPage};
use super::theme::{self, fitted_help_line, panel, t};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Wrap},
    Frame,
};

pub(super) const NOT_IN_GRIND: &str = "Not available offline.";
pub(super) const LOG_IN: &str = "To open it in grind, log in with your LeetCode tokens: grind login";

pub(super) fn goto_line(goto: &GoTo) -> Option<Line<'static>> {
    match goto {
        GoTo::Closed => None,
        GoTo::Typing(digits) => Some(Line::from(vec![
            Span::styled("go to # ", Style::default().fg(t::CYAN).add_modifier(Modifier::BOLD)),
            Span::styled(digits.clone(), Style::default().fg(t::FG)),
            Span::styled("▏", Style::default().fg(t::CYAN)),
            Span::styled("  Enter open · Esc cancel", Style::default().fg(t::MUTED)),
        ])),
        GoTo::Missing(number) => Some(Line::from(Span::styled(
            format!("No problem #{number} in grind"),
            Style::default().fg(t::YELLOW),
        ))),
    }
}

pub(super) fn draw_goto_footer(f: &mut Frame, goto: &GoTo) {
    let Some(line) = goto_line(goto) else { return };
    let area = f.area();
    if area.height == 0 {
        return;
    }
    let row = Rect { y: area.bottom() - 1, height: 1, ..area };
    f.render_widget(Clear, row);
    f.render_widget(Paragraph::new(line).style(Style::default().fg(t::FG).bg(t::BG)), row);
}

pub(super) fn draw_unlisted_page(f: &mut Frame, page: &UnlistedPage) {
    let entry = &page.entry;
    let [top, _, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(f.area());

    let mut spans = vec![
        theme::pill(&entry.id.0.to_string(), t::BG, t::CYAN),
        Span::styled(format!(" {}", entry.title), Style::default().fg(t::FG).add_modifier(Modifier::BOLD)),
        Span::raw(" "),
        theme::pill(theme::difficulty_label(entry.difficulty), t::BG, theme::difficulty_color(entry.difficulty)),
    ];
    if entry.premium {
        spans.push(Span::raw(" "));
        spans.push(theme::pill("PREMIUM", t::BG, t::YELLOW));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), top);

    let lines = vec![
        Line::from(Span::styled(NOT_IN_GRIND, Style::default().fg(t::YELLOW))),
        Line::from(Span::styled(LOG_IN, Style::default().fg(t::MUTED))),
        Line::default(),
        Line::from(Span::styled(
            entry.url(),
            Style::default().fg(t::CYAN).add_modifier(Modifier::UNDERLINED),
        )),
    ];
    f.render_widget(
        Paragraph::new(lines).block(panel("LeetCode", "o open", true)).wrap(Wrap { trim: false }),
        body,
    );

    let bottom = if page.message.is_empty() {
        Paragraph::new(fitted_help_line(&unlisted_keys(), footer.width))
    } else {
        Paragraph::new(Span::styled(page.message.clone(), Style::default().fg(t::FG)))
    };
    f.render_widget(bottom, footer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::state::AppState;
    use crate::tui::app::{handle_key, App, ListFilter};
    use crossterm::event::KeyCode;
    use ratatui::{backend::TestBackend, Terminal};

    fn screen(app: &mut App, w: u16, h: u16) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| super::super::draw(f, app)).unwrap();
        let buf = term.backend().buffer();
        (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn app() -> App {
        App::new(Catalog::embedded(), AppState::default(), ListFilter::All, None)
    }

    fn press(app: &mut App, keys: &str) {
        for c in keys.chars() {
            handle_key(app, KeyCode::Char(c));
        }
    }

    #[test]
    fn the_unlisted_page_shows_the_problem_the_note_and_the_link() {
        let mut app = app();
        press(&mut app, "156");
        handle_key(&mut app, KeyCode::Enter);
        let text = screen(&mut app, 140, 20);
        for want in ["156", "Binary Tree Upside Down", "Medium", "PREMIUM", NOT_IN_GRIND, LOG_IN, "https://leetcode.com/problems/binary-tree-upside-down/", "o open in browser"] {
            assert!(text.contains(want), "missing {want:?} in\n{text}");
        }
    }

    #[test]
    fn the_prompt_shows_where_it_fits_on_each_page() {
        let mut app = app();
        press(&mut app, "42");
        let list = screen(&mut app, 80, 24);
        assert!(list.contains("go to # 42"), "{list}");
        handle_key(&mut app, KeyCode::Enter);
        press(&mut app, "6");
        let problem = screen(&mut app, 80, 24);
        assert!(problem.lines().last().unwrap().contains("go to # 6"), "{problem}");
        handle_key(&mut app, KeyCode::Enter);
        press(&mut app, "9");
        let index = screen(&mut app, 80, 24);
        assert!(index.lines().last().unwrap().contains("go to # 9"), "{index}");
    }

    #[test]
    fn an_unknown_number_is_reported_on_the_list_and_on_a_problem_page() {
        let mut app = app();
        press(&mut app, "99999");
        handle_key(&mut app, KeyCode::Enter);
        assert!(screen(&mut app, 80, 24).contains("No problem #99999 in grind"));
        press(&mut app, "1");
        handle_key(&mut app, KeyCode::Enter);
        press(&mut app, "88888");
        handle_key(&mut app, KeyCode::Enter);
        let text = screen(&mut app, 80, 24);
        assert!(text.lines().last().unwrap().contains("No problem #88888 in grind"), "{text}");
    }

    #[test]
    fn renders_without_panic_at_tiny_sizes() {
        let mut app = app();
        press(&mut app, "6");
        handle_key(&mut app, KeyCode::Enter);
        press(&mut app, "1");
        for (w, h) in (0..=10).flat_map(|w| (0..=6).map(move |h| (w, h))) {
            screen(&mut app, w, h);
        }
    }
}
