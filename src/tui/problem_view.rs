use super::app::{problem_keys, App, Panel, ProblemView, RunState};
use super::markdown::render_markdown;
use super::theme::{self, fitted_help_line, panel, t};
use crate::catalog::{Body, Problem};
use crate::runner::{Failure, Outcome, Report, Timing, Verdict};
use crate::session::{Session, Swap};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};

pub(super) fn draw_problem_page(f: &mut Frame, app: &App, view: &ProblemView) {
    let area = f.area();
    let problem = &app.catalog.problems()[view.idx];
    let footer_h = if view.message.is_empty() {
        1
    } else {
        let rows = view.message.chars().count().div_ceil(usize::from(area.width.max(1)));
        u16::try_from(rows.clamp(1, 3)).unwrap_or(3)
    };
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(footer_h),
    ])
    .split(area);
    draw_top_bar(f, rows[0], app, view, problem);
    f.render_widget(Paragraph::new(banner(&app.session)), rows[1]);
    draw_body(f, rows[2], view, problem, app.session.write.is_some());
    let footer = if view.message.is_empty() {
        Paragraph::new(fitted_help_line(&problem_keys(app, view), rows[3].width))
    } else {
        Paragraph::new(Span::styled(view.message.clone(), Style::default().fg(t::FG))).wrap(Wrap { trim: true })
    };
    f.render_widget(footer, rows[3]);
}

fn draw_top_bar(f: &mut Frame, area: Rect, app: &App, view: &ProblemView, p: &Problem) {
    let mut spans = vec![
        theme::pill(&p.id.0.to_string(), t::BG, t::CYAN),
        Span::styled(
            format!(" {}", p.title),
            Style::default().fg(t::FG).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        theme::pill(
            theme::difficulty_label(p.difficulty),
            t::BG,
            theme::difficulty_color(p.difficulty),
        ),
    ];
    if matches!(p.body, Body::Premium) {
        spans.push(Span::raw(" "));
        spans.push(theme::pill("PREMIUM", t::BG, t::YELLOW));
    }
    spans.push(Span::raw(" "));
    spans.push(status_pill(app.is_solved(view.idx)));
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

pub(crate) const CODE_COMMAND: &str = "grind code";

fn banner(session: &Session) -> Line<'static> {
    match (&session.write, &session.problem) {
        (Some(write), Some(slug)) if write.swap == Swap::Restart && write.open.as_ref().is_some_and(|open| open != slug) => {
            Line::from(Span::styled(format!("quit {} to switch to {slug}", write.editor), Style::default().fg(t::YELLOW)))
        }
        (Some(write), Some(slug)) => Line::from(Span::styled(
            format!("✎ writing {slug} in {}", write.editor),
            Style::default().fg(t::MINT),
        )),
        _ => Line::from(vec![
            Span::styled("Run ", Style::default().fg(t::YELLOW)),
            Span::styled(CODE_COMMAND, Style::default().fg(t::CYAN).add_modifier(Modifier::BOLD)),
            Span::styled(" in another pane to start coding", Style::default().fg(t::YELLOW)),
            Span::styled(" · Y copy", Style::default().fg(t::MUTED)),
        ]),
    }
}

fn draw_body(f: &mut Frame, area: Rect, view: &ProblemView, problem: &Problem, editor_attached: bool) {
    let mut lines = run_lines(&view.run, &problem.slug);
    if let Some(report) = &view.leetcode_report {
        let online = std::iter::once(tests_line(vec![muted("LeetCode".into())]))
            .chain(report.lines().map(|l| Line::from(Span::styled(l.to_string(), Style::default().fg(t::FG)))))
            .collect();
        lines = if lines.is_empty() { online } else { [online, vec![Line::default()], lines].concat() };
    }
    if !editor_attached {
        let guide = start_coding_lines();
        lines = if lines.is_empty() { guide } else { [guide, vec![Line::default()], lines].concat() };
    }
    let tests_h = if view.collapsed.output {
        Constraint::Length(1)
    } else if failed_run(&view.run) {
        Constraint::Percentage(60)
    } else {
        Constraint::Length(u16::try_from(lines.len() + 2).unwrap_or(u16::MAX).min(area.height / 2))
    };
    let desc_h = if view.collapsed.desc { Constraint::Length(1) } else { Constraint::Min(0) };
    let rows = Layout::vertical([desc_h, tests_h]).split(area);

    if view.collapsed.desc {
        draw_collapsed(f, rows[0], "Description", "p");
    } else {
        draw_description(f, rows[0], view, problem);
    }
    if view.collapsed.output {
        draw_collapsed(f, rows[1], "Tests", "o");
    } else {
        draw_tests(f, rows[1], view, lines);
    }
}

fn shown_outcome(run: &RunState) -> Option<&Outcome> {
    match run {
        RunState::Done(outcome) | RunState::Running { previous: Some(outcome), .. } => Some(outcome),
        _ => None,
    }
}

fn failed_run(run: &RunState) -> bool {
    shown_outcome(run).is_some_and(|outcome| !matches!(outcome, Outcome::Report(Report::Pass { .. })))
}

fn draw_collapsed(f: &mut Frame, area: Rect, label: &str, key: &str) {
    let text = format!(" ▸ {label}  {key} to expand");
    f.render_widget(
        Paragraph::new(Span::styled(text, Style::default().fg(t::MUTED))),
        area,
    );
}

fn draw_description(f: &mut Frame, area: Rect, view: &ProblemView, problem: &Problem) {
    let lines = match &problem.body {
        Body::Free { description, .. } => render_markdown(description),
        Body::Premium => premium_lines(problem),
    };
    f.render_widget(
        Paragraph::new(lines)
            .block(panel("Description", "p hide", view.focused == Panel::Description))
            .wrap(Wrap { trim: false })
            .scroll((view.scroll.desc, 0)),
        area,
    );
}

fn premium_lines(p: &Problem) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::from(Span::styled(
            "Premium problem. The statement is not in the offline catalog.",
            Style::default().fg(t::MUTED),
        )),
        Line::from(Span::styled(
            format!("https://leetcode.com/problems/{}/", p.slug),
            Style::default().fg(t::CYAN).add_modifier(Modifier::UNDERLINED),
        )),
        Line::default(),
    ];
    lines.extend(examples_block(&p.examples));
    lines
}

