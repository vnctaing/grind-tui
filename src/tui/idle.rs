use super::theme::{pill, t};
use crossterm::{
    cursor::{Hide, Show},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Flex, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame, Terminal,
};
use std::io::{self, Stdout};

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const SCAN_WIDTH: usize = 36;

/// What `grind code` is waiting on before it can open the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    ForBoard,
    ForPick,
}

/// The full-pane animated screen `grind code` shows while it has no file to edit.
#[derive(Default)]
pub struct Idle {
    terminal: Option<Terminal<CrosstermBackend<Stdout>>>,
    frame: usize,
}

impl Idle {
    pub fn show(&mut self, wait: Wait, editor: &str) -> io::Result<()> {
        if self.terminal.is_none() {
            execute!(io::stdout(), EnterAlternateScreen, Hide)?;
            let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
            terminal.clear()?;
            self.terminal = Some(terminal);
        }
        let frame = self.frame;
        self.frame = self.frame.wrapping_add(1);
        if let Some(terminal) = self.terminal.as_mut() {
            terminal.autoresize()?;
            terminal.draw(|f| draw(f, wait, editor, frame))?;
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        if self.terminal.take().is_some() {
            execute!(io::stdout(), LeaveAlternateScreen, Show).ok();
        }
    }
}

impl Drop for Idle {
    fn drop(&mut self) {
        self.hide();
    }
}

fn draw(f: &mut Frame, wait: Wait, editor: &str, frame: usize) {
    let area = f.area();
    f.render_widget(Block::default().style(Style::default().bg(t::BG)), area);
    let lines = card(wait, editor, frame);
    let width = (lines.iter().map(Line::width).max().unwrap_or(0) as u16 + 6).min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let [row] = Layout::vertical([Constraint::Length(height)]).flex(Flex::Center).areas(area);
    let [cell] = Layout::horizontal([Constraint::Length(width)]).flex(Flex::Center).areas::<1>(row);
    let border = if pulse(frame) { t::CYAN } else { t::MAGENTA };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border))
        .title(Line::from(vec![Span::raw(" "), pill("grind code", t::BG, t::MAGENTA), Span::raw(" ")]))
        .style(Style::default().bg(t::BG));
    f.render_widget(Clear, cell);
    f.render_widget(Paragraph::new(lines).block(block), cell);
}

fn pulse(frame: usize) -> bool {
    (frame / 6) % 2 == 0
}

fn card(wait: Wait, editor: &str, frame: usize) -> Vec<Line<'static>> {
    let spinner = Span::styled(
        format!(" {} ", SPINNER[frame % SPINNER.len()]),
        Style::default().fg(t::CYAN).add_modifier(Modifier::BOLD),
    );
    let heading = match wait {
        Wait::ForBoard => "Waiting for the grind board",
        Wait::ForPick => "Your move: pick a problem in grind",
    };
    let mut lines = vec![
        Line::raw(""),
        Line::from(vec![spinner, Span::styled(heading, bold(t::FG))]),
        Line::raw(""),
        steps(wait, frame),
        Line::raw(""),
    ];
    match wait {
        Wait::ForBoard => {
            lines.push(Line::from(Span::styled("   Start the board in another pane:", muted())));
            lines.push(Line::raw(""));
            lines.push(Line::from(vec![Span::raw("       "), Span::styled(" $ grind ", Style::default().fg(t::BG).bg(t::CYAN).add_modifier(Modifier::BOLD))]));
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(format!("   {editor} opens here once you pick a problem."), muted())));
        }
        Wait::ForPick => {
            lines.push(Line::from(Span::styled("   In the grind pane:", muted())));
            lines.push(Line::raw(""));
            lines.push(key_line("Enter", "open the highlighted problem"));
            lines.push(key_line("1 ⏎", "jump to #1 Two Sum, or any number"));
            lines.push(key_line("/", "search by title"));
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(format!("   {editor} opens here as soon as you do."), muted())));
        }
    }
    lines.push(Line::raw(""));
    lines.push(scanner(frame));
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled("   Ctrl-C to stop", Style::default().fg(t::BORDER))));
    lines
}

fn steps(wait: Wait, frame: usize) -> Line<'static> {
    let active = Style::default().fg(if pulse(frame) { t::CYAN } else { t::MAGENTA }).add_modifier(Modifier::BOLD);
    let done = Style::default().fg(t::MINT).add_modifier(Modifier::BOLD);
    let todo = Style::default().fg(t::MUTED);
    let (board, pick) = match wait {
        Wait::ForBoard => (("◉ open grind", active), ("○ pick a problem", todo)),
        Wait::ForPick => (("✓ grind open", done), ("◉ pick a problem", active)),
    };
    let arrow = || Span::styled("  ──  ", Style::default().fg(t::BORDER));
    Line::from(vec![
        Span::raw("   "),
        Span::styled(board.0, board.1),
        arrow(),
        Span::styled(pick.0, pick.1),
        arrow(),
        Span::styled("○ code", todo),
    ])
}

fn key_line(key: &str, desc: &str) -> Line<'static> {
    Line::from(vec![
        Span::raw("     "),
        Span::styled(format!("{key:<7}"), bold(t::CYAN)),
        Span::styled(desc.to_string(), Style::default().fg(t::FG)),
    ])
}

/// A light that sweeps back and forth with a fading tail.
fn scanner(frame: usize) -> Line<'static> {
    let span = SCAN_WIDTH - 1;
    let step = frame % (2 * span);
    let head = if step < span { step } else { 2 * span - step };
    let mut spans = vec![Span::raw("   ")];
    for i in 0..SCAN_WIDTH {
        let distance = head.abs_diff(i);
        let (glyph, color) = match distance {
            0 => ("━", t::CYAN),
            1 => ("━", t::PURPLE),
            2 | 3 => ("━", t::MAGENTA),
            _ => ("─", t::BORDER),
        };
        spans.push(Span::styled(glyph, Style::default().fg(color)));
    }
    Line::from(spans)
}

fn bold(color: Color) -> Style {
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}

fn muted() -> Style {
    Style::default().fg(t::MUTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(wait: Wait) -> String {
        card(wait, "nvim", 0).iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn waiting_for_the_board_tells_you_to_start_grind() {
        let screen = text(Wait::ForBoard);
        assert!(screen.contains("Waiting for the grind board"), "{screen}");
        assert!(screen.contains("$ grind"), "{screen}");
        assert!(screen.contains("nvim opens here"), "{screen}");
    }

    #[test]
    fn waiting_for_a_pick_says_it_is_your_move_and_how() {
        let screen = text(Wait::ForPick);
        assert!(screen.contains("Your move: pick a problem in grind"), "{screen}");
        assert!(screen.contains("✓ grind open"), "{screen}");
        assert!(screen.contains("jump to #1 Two Sum"), "{screen}");
    }

    #[test]
    fn the_spinner_and_scanner_move_between_frames() {
        assert_ne!(card(Wait::ForPick, "nvim", 0), card(Wait::ForPick, "nvim", 1));
    }
}
