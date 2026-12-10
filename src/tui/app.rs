use super::editor::code_file_path;
use crate::catalog::{Catalog, Difficulty, Index, IndexEntry, ListId, Problem, ProblemId};
use crate::runner::{self, Outcome, Suites};
use crate::session::{self, Session};
use crate::state::AppState;
use crate::api::{ApiError, Kind};
use crossterm::event::KeyCode;
use ratatui::widgets::ListState;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel { Description, Output }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListFilter { All, Only(ListId) }

impl ListFilter {
    pub fn next(self) -> ListFilter {
        match self {
            ListFilter::All => ListFilter::Only(ListId::Grind75),
            ListFilter::Only(ListId::Grind75) => ListFilter::Only(ListId::NeetCode150),
            ListFilter::Only(ListId::NeetCode150) => ListFilter::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ListFilter::All => "All",
            ListFilter::Only(ListId::Grind75) => "Grind 75",
            ListFilter::Only(ListId::NeetCode150) => "NeetCode 150",
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Collapsed { pub desc: bool, pub output: bool }

#[derive(Debug, Default, Clone, Copy)]
pub struct Scroll { pub desc: u16, pub output: u16 }

pub enum RunState {
    Idle,
    NoTests,
    Running { rx: mpsc::Receiver<Outcome>, since: Instant, previous: Option<Outcome> },
    Done(Outcome),
}

const MESSAGE_TTL: Duration = Duration::from_secs(4);

pub struct ProblemView {
    pub idx: usize,
    pub path: PathBuf,
    pub mtime: Option<SystemTime>,
    pub focused: Panel,
    pub collapsed: Collapsed,
    pub scroll: Scroll,
    pub message: String,
    message_clock: Option<(String, Instant)>,
    pub run: RunState,
    pub leetcode_report: Option<String>,
    pub pending: Option<mpsc::Receiver<Result<String, ApiError>>>,
}

impl ProblemView {
    fn open(idx: usize, problem: &Problem) -> ProblemView {
        ProblemView::new(idx, seed_solution(problem))
    }

    pub fn new(idx: usize, path: PathBuf) -> ProblemView {
        ProblemView {
            idx,
            mtime: modified(&path),
            path,
            focused: Panel::Description,
            collapsed: Collapsed::default(),
            scroll: Scroll::default(),
            message: String::new(),
            message_clock: None,
            run: RunState::Idle,
            leetcode_report: None,
            pending: None,
        }
    }

    fn saved_since_last_run(&mut self) -> bool {
        let stale = self.is_stale();
        self.mtime = modified(&self.path);
        stale
    }

    pub fn poll_job(&mut self) {
        let Some(rx) = &self.pending else { return };
        self.leetcode_report = Some(match rx.try_recv() {
            Ok(Ok(report)) => report,
            Ok(Err(e)) => e.to_string(),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => "The request ended unexpectedly. Retry.".into(),
        });
        self.pending = None;
        self.scroll.output = 0;
    }

    pub fn is_stale(&self) -> bool {
        match (modified(&self.path), self.mtime) {
            (Some(now), Some(prev)) => now != prev,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    pub fn start_run(&mut self, suite: &str) {
        if matches!(self.run, RunState::Running { .. }) {
            return;
        }
        self.mtime = modified(&self.path);
        let (tx, rx) = mpsc::channel();
        let (suite, path) = (suite.to_string(), self.path.clone());
        std::thread::spawn(move || tx.send(runner::run(&suite, &path)));
        let previous = match std::mem::replace(&mut self.run, RunState::Idle) {
            RunState::Done(outcome) => Some(outcome),
            _ => None,
        };
        self.run = RunState::Running { rx, since: Instant::now(), previous };
    }

    pub fn poll_run(&mut self) {
        self.expire_message();
        let RunState::Running { rx, .. } = &self.run else { return };
        let outcome = match rx.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Outcome::Crashed { stderr_tail: "the test runner stopped without a result".into() }
            }
        };
        self.run = RunState::Done(outcome);
        self.collapsed.output = false;
        self.scroll.output = 0;
    }

    fn expire_message(&mut self) {
        match &self.message_clock {
            Some((text, at)) if *text == self.message => {
                if at.elapsed() >= MESSAGE_TTL {
                    self.clear_message();
                }
            }
            _ => self.message_clock = (!self.message.is_empty()).then(|| (self.message.clone(), Instant::now())),
        }
    }

    fn clear_message(&mut self) {
        self.message.clear();
        self.message_clock = None;
    }

    pub fn scroll_by(&mut self, delta: i16) {
        let s = match self.focused {
            Panel::Description => &mut self.scroll.desc,
            Panel::Output => &mut self.scroll.output,
        };
        *s = s.saturating_add_signed(delta);
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

/// Saved work wins; otherwise the starter is seeded to disk. A problem without
/// a starter (Premium) never writes, so an existing file is never clobbered.
pub fn seed_solution(problem: &Problem) -> PathBuf {
    let path = code_file_path(&problem.slug);
    match std::fs::read(&path) {
        Ok(bytes) if !String::from_utf8_lossy(&bytes).trim().is_empty() => return path,
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return path,
        _ => {}
    }
    let starter = problem.starter();
    if !starter.is_empty() {
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir).ok(); }
        std::fs::write(&path, starter).ok();
    }
    path
}

pub struct UnlistedPage {
    pub entry: IndexEntry,
    pub message: String,
}

pub enum Page { List, Problem(ProblemView), Unlisted(UnlistedPage) }

pub enum Action { Quit, CopyCommand, RunTests, Online(Kind), OpenLink, None }

/// The "go to #" prompt opened by typing a digit on any page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoTo {
    Closed,
    Typing(String),
    Missing(u32),
}

const GOTO_MAX_DIGITS: usize = 6;

pub struct App {
    pub catalog: Catalog,
    pub index: Index,
    pub suites: Suites,
    pub progress: AppState,
    pub filter: ListFilter,
    pub difficulty: Option<Difficulty>,
    pub query: String,
    pub searching: bool,
    pub filtered: Vec<usize>,
    pub list_state: ListState,
    pub page: Page,
    pub goto: GoTo,
    pub session: Session,
}

impl App {
    pub fn new(
        catalog: Catalog,
        progress: AppState,
        filter: ListFilter,
        difficulty: Option<Difficulty>,
    ) -> App {
        let mut app = App {
            catalog,
            index: Index::embedded(),
            suites: Suites::embedded(),
            progress,
            filter,
            difficulty,
            query: String::new(),
            searching: false,
            filtered: vec![],
            list_state: ListState::default(),
            page: Page::List,
            goto: GoTo::Closed,
            session: session::load(),
        };
        app.refilter();
        let last = app.progress.last_problem_id;
        if let Some(row) = app.filtered.iter().position(|&i| Some(app.catalog.problems()[i].id) == last) {
            app.list_state.select(Some(row));
        }
        app
    }

    pub fn refilter(&mut self) {
        let problems = self.catalog.problems();
        let base: Vec<usize> = match self.filter {
            ListFilter::All => {
                let neetcode_only = self.catalog.list(ListId::NeetCode150).iter()
                    .filter(|&&i| !self.catalog.in_list(i, ListId::Grind75));
                self.catalog.list(ListId::Grind75).iter().chain(neetcode_only).copied().collect()
            }
            ListFilter::Only(id) => self.catalog.list(id).to_vec(),
        };
        let q = self.query.to_lowercase();
        self.filtered = base.into_iter()
            .filter(|&i| {
                let p = &problems[i];
                self.difficulty.is_none_or(|d| p.difficulty == d)
                    && (q.is_empty() || p.title.to_lowercase().contains(&q) || p.id.0.to_string().contains(&q))
            })
            .collect();
        self.list_state = ListState::default()
            .with_selected(if self.filtered.is_empty() { None } else { Some(0) });
    }

    pub fn selected(&self) -> Option<usize> {
        self.list_state.selected().and_then(|row| self.filtered.get(row)).copied()
    }

    pub fn open_selected(&mut self) {
        if let Some(idx) = self.selected() {
            self.open(idx);
        }
    }

    fn open(&mut self, idx: usize) {
        if let Some(row) = self.filtered.iter().position(|&i| i == idx) {
            self.list_state.select(Some(row));
        }
        let problem = &self.catalog.problems()[idx];
        session::set_problem(Some(&problem.slug));
        self.page = Page::Problem(ProblemView::open(idx, problem));
        self.run_tests();
    }

    pub fn toggle_solved(&mut self) {
        let idx = match &self.page {
            Page::Problem(view) => Some(view.idx),
            Page::List => self.selected(),
            Page::Unlisted(_) => None,
        };
        let Some(idx) = idx else { return };
        let id = self.catalog.problems()[idx].id;
        self.progress.toggle_solved(id);
        let solved = self.progress.solved.contains(&id);
        if let Page::Problem(view) = &mut self.page {
            view.message = if solved { "Marked solved.".into() } else { "Marked unsolved.".into() };
        }
    }

    pub fn run_tests(&mut self) {
        let Page::Problem(view) = &mut self.page else { return };
        match self.suites.get(&self.catalog.problems()[view.idx].slug) {
            Some(suite) => view.start_run(suite),
            None => view.run = RunState::NoTests,
        }
    }

    /// Refreshes the session. A save during a run is left unread, so the file stays stale and the
    /// first poll after the run ends reloads it once and runs again.
    pub fn poll_disk(&mut self) {
        self.session = session::load();
        let Page::Problem(view) = &mut self.page else { return };
        if matches!(view.run, RunState::Running { .. }) || !view.saved_since_last_run() {
            return;
        }
        if let Some(suite) = self.suites.get(&self.catalog.problems()[view.idx].slug) {
            view.start_run(suite);
        }
    }

    pub fn go_to(&mut self, id: ProblemId) {
        self.goto = GoTo::Closed;
        if let Some(idx) = self.catalog.position(id) {
            self.open(idx);
        } else if let Some(entry) = self.index.get(id) {
            session::set_problem(None);
            self.page = Page::Unlisted(UnlistedPage { entry: entry.clone(), message: String::new() });
        } else {
            self.goto = GoTo::Missing(id.0);
        }
    }

    pub fn back_to_list(&mut self) {
        session::set_problem(None);
        self.page = Page::List;
    }

    fn clear_search(&mut self) {
        let keep = self.selected();
        self.query.clear();
        self.refilter();
        if let Some(row) = keep.and_then(|idx| self.filtered.iter().position(|&i| i == idx)) {
            self.list_state.select(Some(row));
        }
    }

    pub fn solved_count(&self) -> usize {
        self.catalog.problems().iter().filter(|p| self.progress.solved.contains(&p.id)).count()
    }

    pub fn is_solved(&self, idx: usize) -> bool {
        self.progress.solved.contains(&self.catalog.problems()[idx].id)
    }
}

// ── Help-bar keys ─────────────────────────────────────────────────────────────

pub fn list_keys(app: &App) -> Vec<(&'static str, &'static str)> {
    if matches!(app.goto, GoTo::Typing(_)) {
        return vec![("Enter", "open"), ("Esc", "cancel")];
    }
    if app.searching {
        return vec![("Enter", "apply"), ("Esc", "close")];
    }
    let clear = (!app.query.is_empty()).then_some(("Esc", "clear"));
    clear.into_iter().chain([
        ("Enter", "open"),
        ("/", "search"),
        ("0-9", "go to #"),
        ("t", app.filter.label()),
        ("x", "solved"),
        ("q", "quit"),
        ("j/k", "move"),
    ]).collect()
}

pub fn problem_keys(app: &App, view: &ProblemView) -> Vec<(&'static str, &'static str)> {
    vec![
        ("r", "run tests"),
        ("R", "run on LeetCode"),
        ("s", "submit"),
        ("b", "back"),
        ("q", "quit"),
        ("Tab", "focus"),
        ("p", "desc"),
        ("o", "tests"),
        ("x", if app.is_solved(view.idx) { "unsolve" } else { "solved" }),
        ("Y", "copy grind code"),
        ("0-9", "go to #"),
    ]
}

pub fn unlisted_keys() -> Vec<(&'static str, &'static str)> {
    vec![("o", "open in browser"), ("b", "back"), ("q", "quit"), ("0-9", "go to #")]
}

pub fn handle_key(app: &mut App, key: KeyCode) -> Action {
    if goto_took_key(app, key) {
        return Action::None;
    }
    match app.page {
        Page::List => handle_list_key(app, key),
        Page::Problem(_) => handle_problem_key(app, key),
        Page::Unlisted(_) => handle_unlisted_key(app, key),
    }
}

fn goto_took_key(app: &mut App, key: KeyCode) -> bool {
    let GoTo::Typing(digits) = &mut app.goto else {
        app.goto = GoTo::Closed;
        return match key {
            KeyCode::Char(c) if c.is_ascii_digit() && !app.searching => {
                app.goto = GoTo::Typing(c.to_string());
                true
            }
            _ => false,
        };
    };
    match key {
        KeyCode::Char(c) if c.is_ascii_digit() => {
            if digits.len() < GOTO_MAX_DIGITS {
                digits.push(c);
            }
        }
        KeyCode::Backspace => {
            digits.pop();
            if digits.is_empty() {
                app.goto = GoTo::Closed;
            }
        }
        KeyCode::Esc => app.goto = GoTo::Closed,
        KeyCode::Enter => {
            let number = digits.parse().expect("the prompt holds 1 to 6 ASCII digits");
            app.go_to(ProblemId(number));
        }
        _ => {}
    }
    true
}

fn handle_unlisted_key(app: &mut App, key: KeyCode) -> Action {
    if let Page::Unlisted(page) = &mut app.page {
        page.message.clear();
    }
    match key {
        KeyCode::Char('q') => Action::Quit,
        KeyCode::Char('b') => { app.back_to_list(); Action::None }
        KeyCode::Char('o') => Action::OpenLink,
        _ => Action::None,
    }
}

fn handle_list_key(app: &mut App, key: KeyCode) -> Action {
    if app.searching {
        match key {
            KeyCode::Esc | KeyCode::Enter => { app.searching = false; }
            KeyCode::Backspace => { app.query.pop(); app.refilter(); }
            KeyCode::Char(c) => { app.query.push(c); app.refilter(); }
            _ => {}
        }
        return Action::None;
    }
    match key {
        KeyCode::Char('q') => return Action::Quit,
        KeyCode::Esc if !app.query.is_empty() => app.clear_search(),
        KeyCode::Char('/') => { app.searching = true; app.query.clear(); app.refilter(); }
        KeyCode::Char('t') => { app.filter = app.filter.next(); app.refilter(); }
        KeyCode::Char('x') => app.toggle_solved(),
        KeyCode::Enter => app.open_selected(),
        KeyCode::Char('j') | KeyCode::Down => {
            if let Some(row) = app.list_state.selected() {
                app.list_state.select(Some((row + 1).min(app.filtered.len() - 1)));
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            if let Some(row) = app.list_state.selected() {
                app.list_state.select(Some(row.saturating_sub(1)));
            }
        }
        _ => {}
    }
    Action::None
}

fn handle_problem_key(app: &mut App, key: KeyCode) -> Action {
    if let Page::Problem(view) = &mut app.page {
        view.clear_message();
    }
    match key {
        KeyCode::Char('q') => return Action::Quit,
        KeyCode::Char('b') => { app.back_to_list(); return Action::None; }
        KeyCode::Char('x') => { app.toggle_solved(); return Action::None; }
        KeyCode::Char('R') => return Action::Online(Kind::Run),
        KeyCode::Char('s') => return Action::Online(Kind::Submit),
        KeyCode::Char('Y') => return Action::CopyCommand,
        _ => {}
    }
    let Page::Problem(view) = &mut app.page else { return Action::None };
    match key {
        KeyCode::Char('r') => {
            view.collapsed.output = false;
            view.focused = Panel::Output;
            return Action::RunTests;
        }
        KeyCode::Tab => {
            view.focused = match view.focused {
                Panel::Description => Panel::Output,
                Panel::Output => Panel::Description,
            };
        }
        KeyCode::Char('p') => {
            view.collapsed.desc = !view.collapsed.desc;
            view.focused = if view.collapsed.desc { Panel::Output } else { Panel::Description };
        }
        KeyCode::Char('o') => {
            view.collapsed.output = !view.collapsed.output;
            view.focused = if view.collapsed.output { Panel::Description } else { Panel::Output };
        }
        KeyCode::Char('j') | KeyCode::Down => view.scroll_by(1),
        KeyCode::Char('k') | KeyCode::Up => view.scroll_by(-1),
        _ => {}
    }
    Action::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ProblemId;

    #[test]
    fn a_solution_that_is_not_utf8_is_never_replaced_by_the_starter() {
        let catalog = Catalog::embedded();
        let problem = catalog.problems().iter().find(|p| p.slug == "two-sum").unwrap();
        let path = code_file_path(&problem.slug);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mine = b"// caf\xe9 my work\nvar twoSum = 1;\n";
        std::fs::write(&path, mine).unwrap();

        seed_solution(problem);
        assert_eq!(std::fs::read(&path).unwrap(), mine);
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
    fn search_then_clear_restores_full_list_from_the_top() {
        let mut app = app();
        press(&mut app, "/tree");
        let matches = app.filtered.len();
        assert!(matches > 0 && matches < 167);
        for _ in 0..4 {
            handle_key(&mut app, KeyCode::Backspace);
        }
        handle_key(&mut app, KeyCode::Enter);
        assert_eq!(app.filtered.len(), 167);
        assert_eq!(app.list_state.offset(), 0);
        assert_eq!(app.list_state.selected(), Some(0));
    }

    #[test]
    fn search_resets_a_stale_scroll_offset() {
        let mut app = app();
        app.list_state.select(Some(100));
        *app.list_state.offset_mut() = 90;
        press(&mut app, "/tr");
        handle_key(&mut app, KeyCode::Enter);
        assert_eq!(app.filtered.len(), 41);
        assert_eq!(app.list_state.selected(), Some(0));
        assert_eq!(app.list_state.offset(), 0);
    }

    #[test]
    fn filter_cycles_through_lists_and_resets_selection() {
        let mut app = app();
        app.list_state.select(Some(160));
        *app.list_state.offset_mut() = 140;
        let mut counts = vec![app.filtered.len()];
        for _ in 0..3 {
            press(&mut app, "t");
            assert_eq!(app.list_state.offset(), 0);
            assert_eq!(app.list_state.selected(), Some(0));
            counts.push(app.filtered.len());
        }
        assert_eq!(counts, vec![167, 75, 150, 167]);
    }

    #[test]
    fn toggle_solved_twice_restores_the_set() {
        let mut app = app();
        app.progress.solved = [1, 349].into_iter().map(ProblemId).collect();
        let before = app.progress.solved.clone();
        press(&mut app, "j");
        press(&mut app, "x");
        assert_ne!(app.progress.solved, before);
        press(&mut app, "x");
        assert_eq!(app.progress.solved, before);
    }

    #[test]
    fn solved_id_outside_the_catalog_survives_toggle_and_round_trip() {
        let progress: AppState =
            serde_json::from_str(r#"{"solved":[1,349],"last_problem_id":20,"language":"javascript"}"#).unwrap();
        let mut app = App::new(Catalog::embedded(), progress, ListFilter::All, None);
        assert_eq!(app.solved_count(), 1);
        let other = app.selected().unwrap();
        assert_eq!(app.catalog.problems()[other].id, ProblemId(20));
        press(&mut app, "x");

        let json = serde_json::to_string(&app.progress).unwrap();
        let reloaded: AppState = serde_json::from_str(&json).unwrap();
        let expected: std::collections::HashSet<ProblemId> =
            [1, 349, 20].into_iter().map(ProblemId).collect();
        assert_eq!(reloaded.solved, expected);
    }

    #[test]
    fn difficulty_filter_narrows_every_list() {
        let app = App::new(Catalog::embedded(), AppState::default(), ListFilter::All, Some(Difficulty::Hard));
        assert!(!app.filtered.is_empty());
        assert!(app.filtered.iter().all(|&i| app.catalog.problems()[i].difficulty == Difficulty::Hard));
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("grind-tui-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn app_with_file(dir: &TempDir, contents: &str) -> (App, PathBuf) {
        let mut app = app();
        let path = dir.0.join("two-sum.js");
        std::fs::write(&path, contents).unwrap();
        app.page = Page::Problem(ProblemView::new(0, path.clone()));
        (app, path)
    }

    fn view(app: &mut App) -> &mut ProblemView {
        match &mut app.page {
            Page::Problem(view) => view,
            _ => panic!("not on a problem page"),
        }
    }

    fn touch_later(path: &Path, contents: impl AsRef<[u8]>) {
        touch_after(path, contents, 60);
    }

    fn touch_after(path: &Path, contents: impl AsRef<[u8]>, secs: u64) {
        std::fs::write(path, contents).unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(secs);
        std::fs::File::options().write(true).open(path).unwrap().set_modified(later).unwrap();
    }

    #[test]
    fn typing_on_the_problem_page_never_changes_the_code() {
        let dir = TempDir::new("readonly");
        let (mut app, path) = app_with_file(&dir, "const a = 1;");
        handle_key(&mut app, KeyCode::Enter);
        press(&mut app, "zia!");
        handle_key(&mut app, KeyCode::Backspace);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "const a = 1;");
    }

    #[test]
    fn opening_a_problem_seeds_its_javascript_starter_under_the_test_config_dir() {
        let mut app = app();
        handle_key(&mut app, KeyCode::Enter);
        let idx = view(&mut app).idx;
        let problem = &app.catalog.problems()[idx];
        let (slug, starter) = (problem.slug.clone(), problem.starter().to_string());
        let path = view(&mut app).path.clone();
        assert_eq!(path, crate::state::config_dir().join(format!("{slug}.js")));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), starter);
        assert!(starter.contains("var twoSum = function"), "{starter}");
    }

    fn open(slug: &str) -> App {
        let mut app = app();
        let idx = app.catalog.problems().iter().position(|p| p.slug == slug).unwrap();
        app.page = Page::Problem(ProblemView::open(idx, &app.catalog.problems()[idx]));
        app
    }

    #[test]
    fn r_on_a_problem_without_tests_starts_no_run() {
        let mut app = open("meeting-rooms");
        assert!(matches!(handle_key(&mut app, KeyCode::Char('r')), Action::RunTests));
        app.run_tests();
        assert!(matches!(view(&mut app).run, RunState::NoTests));
    }

    #[test]
    fn r_starts_a_run() {
        let mut app = open("two-sum");
        app.run_tests();
        assert!(matches!(view(&mut app).run, RunState::Running { .. }));
    }

    #[test]
    fn a_second_r_while_running_is_ignored() {
        let mut app = open("two-sum");
        let (tx, rx) = std::sync::mpsc::channel();
        let since = Instant::now();
        view(&mut app).run = RunState::Running { rx, since, previous: None };
        app.run_tests();
        let RunState::Running { since: still, .. } = &view(&mut app).run else { panic!("no longer running") };
        assert_eq!(*still, since);
        drop(tx);
    }

    #[test]
    fn a_finished_run_expands_and_rewinds_the_tests_panel_without_moving_focus() {
        let mut app = open("two-sum");
        let (tx, rx) = std::sync::mpsc::channel();
        let v = view(&mut app);
        v.run = RunState::Running { rx, since: Instant::now(), previous: None };
        v.collapsed.output = true;
        v.scroll.output = 7;
        v.poll_run();
        assert!(matches!(v.run, RunState::Running { .. }));
        tx.send(Outcome::NodeMissing).unwrap();
        v.poll_run();
        assert!(matches!(v.run, RunState::Done(Outcome::NodeMissing)));
        assert!(!v.collapsed.output);
        assert_eq!(v.focused, Panel::Description);
        assert_eq!(v.scroll.output, 0);
    }

    #[test]
    fn a_runner_that_dies_without_a_result_is_reported() {
        let mut app = open("two-sum");
        let (tx, rx) = std::sync::mpsc::channel::<Outcome>();
        view(&mut app).run = RunState::Running { rx, since: Instant::now(), previous: None };
        drop(tx);
        view(&mut app).poll_run();
        assert!(matches!(view(&mut app).run, RunState::Done(Outcome::Crashed { .. })));
    }

    fn finish_current_run(app: &mut App, outcome: Outcome) {
        let (tx, rx) = std::sync::mpsc::channel();
        let RunState::Running { rx: current, .. } = &mut view(app).run else { panic!("not running") };
        *current = rx;
        tx.send(outcome).unwrap();
        view(app).poll_run();
        app.poll_disk();
    }

    #[test]
    fn saving_the_solution_starts_a_run_without_a_key_press() {
        let mut app = open("two-sum");
        let path = view(&mut app).path.clone();
        touch_later(&path, "var twoSum = () => [0, 1];");
        app.poll_disk();
        assert!(matches!(view(&mut app).run, RunState::Running { .. }));
    }

    #[test]
    fn saves_during_a_run_queue_exactly_one_rerun() {
        let mut app = open("two-sum");
        let path = view(&mut app).path.clone();
        app.run_tests();
        touch_later(&path, "var twoSum = () => [0, 0];");
        app.poll_disk();
        touch_after(&path, "var twoSum = () => [1, 0];", 120);
        app.poll_disk();

        finish_current_run(&mut app, Outcome::NodeMissing);
        assert!(matches!(view(&mut app).run, RunState::Running { .. }), "a queued save reruns");

        finish_current_run(&mut app, Outcome::NodeMissing);
        assert!(matches!(view(&mut app).run, RunState::Done(Outcome::NodeMissing)), "only one rerun");
    }

    #[test]
    fn a_run_with_no_save_during_it_does_not_rerun() {
        let mut app = open("two-sum");
        app.run_tests();
        app.poll_disk();
        finish_current_run(&mut app, Outcome::NodeMissing);
        assert!(matches!(view(&mut app).run, RunState::Done(Outcome::NodeMissing)));
    }

    #[test]
    fn saving_a_problem_with_no_suite_runs_nothing() {
        let mut app = open("meeting-rooms");
        let path = view(&mut app).path.clone();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        touch_later(&path, "mine");
        app.poll_disk();
        assert!(matches!(view(&mut app).run, RunState::Idle));
    }

    #[test]
    fn r_focuses_and_shows_the_tests_panel() {
        let mut app = open("two-sum");
        view(&mut app).collapsed.output = true;
        assert!(matches!(handle_key(&mut app, KeyCode::Char('r')), Action::RunTests));
        assert_eq!(view(&mut app).focused, Panel::Output);
        assert!(!view(&mut app).collapsed.output);
    }

    #[test]
    fn a_save_triggered_run_leaves_focus_where_it_was() {
        let mut app = open("two-sum");
        let path = view(&mut app).path.clone();
        touch_later(&path, "var twoSum = () => [0, 1];");
        app.poll_disk();
        finish_current_run(&mut app, Outcome::NodeMissing);
        assert_eq!(view(&mut app).focused, Panel::Description);
    }

    #[test]
    fn p_and_o_hide_their_panel_on_the_first_press_and_show_it_on_the_second() {
        let mut app = open("two-sum");
        for focus in [Panel::Description, Panel::Output] {
            view(&mut app).focused = focus;
            press(&mut app, "p");
            assert!(view(&mut app).collapsed.desc, "p with {focus:?} focused");
            press(&mut app, "p");
            assert!(!view(&mut app).collapsed.desc);
            assert_eq!(view(&mut app).focused, Panel::Description);
            view(&mut app).focused = focus;
            press(&mut app, "o");
            assert!(view(&mut app).collapsed.output, "o with {focus:?} focused");
            press(&mut app, "o");
            assert!(!view(&mut app).collapsed.output);
            assert_eq!(view(&mut app).focused, Panel::Output);
        }
    }

    #[test]
    fn a_message_clears_after_a_few_seconds() {
        let mut app = open("two-sum");
        view(&mut app).message = "Copied: grind code".into();
        view(&mut app).poll_run();
        assert_eq!(view(&mut app).message, "Copied: grind code");
        let Some((_, at)) = &mut view(&mut app).message_clock else { panic!("message not timed") };
        *at -= MESSAGE_TTL;
        view(&mut app).poll_run();
        assert_eq!(view(&mut app).message, "");
    }

    #[test]
    fn esc_clears_an_applied_search_and_keeps_the_highlighted_problem() {
        let mut app = app();
        press(&mut app, "/valid");
        handle_key(&mut app, KeyCode::Enter);
        press(&mut app, "j");
        let picked = app.selected().unwrap();
        assert!(list_keys(&app).contains(&("Esc", "clear")));
        handle_key(&mut app, KeyCode::Esc);
        assert_eq!(app.query, "");
        assert_eq!(app.filtered.len(), 167);
        assert_eq!(app.selected(), Some(picked));
        assert!(!list_keys(&app).contains(&("Esc", "clear")));
    }

    #[test]
    fn help_bar_offers_run_tests() {
        let app = open("two-sum");
        let Page::Problem(v) = &app.page else { unreachable!() };
        assert!(problem_keys(&app, v).contains(&("r", "run tests")));
    }

    #[test]
    fn help_bar_offers_no_edit_mode() {
        let dir = TempDir::new("help");
        let (app, _) = app_with_file(&dir, "");
        let Page::Problem(v) = &app.page else { unreachable!() };
        let keys = problem_keys(&app, v);
        assert!(!keys.iter().any(|(k, _)| ["Enter", "e", "v", "C", "V"].contains(k)), "{keys:?}");
        assert!(keys.contains(&("Y", "copy grind code")), "{keys:?}");
        assert!(keys.contains(&("R", "run on LeetCode")) && keys.contains(&("s", "submit")), "{keys:?}");
    }

    fn save_solution(slug: &str) {
        let path = code_file_path(slug);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        touch_later(&path, "// mine");
    }

    fn open_slug(app: &App) -> Option<&str> {
        match &app.page {
            Page::Problem(view) => Some(app.catalog.problems()[view.idx].slug.as_str()),
            _ => None,
        }
    }

    #[test]
    fn saving_another_problems_file_opens_nothing() {
        let mut app = app();
        save_solution("valid-parentheses");
        app.poll_disk();
        assert_eq!(open_slug(&app), None);

        let mut app = open("two-sum");
        app.poll_disk();
        save_solution("valid-parentheses");
        app.poll_disk();
        assert_eq!(open_slug(&app), Some("two-sum"));
        assert!(matches!(view(&mut app).run, RunState::Idle));
    }

    #[test]
    fn the_board_names_the_open_problem_in_the_session_and_clears_it_on_back() {
        let mut app = open_from_list("valid anagram");
        assert_eq!(session::load().problem.as_deref(), Some("valid-anagram"));
        press(&mut app, "b");
        assert_eq!(session::load().problem, None);
        handle_key(&mut app, KeyCode::Enter);
        assert_eq!(session::load().problem.as_deref(), Some("valid-anagram"));
    }

    #[test]
    fn going_back_right_after_opening_a_new_problem_stays_on_the_list() {
        let mut app = app();
        handle_key(&mut app, KeyCode::Enter);
        assert_eq!(open_slug(&app), Some("two-sum"));
        press(&mut app, "b");
        app.poll_disk();
        assert_eq!(open_slug(&app), None);
    }

    fn open_from_list(query: &str) -> App {
        let mut app = app();
        press(&mut app, &format!("/{query}"));
        handle_key(&mut app, KeyCode::Enter);
        handle_key(&mut app, KeyCode::Enter);
        app
    }

    #[test]
    fn opening_a_problem_with_a_suite_runs_it_without_a_key_press() {
        let mut app = open_from_list("two sum");
        assert!(matches!(view(&mut app).run, RunState::Running { .. }));
    }

    #[test]
    fn opening_a_problem_without_a_suite_says_so() {
        let mut app = open_from_list("meeting rooms");
        assert!(matches!(view(&mut app).run, RunState::NoTests));
    }

    fn type_number(app: &mut App, digits: &str) {
        press(app, digits);
        handle_key(app, KeyCode::Enter);
    }

    fn unlisted_page(app: &App) -> Option<&UnlistedPage> {
        match &app.page {
            Page::Unlisted(page) => Some(page),
            _ => None,
        }
    }

    #[test]
    fn typing_a_number_on_the_list_opens_that_problem() {
        let mut app = app();
        press(&mut app, "1");
        assert_eq!(app.goto, GoTo::Typing("1".into()));
        assert_eq!(open_slug(&app), None);
        handle_key(&mut app, KeyCode::Enter);
        assert_eq!(open_slug(&app), Some("two-sum"));
        assert_eq!(app.goto, GoTo::Closed);
    }

    #[test]
    fn more_digits_append_and_backspace_edits_the_number() {
        let mut app = app();
        press(&mut app, "429");
        handle_key(&mut app, KeyCode::Backspace);
        assert_eq!(app.goto, GoTo::Typing("42".into()));
        handle_key(&mut app, KeyCode::Enter);
        assert_eq!(open_slug(&app), Some("trapping-rain-water"));
    }

    #[test]
    fn esc_or_erasing_every_digit_cancels_without_moving() {
        let mut app = app();
        press(&mut app, "20");
        handle_key(&mut app, KeyCode::Esc);
        assert_eq!(app.goto, GoTo::Closed);
        press(&mut app, "2");
        handle_key(&mut app, KeyCode::Backspace);
        assert_eq!(app.goto, GoTo::Closed);
        assert_eq!(open_slug(&app), None);
        assert_eq!(app.selected(), Some(0));
    }

    #[test]
    fn keys_other_than_digits_do_nothing_while_typing_a_number() {
        let mut app = app();
        press(&mut app, "1qxbt/");
        assert_eq!(app.goto, GoTo::Typing("1".into()));
        assert!(!app.searching);
        assert!(app.progress.solved.is_empty());
        assert!(matches!(handle_key(&mut app, KeyCode::Char('q')), Action::None));
    }

    #[test]
    fn digits_typed_into_search_stay_in_the_search() {
        let mut app = app();
        press(&mut app, "/42");
        assert_eq!(app.query, "42");
        assert_eq!(app.goto, GoTo::Closed);
    }

    #[test]
    fn a_number_works_from_a_problem_page_too() {
        let mut app = open("two-sum");
        type_number(&mut app, "20");
        assert_eq!(open_slug(&app), Some("valid-parentheses"));
        assert_eq!(session::load().problem.as_deref(), Some("valid-parentheses"));
    }

    #[test]
    fn a_number_outside_grind_opens_its_unlisted_page_and_clears_the_session_problem() {
        let mut app = open("two-sum");
        session::set_problem(Some("two-sum"));
        type_number(&mut app, "6");
        let page = unlisted_page(&app).expect("unlisted page");
        assert_eq!(page.entry.title, "Zigzag Conversion");
        assert_eq!(session::load().problem, None);
        assert!(matches!(handle_key(&mut app, KeyCode::Char('o')), Action::OpenLink));
        press(&mut app, "b");
        assert!(matches!(app.page, Page::List));
    }

    #[test]
    fn a_number_from_the_unlisted_page_goes_on_to_the_next_problem() {
        let mut app = app();
        type_number(&mut app, "6");
        type_number(&mut app, "1");
        assert_eq!(open_slug(&app), Some("two-sum"));
    }

    #[test]
    fn an_unknown_number_says_so_and_the_next_key_works_as_usual() {
        let mut app = app();
        type_number(&mut app, "99999");
        assert_eq!(app.goto, GoTo::Missing(99999));
        assert_eq!(open_slug(&app), None);
        press(&mut app, "j");
        assert_eq!(app.goto, GoTo::Closed);
        assert_eq!(app.selected(), Some(app.filtered[1]));
        type_number(&mut app, "0");
        assert_eq!(app.goto, GoTo::Missing(0));
        type_number(&mut app, "1");
        assert_eq!(open_slug(&app), Some("two-sum"));
    }

    #[test]
    fn a_number_is_capped_at_six_digits() {
        let mut app = app();
        press(&mut app, "12345678");
        assert_eq!(app.goto, GoTo::Typing("123456".into()));
    }
}