fn examples_block(examples: &str) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(Span::styled(
        "Examples",
        Style::default().fg(t::CYAN).add_modifier(Modifier::BOLD),
    ))];
    lines.extend(examples.lines().map(|l| {
        Line::from(Span::styled(l.to_string(), Style::default().fg(t::FG)))
    }));
    lines
}

fn draw_tests(f: &mut Frame, area: Rect, view: &ProblemView, lines: Vec<Line<'static>>) {
    let running = match &view.run {
        RunState::Running { since, previous: Some(_), .. } => {
            format!("running… {:.1}s · ", since.elapsed().as_secs_f32())
        }
        _ => String::new(),
    };
    let file = view.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let hint = format!("{running}{}o hide", watched_label(&file, area.width));
    f.render_widget(
        Paragraph::new(lines)
            .block(panel("Tests", &hint, view.focused == Panel::Output))
            .wrap(Wrap { trim: false })
            .scroll((view.scroll.output, 0)),
        area,
    );
}

/// Sized as if a run were going, so the label stays put while a save re-runs.
fn watched_label(file: &str, width: u16) -> String {
    let chrome = "╭ Tests  running… 00.0s ·  · o hide ╮".chars().count();
    let room = usize::from(width).saturating_sub(chrome);
    [format!("watching ~/.grind-tui/{file}"), format!("watching {file}"), file.to_string()]
        .into_iter()
        .find(|label| label.chars().count() <= room)
        .map(|label| format!("{label} · "))
        .unwrap_or_default()
}

/// Shown in the Tests panel until `grind code` attaches, so a reader knows how to start solving.
fn start_coding_lines() -> Vec<Line<'static>> {
    let step = |n: &str, rest: Vec<Span<'static>>| {
        Line::from([vec![Span::styled(format!("  {n}  "), Style::default().fg(t::CYAN).add_modifier(Modifier::BOLD))], rest].concat())
    };
    let fg = |text: &str| Span::styled(text.to_owned(), Style::default().fg(t::FG));
    vec![
        Line::from(Span::styled("No editor attached. To solve this problem:", Style::default().fg(t::YELLOW).add_modifier(Modifier::BOLD))),
        Line::default(),
        step("1", vec![fg("Open a new terminal or pane")]),
        step("2", vec![
            fg("Run "),
            Span::styled(CODE_COMMAND, Style::default().fg(t::CYAN).add_modifier(Modifier::BOLD)),
            Span::styled("   Y copies it", Style::default().fg(t::MUTED)),
        ]),
        step("3", vec![fg("Write your solution there. Every save runs these tests.")]),
    ]
}

fn run_lines(run: &RunState, slug: &str) -> Vec<Line<'static>> {
    if let Some(outcome) = shown_outcome(run) {
        return outcome_lines(outcome, slug);
    }
    match run {
        RunState::Running { since, .. } => {
            let secs = since.elapsed().as_secs_f32();
            vec![tests_line(vec![muted(format!("running… {secs:.1}s"))])]
        }
        RunState::NoTests => vec![Line::from(Span::styled("No tests for this problem yet.", Style::default().fg(t::FG)))],
        _ => vec![],
    }
}

pub(crate) fn outcome_text(outcome: &Outcome, slug: &str) -> String {
    let lines: Vec<String> = outcome_lines(outcome, slug)
        .iter()
        .map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect())
        .collect();
    format!("Tests  {}", lines.join("\n"))
}

