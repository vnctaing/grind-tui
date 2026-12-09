mod app;
mod editor;
mod goto_view;
mod idle;
mod list_view;
mod markdown;
mod problem_view;
mod theme;

pub use app::{App, ListFilter};
pub(crate) use app::seed_solution;
pub(crate) use idle::{Idle, Wait};
pub(crate) use problem_view::outcome_text;

use crate::api::{self, Kind};
use app::{handle_key, Action, Page, RunState};
use crossterm::{
    event::{self, Event, KeyEventKind, MouseEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use list_view::draw_list_page;
use problem_view::draw_problem_page;
use ratatui::{backend::CrosstermBackend, style::Style, Frame, Terminal};
use theme::t;
use std::io;
use std::time::Duration;

// ── Drawing ───────────────────────────────────────────────────────────────────

fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.buffer_mut().set_style(area, Style::default().fg(t::FG).bg(t::BG));
    match &app.page {
        Page::List => draw_list_page(f, app),
        Page::Problem(view) => draw_problem_page(f, app, view),
        Page::Unlisted(page) => goto_view::draw_unlisted_page(f, page),
    }
    if !matches!(app.page, Page::List) {
        goto_view::draw_goto_footer(f, &app.goto);
    }
}

// ── Public entry point ────────────────────────────────────────────────────────

pub fn run(app: &mut App) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    execute!(stdout, crossterm::event::EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = event_loop(&mut terminal, app);
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), crossterm::event::DisableMouseCapture)?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn event_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> io::Result<()> {
    loop {
        if let Page::Problem(view) = &mut app.page {
            view.poll_run();
            view.poll_job();
        }
        terminal.draw(|f| draw(f, app))?;

        let timeout = match &app.page {
            Page::Problem(view) if matches!(view.run, RunState::Running { .. }) || view.pending.is_some() => Duration::from_millis(100),
            _ => Duration::from_millis(500),
        };

        if !event::poll(timeout)? {
            app.poll_disk();
            continue;
        }

        match event::read()? {
            Event::Mouse(mouse) => {
                if let Page::Problem(view) = &mut app.page {
                    match mouse.kind {
                        MouseEventKind::ScrollDown => view.scroll_by(3),
                        MouseEventKind::ScrollUp => view.scroll_by(-3),
                        _ => {}
                    }
                }
            }
            Event::Key(key) => {
                if key.kind != KeyEventKind::Press { continue; }
                match handle_key(app, key.code) {
                    Action::None => {}
                    Action::Quit => return Ok(()),
                    Action::CopyCommand => copy_command(app),
                    Action::RunTests => app.run_tests(),
                    Action::Online(kind) => start_online(app, kind),
                    Action::OpenLink => open_link(app),
                }
            }
            _ => {}
        }
    }
}

fn start_online(app: &mut App, kind: Kind) {
    let Page::Problem(view) = &mut app.page else { return };
    if view.pending.is_some() {
        return;
    }
    let Some(session) = api::load_session() else {
        view.message = api::LOGIN_HINT.into();
        return;
    };
    let code = match std::fs::read_to_string(&view.path) {
        Ok(code) => code,
        Err(e) => {
            view.message = format!("Cannot read {}: {e}", view.path.display());
            return;
        }
    };
    if code.trim().is_empty() {
        view.message = format!("{} is empty. Write your solution first.", view.path.display());
        return;
    }
    let problem = &app.catalog.problems()[view.idx];
    view.collapsed.output = false;
    view.scroll.output = 0;
    view.leetcode_report = Some(match kind {
        Kind::Run => "Running on LeetCode…",
        Kind::Submit => "Submitting to LeetCode…",
    }
    .into());
    view.pending = Some(api::spawn(session, kind, problem.slug.clone(), code, problem.examples.clone()));
}

fn system_copy(text: &str) -> io::Result<()> {
    let mut child = std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    if let Some(stdin) = child.stdin.as_mut() {
        use std::io::Write;
        stdin.write_all(text.as_bytes())?;
    }
    child.wait().map(drop)
}

fn copy_command(app: &mut App) {
    let Page::Problem(view) = &mut app.page else { return };
    let cmd = problem_view::CODE_COMMAND;
    view.message = match system_copy(cmd) {
        Ok(_) => format!("Copied: {cmd}"),
        Err(_) => format!("Copy failed. Command: {cmd}"),
    };
}

fn open_link(app: &mut App) {
    let Page::Unlisted(page) = &mut app.page else { return };
    let url = page.entry.url();
    let opened = std::process::Command::new("open")
        .arg(&url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    page.message = if opened { format!("Opened {url}") } else { format!("Could not open a browser. Link: {url}") };
}
