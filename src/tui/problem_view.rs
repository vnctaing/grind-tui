use super::app::{problem_keys, App, Panel, ProblemView, RunState};
use super::highlight::{highlight_code, with_gutter};
use super::markdown::render_markdown;
use super::theme::{self, help_line, panel, t};
use crate::catalog::{Body, Problem};
use crate::runner::{Failure, Outcome, Report, Verdict};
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
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(area);
    draw_top_bar(f, rows[0], app, view, problem);
    draw_body(f, rows[1], app, view, problem);
    f.render_widget(Paragraph::new(fitted_help_line(&problem_keys(app, view), rows[2].width)), rows[2]);
}

fn fitted_help_line(items: &[(&str, &str)], width: u16) -> Line<'static> {
    let fits = (0..=items.len())
        .rev()
        .find(|&n| help_line(&items[..n]).width() <= usize::from(width))
        .unwrap_or(0);
    help_line(&items[..fits])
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

fn draw_body(f: &mut Frame, area: Rect, app: &App, view: &ProblemView, problem: &Problem) {
    let right = if view.collapsed.desc {
        let rows = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(area);
        draw_collapsed(f, rows[0], "Description", "p");
        rows[1]
    } else {
        let cols = Layout::horizontal([
            Constraint::Percentage(40),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(area);
        draw_description(f, cols[0], view, problem);
        cols[2]
    };
    draw_right(f, right, app, view, problem);
}

fn draw_right(f: &mut Frame, area: Rect, app: &App, view: &ProblemView, problem: &Problem) {
    let code_h = if view.collapsed.code { Constraint::Length(1) } else { Constraint::Min(0) };
    let reading_result = view.focused == Panel::Output && matches!(view.run, RunState::Done(_));
    let status_h = match (view.collapsed.output, reading_result) {
        (true, _) => Constraint::Length(1),
        (false, true) => Constraint::Percentage(60),
        (false, false) => Constraint::Percentage(35),
    };
    let rows = Layout::vertical([Constraint::Length(2), code_h, status_h]).split(area);

    draw_editor_bar(f, rows[0], app, view);
    if view.collapsed.code {
        draw_collapsed(f, rows[1], "Code", "c");
    } else {
        draw_code(f, rows[1], view);
    }
    if view.collapsed.output {
        draw_collapsed(f, rows[2], "Status", "o");
    } else {
        draw_status(f, rows[2], app, view, problem);
    }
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

fn draw_editor_bar(f: &mut Frame, area: Rect, app: &App, view: &ProblemView) {
    let command = app.editors.first().map_or("vim", |e| e.command.as_str());
    let path = match view.path.file_name() {
        Some(name) => format!("~/.grind-tui/{}", name.to_string_lossy()),
        None => view.path.display().to_string(),
    };
    let (first, second) = match &view.detached {
        Some(name) => (
            Line::from(Span::styled(
                format!("↻ {name} auto-syncs on save"),
                Style::default().fg(t::MINT),
            )),
            Line::from(Span::styled(path, Style::default().fg(t::MUTED))),
        ),
        None => {
            let keys: Vec<(&str, &str)> = app
                .editors
                .iter()
                .map(|ed| (ed.key.as_str(), ed.name.as_str()))
                .collect();
            let mut spans = vec![Span::styled("open in  ", Style::default().fg(t::MUTED))];
            spans.extend(help_line(&keys).spans);
            (
                Line::from(spans),
                Line::from(Span::styled(
                    format!("{command} {path}"),
                    Style::default().fg(t::MUTED),
                )),
            )
        }
    };
    f.render_widget(Paragraph::new(vec![first, second]), area);
}

fn draw_code(f: &mut Frame, area: Rect, view: &ProblemView) {
    let hint = match &view.detached {
        Some(name) => format!("live from {name} · c hide"),
        None => "read-only · c hide".to_string(),
    };
    f.render_widget(
        Paragraph::new(with_gutter(highlight_code(&view.code)))
            .block(panel("Code", &hint, view.focused == Panel::Code))
            .scroll((view.scroll.code, 0)),
        area,
    );
}

fn draw_status(f: &mut Frame, area: Rect, app: &App, view: &ProblemView, problem: &Problem) {
    let mut lines = vec![Line::from(status_pill(app.is_solved(view.idx)))];
    lines.extend(
        view.message
            .lines()
            .map(|l| Line::from(Span::styled(l.to_string(), Style::default().fg(t::FG)))),
    );
    lines.extend(run_lines(&view.run, &problem.slug));
    if !matches!(problem.body, Body::Premium) {
        lines.push(Line::default());
        lines.extend(examples_block(&problem.examples));
    }
    f.render_widget(
        Paragraph::new(lines)
            .block(panel("Status", "o hide", view.focused == Panel::Output))
            .wrap(Wrap { trim: false })
            .scroll((view.scroll.output, 0)),
        area,
    );
}

fn run_lines(run: &RunState, slug: &str) -> Vec<Line<'static>> {
    let outcome = match run {
        RunState::Idle => return vec![],
        RunState::Running { since, .. } => {
            let secs = since.elapsed().as_secs_f32();
            return vec![tests_line(vec![muted(format!("running… {secs:.1}s"))])];
        }
        RunState::Done(outcome) => outcome,
    };
    outcome_lines(outcome, slug)
}

pub(crate) fn outcome_text(outcome: &Outcome, slug: &str) -> String {
    let lines: Vec<String> = outcome_lines(outcome, slug)
        .iter()
        .map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect())
        .collect();
    lines.join("\n")
}

fn outcome_lines(outcome: &Outcome, slug: &str) -> Vec<Line<'static>> {
    let install = "Install Node 20+ (nodejs.org) to run tests.";
    match outcome {
        Outcome::Report(Report::Pass { total }) => vec![tests_line(vec![
            Span::styled(format!("✓ {total}/{total} passed"), Style::default().fg(t::MINT).add_modifier(Modifier::BOLD)),
            muted("   (r to re-run, x to mark solved)".to_string()),
        ])],
        Outcome::Report(Report::Fail { passed, total, failure }) => {
            let mut lines = vec![tests_line(vec![failed(format!("✗ {passed}/{total} passed"))])];
            lines.extend(failure_lines(failure));
            lines
        }
        Outcome::Report(Report::LoadError { message }) => {
            let mut lines = vec![tests_line(vec![failed(format!("could not load {slug}.js"))])];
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
    let width = failure.input.iter().map(|(name, _)| name.chars().count()).chain([8]).max().unwrap_or(8);
    let row = |name: &str, sep: &str, value: &str, color| {
        Line::from(vec![
            Span::styled(format!("  {name:<width$} {sep} "), Style::default().fg(t::MUTED)),
            Span::styled(value.to_string(), Style::default().fg(color)),
        ])
    };
    lines.extend(failure.input.iter().map(|(name, value)| row(name, "=", value, t::FG)));
    lines.push(row("expected", " ", &failure.expected, t::MINT));
    if let Verdict::Wrong { got } = &failure.verdict {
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
    let mut spans = vec![Span::styled("Tests  ", Style::default().fg(t::CYAN).add_modifier(Modifier::BOLD))];
    spans.extend(rest);
    Line::from(spans)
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
    use crate::tui::app::{Collapsed, ListFilter, Page};
    use ratatui::{backend::TestBackend, buffer::Buffer, style::Color, Terminal};

    fn app_on(slug: &str) -> App {
        let mut app = App::new(Catalog::embedded(), AppState::default(), vec![], ListFilter::All, None);
        let idx = app.catalog.problems().iter().position(|p| p.slug == slug).unwrap();
        let code = app.catalog.problems()[idx].starter().to_string();
        let path = std::env::temp_dir().join("grind-tui-problem-view-test").join(format!("{slug}.js"));
        app.page = Page::Problem(ProblemView::new(idx, path, code));
        app
    }

    fn view_mut(app: &mut App) -> &mut ProblemView {
        match &mut app.page {
            Page::Problem(view) => view,
            Page::List => unreachable!(),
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
        view_mut(&mut app).collapsed.code = true;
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
        for focus in [Panel::Code, Panel::Description, Panel::Output] {
            view_mut(&mut app).focused = focus;
            let buf = render(&mut app, 140, 40);
            for (panel, title) in [(Panel::Description, "Description"), (Panel::Code, "Code"), (Panel::Output, "Status")] {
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
        let (_, y0, x1, y1) = description_rect(&buf);
        for y in y0..=y1 {
            let gap = &buf[(x1 + 1, y)];
            assert_eq!((gap.fg, gap.bg), (t::FG, t::BG), "gap cell at row {y}");
        }
    }

    #[test]
    fn unfocused_description_border_is_border_colored_on_every_edge() {
        let mut app = app_on("invert-binary-tree");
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
    fn code_panel_is_read_only_with_numbered_highlighted_lines() {
        let mut app = app_on("two-sum");
        let buf = render(&mut app, 140, 40);
        let screen = text(&buf);
        assert!(screen.contains("read-only · c hide"), "{screen}");
        let (y, row) = rows(&buf).into_iter().enumerate().find(|(_, r)| r.contains("var twoSum")).unwrap();
        assert!(row.contains("│ var twoSum = function"), "{row:?}");
        let x = row.chars().collect::<Vec<_>>().windows(3).position(|w| w == ['v', 'a', 'r']).unwrap();
        assert_eq!(buf[(x as u16, y as u16)].fg, t::PURPLE, "var is a keyword");
        assert!(!screen.contains("Enter edit") && !screen.contains("Syntax"));

        view_mut(&mut app).detached = Some("Cursor".into());
        assert!(text(&render(&mut app, 140, 40)).contains("live from Cursor · c hide"));
    }

    #[test]
    fn j_scrolls_the_focused_code_panel_past_its_first_line() {
        let mut app = app_on("two-sum");
        let first = |app: &mut App| rows(&render(app, 140, 40)).iter().any(|r| r.contains("1 │ /**"));
        assert!(first(&mut app));
        crate::tui::app::handle_key(&mut app, crossterm::event::KeyCode::Char('j'));
        assert!(!first(&mut app));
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

    fn fail(verdict: Verdict, logs: Vec<String>) -> Outcome {
        Outcome::Report(Report::Fail {
            passed: 11,
            total: 15,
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
            ("running", RunState::Running { rx, since: std::time::Instant::now() }, vec!["Tests  running…"]),
            ("pass", RunState::Done(Outcome::Report(Report::Pass { total: 15 })), vec!["Tests  ✓ 15/15 passed", "x to mark solved"]),
            (
                "wrong",
                RunState::Done(fail(Verdict::Wrong { got: "[0,0]".into() }, vec!["seen 3".into(), "seen 3".into()])),
                vec!["Tests  ✗ 11/15 passed", "case 12", "nums     = [3,3]", "target   = 6", "expected   [0,1]", "got        [0,0]", "console.log (2 lines)", "  seen 3"],
            ),
            (
                "threw",
                RunState::Done(fail(
                    Verdict::Threw { error: "TypeError: Cannot read properties of null (reading 'next')\n    at twoSum (two-sum.js:7:18)".into() },
                    vec![],
                )),
                vec!["case 12 threw TypeError: Cannot read properties of null", "at twoSum (two-sum.js:7:18)", "expected   [0,1]"],
            ),
            ("timeout", RunState::Done(fail(Verdict::TimedOut, vec![])), vec!["case 12 timed out after 2s"]),
            (
                "load",
                RunState::Done(Outcome::Report(Report::LoadError { message: "SyntaxError: Unexpected token '}' (two-sum.js:9)".into() })),
                vec!["Tests  could not load two-sum.js", "SyntaxError: Unexpected token '}' (two-sum.js:9)"],
            ),
            ("node-missing", RunState::Done(Outcome::NodeMissing), vec!["Node.js not found on PATH.", "Install Node 20+"]),
            ("node-old", RunState::Done(Outcome::NodeTooOld("v18.19.0".into())), vec!["Node.js v18.19.0 is too old.", "Install Node 20+"]),
            ("killed", RunState::Done(Outcome::Killed { after: std::time::Duration::from_secs(10) }), vec!["✗ stopped after 10s"]),
            ("crashed", RunState::Done(Outcome::Crashed { stderr_tail: "FATAL ERROR: heap out of memory".into() }), vec!["✗ the test run crashed", "FATAL ERROR: heap out of memory"]),
        ]
    }

    #[test]
    fn every_run_state_renders_its_result_in_the_status_panel() {
        for (name, state, needles) in run_states() {
            let mut app = app_on("two-sum");
            view_mut(&mut app).collapsed.code = true;
            view_mut(&mut app).run = state;
            let screen = text(&render(&mut app, 140, 60));
            for needle in needles {
                assert!(screen.contains(needle), "{name}: {needle:?} missing\n{screen}");
            }
            let tests_row = screen.lines().position(|l| l.contains("Tests  ")).unwrap();
            let examples_row = screen.lines().position(|l| l.contains("Examples")).unwrap();
            assert!(tests_row < examples_row, "{name}: the run block sits above Examples");
        }
    }

    #[test]
    fn the_plain_text_of_a_finished_run_carries_what_the_status_panel_shows() {
        for (name, state, needles) in run_states() {
            let RunState::Done(outcome) = state else { continue };
            let text = outcome_text(&outcome, "two-sum");
            assert!(text.starts_with("Tests  "), "{name}: {text}");
            for needle in needles {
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
        view_mut(&mut app).run = RunState::Done(Outcome::Report(Report::Pass { total: 15 }));
        assert_eq!(colour_of(&render(&mut app, 140, 40), "✓ 15/15"), t::MINT);
        view_mut(&mut app).run = RunState::Done(fail(Verdict::TimedOut, vec![]));
        assert_eq!(colour_of(&render(&mut app, 140, 40), "✗ 11/15"), t::MAGENTA);
    }

    #[test]
    fn idle_shows_no_run_block() {
        let mut app = app_on("two-sum");
        assert!(!text(&render(&mut app, 140, 40)).contains("Tests  "));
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
    fn a_failure_is_readable_at_80_columns_once_status_has_focus() {
        let mut app = app_on("two-sum");
        view_mut(&mut app).collapsed.code = true;
        view_mut(&mut app).run = RunState::Done(fail(Verdict::Wrong { got: "[0,0]".into() }, vec![]));
        view_mut(&mut app).focused = Panel::Output;
        let screen = text(&render(&mut app, 80, 24));
        for needle in ["✗ 11/15 passed", "expected   [0,1]", "got        [0,0]"] {
            assert!(screen.contains(needle), "{needle:?} missing\n{screen}");
        }
    }

    #[test]
    fn tiny_and_common_sizes_never_panic() {
        let mut sizes: Vec<(u16, u16)> = (0..=12).flat_map(|w| (0..=14).map(move |h| (w, h))).collect();
        sizes.extend([(80, 24), (140, 40)]);
        for slug in ["two-sum", "meeting-rooms"] {
            let mut app = app_on(slug);
            for mask in 0..8u8 {
                view_mut(&mut app).collapsed = Collapsed {
                    desc: mask & 1 != 0,
                    code: mask & 2 != 0,
                    output: mask & 4 != 0,
                };
                for &(w, h) in &sizes {
                    render(&mut app, w, h);
                }
            }
        }
    }
}