fn outcome_lines(outcome: &Outcome, slug: &str) -> Vec<Line<'static>> {
    let install = "Install Node 20+ (nodejs.org) to run tests.";
    match outcome {
        Outcome::Report(Report::Pass { total, timing }) => vec![tests_line(vec![
            Span::styled(format!("✓ {total}/{total} passed"), Style::default().fg(t::MINT).add_modifier(Modifier::BOLD)),
            timing_span(timing),
        ])],
        Outcome::Report(Report::Fail { passed, total, stopped_at, failure, timing }) => {
            let count = fail_count(*passed, *total, *stopped_at);
            let mut lines = vec![tests_line(vec![failed(count), timing_span(timing)])];
            lines.extend(failure_lines(failure));
            lines
        }
        Outcome::Report(Report::LoadError { message, timing }) => {
            let mut lines = vec![tests_line(vec![failed(format!("could not load {slug}.js")), timing_span(timing)])];
            lines.extend(indented(message, t::FG));
            lines
        }
        Outcome::NodeMissing => vec![tests_line(vec![failed(format!("Node.js not found on PATH. {install}"))])],
        Outcome::NodeTooOld(version) => {
            vec![tests_line(vec![failed(format!("Node.js {version} is too old. {install}"))])]
        }
        Outcome::Killed { after } => {
            let mut lines = vec![tests_line(vec![failed(format!("✗ stopped after {}s", after.as_secs()))])];
            lines.extend(indented("The run never finished: a pending promise loop, or a hang outside a test case.", t::FG));
            lines
        }
        Outcome::Crashed { stderr_tail } => {
            let mut lines = vec![tests_line(vec![failed("✗ the test run crashed".to_string())])];
            lines.extend(indented(stderr_tail, t::MUTED));
            lines
        }
    }
}

fn fail_count(passed: u32, total: u32, stopped_at: Option<u32>) -> String {
    let Some(case) = stopped_at else { return format!("✗ {passed}/{total} passed") };
    let failed = case.saturating_sub(passed + 1);
    let not_run = total.saturating_sub(case);
    let counts = [(passed, "passed"), (failed, "failed"), (not_run, "not run")];
    let mut parts = vec![format!("✗ timed out on case {case}")];
    parts.extend(counts.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{n} {what}")));
    parts.join(" · ")
}

fn timing_span(timing: &Timing) -> Span<'static> {
    let took = if timing.took.as_millis() < 1000 {
        format!("{}ms", timing.took.as_millis())
    } else {
        format!("{:.1}s", timing.took.as_secs_f64())
    };
    muted(format!("  {took} · {}", timing.finished_at))
}

fn failure_lines(failure: &Failure) -> Vec<Line<'static>> {
    let label = if failure.example { format!("case {} (example)", failure.case) } else { format!("case {}", failure.case) };
    let mut lines = match &failure.verdict {
        Verdict::Wrong { .. } => vec![Line::from(Span::styled(label, Style::default().fg(t::FG)))],
        Verdict::TimedOut => vec![Line::from(Span::styled(
            format!("{label} timed out after 2s (infinite loop, or too slow for this input)"),
            Style::default().fg(t::FG),
        ))],
        Verdict::Threw { error } => {
            let mut rows = error.lines();
            let mut lines = vec![Line::from(Span::styled(
                format!("{label} threw {}", rows.next().unwrap_or("")),
                Style::default().fg(t::FG),
            ))];
            lines.extend(rows.map(|r| Line::from(Span::styled(format!("  {}", r.trim()), Style::default().fg(t::MUTED)))));
            lines
        }
    };
    if let Verdict::Wrong { difference: Some(difference), .. } = &failure.verdict {
        lines.push(Line::from(Span::styled(format!("  {difference}"), Style::default().fg(t::YELLOW))));
    }
    let width = failure.input.iter().map(|(name, _)| name.chars().count()).chain([8]).max().unwrap_or(8);
    let row = |name: &str, sep: &str, value: &str, color| {
        Line::from(vec![
            Span::styled(format!("  {name:<width$} {sep} "), Style::default().fg(t::MUTED)),
            Span::styled(value.to_string(), Style::default().fg(color)),
        ])
    };
    lines.extend(failure.input.iter().map(|(name, value)| row(name, "=", value, t::FG)));
    lines.push(row("expected", " ", &failure.expected, t::MINT));
    if let Verdict::Wrong { got, .. } = &failure.verdict {
        lines.push(row("got", " ", got, t::MAGENTA));
    }
    if !failure.logs.is_empty() {
        let n = failure.logs.len();
        lines.push(muted(format!("console.log ({n} line{})", if n == 1 { "" } else { "s" })).into());
        lines.extend(failure.logs.iter().flat_map(|l| indented(l, t::FG)));
    }
    lines
}

fn tests_line(rest: Vec<Span<'static>>) -> Line<'static> {
    Line::from(rest)
}

fn failed(text: String) -> Span<'static> {
    Span::styled(text, Style::default().fg(t::MAGENTA).add_modifier(Modifier::BOLD))
}

fn muted(text: String) -> Span<'static> {
    Span::styled(text, Style::default().fg(t::MUTED))
}

fn indented(text: &str, color: ratatui::style::Color) -> Vec<Line<'static>> {
    text.lines().map(|l| Line::from(Span::styled(format!("  {l}"), Style::default().fg(color)))).collect()
}

fn status_pill(solved: bool) -> Span<'static> {
    if solved {
        theme::pill("SOLVED", t::BG, t::MINT)
    } else {
        theme::pill("TODO", t::FG, t::BORDER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::state::AppState;
    use crate::runner::ClockTime;
    use crate::tui::app::{Collapsed, ListFilter, Page};
    use crate::session::WritePeer;
    use std::time::Duration;
    use ratatui::{backend::TestBackend, buffer::Buffer, style::Color, Terminal};

    fn app_on(slug: &str) -> App {
        let mut app = App::new(Catalog::embedded(), AppState::default(), ListFilter::All, None);
        let idx = app.catalog.problems().iter().position(|p| p.slug == slug).unwrap();
        let path = std::env::temp_dir().join("grind-tui-problem-view-test").join(format!("{slug}.js"));
        app.page = Page::Problem(ProblemView::new(idx, path));
        app
    }

    fn view_mut(app: &mut App) -> &mut ProblemView {
        match &mut app.page {
            Page::Problem(view) => view,
            _ => unreachable!(),
        }
    }

    fn render(app: &mut App, width: u16, height: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| super::super::draw(f, app)).unwrap();
        terminal.backend().buffer().clone()
    }

    fn rows(buf: &Buffer) -> Vec<String> {
        (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    fn text(buf: &Buffer) -> String {
        rows(buf).join("\n")
    }

    fn border_fg(buf: &Buffer, title: &str) -> Color {
        let needle: Vec<char> = format!("╭ {title} ").chars().collect();
        for y in 0..buf.area.height {
            let row: Vec<char> = (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().chars().next().unwrap_or(' '))
                .collect();
            if let Some(x) = row.windows(needle.len()).position(|w| w == needle.as_slice()) {
                return buf[(x as u16, y)].fg;
            }
        }
        panic!("no {title} panel");
    }

    #[test]
    fn free_description_renders_markdown_without_raw_markup() {
        let mut app = app_on("two-sum");
        let screen = text(&render(&mut app, 140, 60));
        assert!(screen.contains("Example 1:"));
        for raw in ["&lt;", "&#39;", "**", "`"] {
            assert!(!screen.contains(raw), "raw {raw:?} leaked");
        }
    }

    #[test]
    fn premium_problem_shows_badge_link_and_examples_once() {
        let mut app = app_on("meeting-rooms");
        let screen = text(&render(&mut app, 140, 40));
        assert!(screen.contains("PREMIUM"));
        assert!(screen.contains("https://leetcode.com/problems/meeting-rooms/"));
        assert_eq!(screen.matches("[[0,30],[5,10],[15,20]]").count(), 1);
    }

    #[test]
    fn status_pill_flips_after_toggle_solved() {
        let mut app = app_on("two-sum");
        let before = text(&render(&mut app, 140, 40));
        assert!(before.contains("TODO") && !before.contains("SOLVED"));
        app.toggle_solved();
        let after = text(&render(&mut app, 140, 40));
        assert!(after.contains("SOLVED") && !after.contains("TODO"));
        app.toggle_solved();
        let again = text(&render(&mut app, 140, 40));
        assert!(again.contains("TODO") && !again.contains("SOLVED"));
    }

    #[test]
    fn only_the_focused_panel_border_is_magenta() {
        let mut app = app_on("two-sum");
        for focus in [Panel::Description, Panel::Output] {
            view_mut(&mut app).focused = focus;
            let buf = render(&mut app, 140, 40);
            for (panel, title) in [(Panel::Description, "Description"), (Panel::Output, "Tests")] {
                let expected = if panel == focus { t::MAGENTA } else { t::BORDER };
                assert_eq!(border_fg(&buf, title), expected, "{title} with {focus:?} focused");
            }
        }
    }

    fn find(buf: &Buffer, glyph: &str, from: (u16, u16), step: (u16, u16)) -> (u16, u16) {
        let (mut x, mut y) = from;
        while buf[(x, y)].symbol() != glyph {
            x += step.0;
            y += step.1;
        }
        (x, y)
    }

    fn description_rect(buf: &Buffer) -> (u16, u16, u16, u16) {
        let (x0, y0) = find(buf, "╭", (0, 0), (0, 1));
        let (x1, _) = find(buf, "╮", (x0 + 1, y0), (1, 0));
        let (_, y1) = find(buf, "╰", (x0, y0 + 1), (0, 1));
        (x0, y0, x1, y1)
    }

    #[test]
    fn every_cell_has_the_theme_background() {
        let mut app = app_on("invert-binary-tree");
        let buf = render(&mut app, 140, 40);
        for cell in buf.content() {
            assert_ne!(cell.bg, Color::Reset, "terminal default bg shows through");
        }
    }

    #[test]
    fn unfocused_description_border_is_border_colored_on_every_edge() {
        let mut app = app_on("invert-binary-tree");
        view_mut(&mut app).focused = Panel::Output;
        let buf = render(&mut app, 140, 40);
        let (x0, y0, x1, y1) = description_rect(&buf);
        let edges = (y0 + 1..y1)
            .flat_map(|y| [(x0, y), (x1, y)])
            .chain((x0..=x1).map(|x| (x, y1)));
        for (x, y) in edges {
            assert_eq!(buf[(x, y)].fg, t::BORDER, "border cell ({x}, {y}) {:?}", buf[(x, y)].symbol());
        }
    }

    #[test]
    fn the_problem_page_shows_no_code_preview() {
        let mut app = app_on("two-sum");
        let screen = text(&render(&mut app, 140, 40));
        assert!(!screen.contains("var twoSum"), "{screen}");
        assert!(!screen.contains("╭ Code"), "{screen}");
    }

    #[test]
    fn j_scrolls_the_focused_description_by_one_line() {
        let mut app = app_on("two-sum");
        let before = rows(&render(&mut app, 140, 40));
        crate::tui::app::handle_key(&mut app, crossterm::event::KeyCode::Char('j'));
        let after = rows(&render(&mut app, 140, 40));
        assert_ne!(after[3], before[3]);
        assert_eq!(after[3], before[4]);
    }

    fn tests_panel_rows(buf: &Buffer) -> (usize, usize) {
        let rows = rows(buf);
        let top = rows.iter().position(|r| r.contains("watching ~/.grind-tui/")).expect("no Tests panel");
        let bottom = rows.iter().rposition(|r| r.starts_with("╰")).unwrap();
        (top, bottom)
    }

    #[test]
    fn tests_sit_below_the_description_and_name_the_watched_file() {
        let mut app = app_on("two-sum");
        let buf = render(&mut app, 80, 24);
        let desc = rows(&buf).iter().position(|r| r.contains("Description")).unwrap();
        let (tests, _) = tests_panel_rows(&buf);
        assert!(desc < tests, "Description at row {desc}, Tests at row {tests}");
        assert!(text(&buf).contains("watching ~/.grind-tui/two-sum.js"));
    }

    #[test]
    fn a_rerun_keeps_the_last_result_on_screen_at_the_same_height() {
        let mut app = app_on("two-sum");
        view_mut(&mut app).run = RunState::Done(fail(Verdict::TimedOut, vec![]));
        let before = tests_panel_rows(&render(&mut app, 80, 24));
        let suite = app.suites.get("two-sum").unwrap().to_string();
        view_mut(&mut app).start_run(&suite);
        let buf = render(&mut app, 80, 24);
        assert_eq!(tests_panel_rows(&buf), before, "the panel must not jump on a save");
        let screen = text(&buf);
        assert!(screen.contains("✗ timed out on case 12"), "{screen}");
        assert!(rows(&buf)[before.0].contains("running…"), "{screen}");
    }

    #[test]
    fn a_message_shows_in_the_footer_not_in_the_tests_panel() {
        let mut app = app_on("two-sum");
        view_mut(&mut app).run = RunState::Done(pass(15));
        let before = tests_panel_rows(&render(&mut app, 80, 24));
        view_mut(&mut app).message = "Marked solved.".into();
        let buf = render(&mut app, 80, 24);
        let rows = rows(&buf);
        assert!(rows.last().unwrap().starts_with("Marked solved."), "{rows:?}");
        assert!(!rows[before.0..=before.1].join("\n").contains("Marked solved."));
        crate::tui::app::handle_key(&mut app, crossterm::event::KeyCode::Char('j'));
        let after = text(&render(&mut app, 80, 24));
        assert!(!after.contains("Marked solved.") && after.contains("r run tests"), "{after}");
    }

    #[test]
    fn a_leetcode_report_stays_in_the_tests_panel_above_the_offline_result_after_other_keys() {
        let mut app = app_on("two-sum");
        view_mut(&mut app).run = RunState::Done(pass(15));
        view_mut(&mut app).leetcode_report = Some("Wrong Answer\nCase 1 FAILED".into());
        crate::tui::app::handle_key(&mut app, crossterm::event::KeyCode::Char('j'));
        let buf = render(&mut app, 80, 40);
        let (top, bottom) = tests_panel_rows(&buf);
        let panel = rows(&buf)[top..=bottom].join("\n");
        let at = |needle: &str| panel.find(needle).unwrap_or_else(|| panic!("{needle} missing: {panel}"));
        assert!(at("LeetCode") < at("Wrong Answer") && at("Case 1 FAILED") < at("15"), "{panel}");
    }

    #[test]
    fn a_long_message_wraps_in_the_footer_instead_of_clipping() {
        let mut app = app_on("two-sum");
        let msg = "Copy failed. Command: grind code. Install pbcopy or copy the command from the banner above.";
        view_mut(&mut app).message = msg.into();
        let screen = text(&render(&mut app, 60, 30));
        assert!(screen.contains("banner above."), "{screen}");
    }

    #[test]
    fn a_problem_without_a_suite_says_so_in_the_tests_panel() {
        let mut app = app_on("meeting-rooms");
        app.run_tests();
        let buf = render(&mut app, 80, 24);
        let (top, bottom) = tests_panel_rows(&buf);
        assert!(rows(&buf)[top..=bottom].join("\n").contains("No tests for this problem yet."));
    }

    #[test]
    fn the_help_bar_leads_with_the_run_keys_and_has_no_editor_keys() {
        let mut app = app_on("two-sum");
        let bottom = rows(&render(&mut app, 80, 24)).pop().unwrap();
        assert!(bottom.starts_with("r run tests • R run on LeetCode • s submit • b back • q quit • Tab focus"), "{bottom:?}");
        let full = rows(&render(&mut app, 200, 24)).pop().unwrap();
        assert_eq!(full.trim_end(), "r run tests • R run on LeetCode • s submit • b back • q quit • Tab focus • p desc • o tests • x solved • Y copy grind code • 0-9 go to #");
    }

    fn live_writer(pid: u32) -> Session {
        Session {
            read: None,
            write: Some(WritePeer { pid, editor: "nvim".into(), swap: Swap::Restart, open: Some("two-sum".into()) }),
            problem: Some("two-sum".into()),
        }
    }

    fn banner_row(buf: &Buffer) -> (String, Color) {
        (rows(buf)[1].trim_end().to_string(), buf[(0, 1)].fg)
    }

    #[test]
    fn with_no_editor_open_the_tests_panel_explains_how_to_start_coding() {
        let mut app = app_on("two-sum");
        view_mut(&mut app).run = RunState::Done(fail(Verdict::TimedOut, vec![]));
        let buf = render(&mut app, 80, 30);
        let (top, bottom) = tests_panel_rows(&buf);
        let panel = rows(&buf)[top..=bottom].join("\n");
        assert!(panel.contains("✗"), "the starter's result stays below the guide\n{panel}");
        for want in ["No editor attached", "Open a new terminal or pane", "Run grind code", "Y copies it", "Every save runs these tests"] {
            assert!(panel.contains(want), "{want:?} missing from\n{panel}");
        }
        app.session = live_writer(std::process::id());
        let buf = render(&mut app, 80, 24);
        assert!(!text(&buf).contains("No editor attached"), "the guide goes away once grind code attaches");
    }

    #[test]
    fn with_no_editor_open_the_banner_says_to_run_grind_code() {
        let mut app = app_on("two-sum");
        let buf = render(&mut app, 80, 24);
        assert_eq!(banner_row(&buf), ("Run grind code in another pane to start coding · Y copy".into(), t::YELLOW));
        assert_eq!(buf[(4, 1)].fg, t::CYAN, "the command stands out");
        assert!(!text(&buf).contains("grind edit"));
    }

    #[test]
    fn an_editor_that_cannot_switch_in_place_is_told_to_quit_to_follow_the_board() {
        let mut app = app_on("valid-parentheses");
        let writer = |swap: Swap, open: Option<&str>| Session {
            read: None,
            write: Some(WritePeer { pid: 1, editor: "vim".into(), swap, open: open.map(str::to_owned) }),
            problem: Some("valid-parentheses".into()),
        };
        let cases = [
            (writer(Swap::Restart, Some("two-sum")), "quit vim to switch to valid-parentheses", t::YELLOW),
            (writer(Swap::Restart, Some("valid-parentheses")), "✎ writing valid-parentheses in vim", t::MINT),
            (writer(Swap::Restart, None), "✎ writing valid-parentheses in vim", t::MINT),
            (writer(Swap::Cli { program: "code -r".into() }, Some("two-sum")), "✎ writing valid-parentheses in vim", t::MINT),
        ];
        for (session, banner, colour) in cases {
            app.session = session;
            assert_eq!(banner_row(&render(&mut app, 80, 24)), (banner.into(), colour));
        }
    }

    #[test]
    fn a_live_editor_on_disk_shows_in_the_banner_after_a_poll() {
        let mut sleeper = std::process::Command::new("sleep").arg("600").stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut app = app_on("two-sum");
        std::fs::create_dir_all(crate::state::config_dir()).unwrap();
        let file = crate::state::config_dir().join("session.json");
        std::fs::write(&file, serde_json::to_vec(&live_writer(sleeper.id())).unwrap()).unwrap();
        app.poll_disk();
        assert_eq!(banner_row(&render(&mut app, 80, 24)), ("✎ writing two-sum in nvim".into(), t::MINT));

        sleeper.kill().unwrap();
        sleeper.wait().unwrap();
        app.poll_disk();
        assert!(banner_row(&render(&mut app, 80, 24)).0.starts_with("Run grind code"));
    }

    #[test]
    fn the_watched_path_shortens_by_whole_words() {
        let mut app = app_on("valid-parentheses");
        let hints = [
            "─ watching ~/.grind-tui/valid-parentheses.js · o hide ╮",
            "─ watching valid-parentheses.js · o hide ╮",
            "─ valid-parentheses.js · o hide ╮",
            "─ o hide ╮",
        ];
        for width in 24..=140 {
            let buf = render(&mut app, width, 30);
            let top = rows(&buf).into_iter().rfind(|r| r.starts_with("╭ Tests ")).unwrap();
            assert!(hints.iter().any(|h| top.ends_with(h)), "width {width}: {top:?}");
        }
        let at_60 = rows(&render(&mut app, 60, 30)).into_iter().rfind(|r| r.starts_with("╭ Tests ")).unwrap();
        assert!(at_60.ends_with(hints[2]), "{at_60:?}");
        let at_80 = rows(&render(&mut app, 80, 30)).into_iter().rfind(|r| r.starts_with("╭ Tests ")).unwrap();
        assert!(at_80.ends_with(hints[0]), "{at_80:?}");
    }

    #[test]
    fn the_tests_panel_is_compact_on_pass_and_tall_on_failure() {
        let mut app = app_on("two-sum");
        app.session = live_writer(std::process::id());
        let height = |app: &mut App| {
            let (top, bottom) = tests_panel_rows(&render(app, 140, 40));
            bottom - top + 1
        };
        view_mut(&mut app).run = RunState::Done(pass(15));
        assert_eq!(height(&mut app), 3, "one result line between borders");
        view_mut(&mut app).run = RunState::Done(fail(Verdict::TimedOut, vec![]));
        assert!(height(&mut app) >= 20, "a failure takes about 60% of the 38 body rows");
    }

    #[test]
    fn quit_is_visible_at_80_cols() {
        let mut app = app_on("two-sum");
        let bottom = rows(&render(&mut app, 80, 24)).pop().unwrap();
        assert!(bottom.contains("q quit"), "{bottom:?}");
    }

    #[test]
    fn help_bar_never_cuts_an_item() {
        let mut app = app_on("two-sum");
        for width in [20, 40, 60, 80, 100, 140] {
            let buf = render(&mut app, width, 24);
            let bottom = rows(&buf).pop().unwrap();
            let bottom = bottom.trim_end();
            let Page::Problem(view) = &app.page else { unreachable!() };
            let keys = problem_keys(&app, view);
            assert!(
                bottom.is_empty() || keys.iter().any(|(_, desc)| bottom.ends_with(desc)),
                "help bar cut at width {width}: {bottom:?}"
            );
        }
    }

    #[test]
    fn a_narrow_help_bar_still_shows_the_online_keys() {
        let mut app = app_on("two-sum");
        let bottom = rows(&render(&mut app, 60, 35)).pop().unwrap();
        assert_eq!(bottom.trim_end(), "r run tests • R run on LeetCode • s submit • b back • q quit");
    }

    const TIMING: Timing = Timing { took: Duration::from_millis(42), finished_at: ClockTime { hour: 14, minute: 3, second: 12 } };

    fn pass(total: u32) -> Outcome {
        Outcome::Report(Report::Pass { total, timing: TIMING })
    }

    fn fail(verdict: Verdict, logs: Vec<String>) -> Outcome {
        let stopped_at = (verdict == Verdict::TimedOut).then_some(12);
        Outcome::Report(Report::Fail {
            passed: 11,
            total: 15,
            stopped_at,
            timing: TIMING,
            failure: Failure {
                case: 12,
                example: false,
                input: vec![("nums".into(), "[3,3]".into()), ("target".into(), "6".into())],
                expected: "[0,1]".into(),
                verdict,
                logs,
            },
        })
    }

    fn run_states() -> Vec<(&'static str, RunState, Vec<&'static str>)> {
        let (_tx, rx) = std::sync::mpsc::channel();
        vec![
            ("running", RunState::Running { rx, since: std::time::Instant::now(), previous: None }, vec!["│running…"]),
            ("pass", RunState::Done(pass(15)), vec!["│✓ 15/15 passed  42ms · 14:03:12"]),
            (
                "wrong",
                RunState::Done(fail(
                    Verdict::Wrong { got: "[0,0]".into(), difference: Some("first difference at [1]: expected 1, got 0".into()) },
                    vec!["seen 3".into(), "seen 3".into()],
                )),
                vec![
                    "│✗ 11/15 passed  42ms · 14:03:12", "case 12", "  first difference at [1]: expected 1, got 0", "nums     = [3,3]",
                    "target   = 6", "expected   [0,1]", "got        [0,0]", "console.log (2 lines)", "  seen 3",
                ],
            ),
            (
                "threw",
                RunState::Done(fail(
                    Verdict::Threw { error: "TypeError: Cannot read properties of null (reading 'next')\n    at twoSum (two-sum.js:7:18)".into() },
                    vec![],
                )),
                vec!["case 12 threw TypeError: Cannot read properties of null", "at twoSum (two-sum.js:7:18)", "expected   [0,1]"],
            ),
            (
                "timeout",
                RunState::Done(fail(Verdict::TimedOut, vec![])),
                vec!["│✗ timed out on case 12 · 11 passed · 3 not run  42ms", "case 12 timed out after 2s"],
            ),
            (
                "load",
                RunState::Done(Outcome::Report(Report::LoadError {
                    message: "SyntaxError: Unexpected token '}' (two-sum.js:9)".into(),
                    timing: TIMING,
                })),
                vec!["│could not load two-sum.js  42ms · 14:03:12", "SyntaxError: Unexpected token '}' (two-sum.js:9)"],
            ),
            ("node-missing", RunState::Done(Outcome::NodeMissing), vec!["Node.js not found on PATH.", "Install Node 20+"]),
            ("node-old", RunState::Done(Outcome::NodeTooOld("v18.19.0".into())), vec!["Node.js v18.19.0 is too old.", "Install Node 20+"]),
            ("killed", RunState::Done(Outcome::Killed { after: std::time::Duration::from_secs(10) }), vec!["✗ stopped after 10s"]),
            ("crashed", RunState::Done(Outcome::Crashed { stderr_tail: "FATAL ERROR: heap out of memory".into() }), vec!["✗ the test run crashed", "FATAL ERROR: heap out of memory"]),
        ]
    }

    #[test]
    fn every_run_state_renders_its_result_in_the_tests_panel() {
        for (name, state, needles) in run_states() {
            let mut app = app_on("two-sum");
            view_mut(&mut app).run = state;
            let buf = render(&mut app, 140, 60);
            let (top, _) = tests_panel_rows(&buf);
            let panel = rows(&buf)[top..].join("\n");
            for needle in needles {
                assert!(panel.contains(needle), "{name}: {needle:?} missing\n{panel}");
            }
        }
    }

    #[test]
    fn the_plain_text_of_a_finished_run_carries_what_the_tests_panel_shows() {
        for (name, state, needles) in run_states() {
            let RunState::Done(outcome) = state else { continue };
            let text = outcome_text(&outcome, "two-sum");
            assert!(text.starts_with("Tests  "), "{name}: {text}");
            for needle in needles {
                let needle = needle.trim_start_matches('│');
                assert!(text.contains(needle), "{name}: {needle:?} missing\n{text}");
            }
        }
    }

    #[test]
    fn pass_is_mint_and_failure_is_the_error_colour() {
        let mut app = app_on("two-sum");
        let colour_of = |buf: &Buffer, needle: &str| {
            let (y, row) = rows(buf).into_iter().enumerate().find(|(_, r)| r.contains(needle)).unwrap();
            let x = row.chars().collect::<Vec<_>>().windows(needle.chars().count())
                .position(|w| w.iter().collect::<String>() == needle).unwrap();
            buf[(x as u16, y as u16)].fg
        };
        view_mut(&mut app).run = RunState::Done(pass(15));
        assert_eq!(colour_of(&render(&mut app, 140, 40), "✓ 15/15"), t::MINT);
        assert_eq!(colour_of(&render(&mut app, 140, 40), "42ms · 14:03:12"), t::MUTED);
        view_mut(&mut app).run = RunState::Done(fail(Verdict::Wrong { got: "[0,0]".into(), difference: None }, vec![]));
        assert_eq!(colour_of(&render(&mut app, 140, 40), "✗ 11/15"), t::MAGENTA);
    }

    #[test]
    fn a_timeout_count_never_counts_unrun_cases_as_failed() {
        for (passed, total, case, header) in [
            (0, 17, 1, "✗ timed out on case 1 · 16 not run"),
            (3, 10, 6, "✗ timed out on case 6 · 3 passed · 2 failed · 4 not run"),
            (16, 17, 17, "✗ timed out on case 17 · 16 passed"),
        ] {
            assert_eq!(fail_count(passed, total, Some(case)), header);
        }
        assert_eq!(fail_count(11, 15, None), "✗ 11/15 passed");
    }

    #[test]
    fn duration_reads_in_ms_under_a_second_and_seconds_above() {
        for (millis, text) in [(42, "  42ms · 14:03:12"), (999, "  999ms · 14:03:12"), (1250, "  1.2s · 14:03:12"), (9600, "  9.6s · 14:03:12")] {
            let timing = Timing { took: Duration::from_millis(millis), ..TIMING };
            assert_eq!(timing_span(&timing).content, text);
        }
    }

    #[test]
    fn two_identical_results_differ_by_their_finish_time() {
        let later = Timing { finished_at: ClockTime { hour: 14, minute: 3, second: 40 }, ..TIMING };
        let first = outcome_text(&pass(15), "two-sum");
        let second = outcome_text(&Outcome::Report(Report::Pass { total: 15, timing: later }), "two-sum");
        assert_eq!(first, "Tests  ✓ 15/15 passed  42ms · 14:03:12");
        assert_eq!(second, "Tests  ✓ 15/15 passed  42ms · 14:03:40");
    }

    #[test]
    fn idle_shows_no_run_block() {
        let mut app = app_on("two-sum");
        let screen = text(&render(&mut app, 140, 40));
        assert!(!screen.contains("passed") && !screen.contains("running"), "{screen}");
    }

    #[test]
    fn every_run_state_survives_tiny_and_common_sizes() {
        let mut sizes: Vec<(u16, u16)> = (0..=12).flat_map(|w| (0..=14).map(move |h| (w, h))).collect();
        sizes.extend([(80, 24), (140, 40), (30, 10)]);
        for (_, state, _) in run_states() {
            let mut app = app_on("two-sum");
            view_mut(&mut app).run = state;
            for &(w, h) in &sizes {
                render(&mut app, w, h);
            }
        }
    }

    #[test]
    fn a_failure_is_readable_at_80_columns() {
        let mut app = app_on("two-sum");
        app.session = live_writer(std::process::id());
        view_mut(&mut app).run = RunState::Done(fail(Verdict::Wrong { got: "[0,0]".into(), difference: None }, vec![]));
        let screen = text(&render(&mut app, 80, 24));
        for needle in ["✗ 11/15 passed", "expected   [0,1]", "got        [0,0]"] {
            assert!(screen.contains(needle), "{needle:?} missing\n{screen}");
        }
    }

    #[test]
    fn tiny_and_common_sizes_never_panic() {
        let mut sizes: Vec<(u16, u16)> = (0..=12).flat_map(|w| (0..=14).map(move |h| (w, h))).collect();
        sizes.extend([(80, 24), (140, 40)]);
        for (slug, session) in [("two-sum", Session::default()), ("meeting-rooms", live_writer(1))] {
            let mut app = app_on(slug);
            app.session = session;
            for mask in 0..4u8 {
                view_mut(&mut app).collapsed = Collapsed { desc: mask & 1 != 0, output: mask & 2 != 0 };
                for &(w, h) in &sizes {
                    render(&mut app, w, h);
                }
            }
        }
    }
}
