use crate::catalog::Catalog;
use crate::session::{self, Session, Swap};
use crate::tui::seed_solution;
use std::path::Path;
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const WAITING: &str = "Waiting for grind…";
const PICK: &str = "Pick a problem in grind";
const TICK: Duration = Duration::from_millis(250);

/// What the board shows, as far as `grind code` cares.
#[derive(Debug, PartialEq)]
enum Board {
    Missing,
    OnList,
    On(String),
}

impl Board {
    fn of(session: &Session, catalog: &Catalog) -> Board {
        match (&session.read, &session.problem) {
            (None, _) => Board::Missing,
            (Some(_), Some(slug)) if catalog.problems().iter().any(|p| &p.slug == slug) => Board::On(slug.clone()),
            (Some(_), _) => Board::OnList,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Editor<'a> {
    Closed,
    Showing(&'a str),
    /// The editor process ended this tick while showing this problem.
    Exited(&'a str),
}

#[derive(Debug, PartialEq)]
enum Step {
    Say(&'static str),
    Open(String),
    Switch(String),
    Stay,
    Done,
}

/// Quitting the editor on the problem the board still shows ends `grind code`;
/// quitting it after the board moved on (the only way a Restart editor switches)
/// reopens it on the new problem.
fn next(swap: &Swap, editor: Editor, board: &Board) -> Step {
    let showing = match editor {
        Editor::Exited(slug) if *board == Board::On(slug.into()) => return Step::Done,
        Editor::Exited(_) | Editor::Closed => None,
        Editor::Showing(slug) => Some(slug),
    };
    match (showing, board) {
        (None, Board::Missing) => Step::Say(WAITING),
        (None, Board::OnList) => Step::Say(PICK),
        (None, Board::On(slug)) => Step::Open(slug.clone()),
        (Some(open), Board::On(slug)) if open != slug && !matches!(swap, Swap::Restart) => Step::Switch(slug.clone()),
        (Some(_), _) => Step::Stay,
    }
}

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn request_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

fn trap_stop_signals() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: the handler only stores to an atomic, which is async-signal-safe.
        unsafe { libc::signal(signal, request_stop as *const () as libc::sighandler_t) };
    }
}

/// Runs `editor` on the board's problem until the user quits it there, or Ctrl-C.
/// GUI editors (Swap::Cli) are opened with their reuse-window CLI, which returns
/// at once, so `grind code` keeps the claim until Ctrl-C instead of until the editor exits.
pub fn run(editor: &str) -> ExitCode {
    let _claim = match session::claim_write(editor) {
        Ok(claim) => claim,
        Err(busy) => {
            eprintln!("{busy}");
            return ExitCode::FAILURE;
        }
    };
    let Some(swap) = session::load().write.map(|w| w.swap) else {
        eprintln!("grind code: could not record the session in ~/.grind-tui/session.json.");
        return ExitCode::FAILURE;
    };
    trap_stop_signals();
    let socket = match &swap {
        Swap::Nvim { socket } => Some(socket.as_path()),
        _ => None,
    };
    if let Some(socket) = socket {
        std::fs::remove_file(socket).ok();
    }
    let result = drive(editor, &swap, socket);
    if let Some(socket) = socket {
        std::fs::remove_file(socket).ok();
    }
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("grind code: could not run {editor}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn drive(editor: &str, swap: &Swap, socket: Option<&Path>) -> std::io::Result<()> {
    let catalog = Catalog::embedded();
    let mut child: Option<Child> = None;
    let mut showing: Option<String> = None;
    let mut said = None;
    loop {
        if STOP.load(Ordering::SeqCst) {
            if let Some(mut child) = child {
                let pid = libc::pid_t::try_from(child.id()).unwrap_or(0);
                // SAFETY: plain kill(2) on our own child, which we then reap.
                unsafe { libc::kill(pid, libc::SIGTERM) };
                child.wait().ok();
            }
            return Ok(());
        }
        let exited = match child.as_mut().map(Child::try_wait).transpose()? {
            Some(Some(_)) => {
                child = None;
                true
            }
            _ => false,
        };
        let board = Board::of(&session::load(), &catalog);
        let state = match (&showing, exited) {
            (Some(slug), true) => Editor::Exited(slug),
            (Some(slug), false) => Editor::Showing(slug),
            (None, _) => Editor::Closed,
        };
        match next(swap, state, &board) {
            Step::Done => return Ok(()),
            Step::Stay => {}
            Step::Say(message) => {
                if showing.take().is_some() {
                    session::set_open(None);
                }
                if said != Some(message) {
                    println!("{message}");
                    said = Some(message);
                }
            }
            Step::Open(slug) => {
                let file = seed(&catalog, &slug);
                child = open(editor, swap, socket, &file)?;
                session::set_open(Some(&slug));
                showing = Some(slug);
                said = None;
            }
            Step::Switch(slug) => {
                if switch(editor, swap, &seed(&catalog, &slug)) {
                    session::set_open(Some(&slug));
                    showing = Some(slug);
                }
            }
        }
        std::thread::sleep(TICK);
    }
}

fn seed(catalog: &Catalog, slug: &str) -> std::path::PathBuf {
    let problem = catalog.problems().iter().find(|p| p.slug == slug).expect("Board::On holds a catalog slug");
    seed_solution(problem)
}

fn words(command: &str) -> (String, Vec<String>) {
    let mut words = command.split_whitespace().map(str::to_owned);
    (words.next().unwrap_or_default(), words.collect())
}

/// Terminal editors run as our child on this tty; GUI editors are handed the file and return.
fn open(editor: &str, swap: &Swap, socket: Option<&Path>, file: &Path) -> std::io::Result<Option<Child>> {
    let (program, mut args) = words(editor);
    match swap {
        Swap::Cli { .. } => {
            let status = cli(swap, file)?;
            if !status.success() {
                return Err(std::io::Error::other(format!("{status}")));
            }
            println!("Editing {} in {program}. Ctrl-C to stop.", file.display());
            Ok(None)
        }
        Swap::Nvim { .. } | Swap::Restart => {
            if let Some(socket) = socket {
                std::fs::remove_file(socket).ok();
                args.extend(["--listen".into(), socket.display().to_string()]);
            }
            Command::new(program).args(args).arg(file).spawn().map(Some)
        }
    }
}

fn cli(swap: &Swap, file: &Path) -> std::io::Result<std::process::ExitStatus> {
    let Swap::Cli { program } = swap else { unreachable!("cli is only called for Swap::Cli") };
    let (program, args) = words(program);
    Command::new(program).args(args).arg(file).stdin(Stdio::null()).status()
}

/// Moves a running editor to `file`; false means try again next tick.
fn switch(editor: &str, swap: &Swap, file: &Path) -> bool {
    let status = match swap {
        Swap::Nvim { socket } => Command::new(words(editor).0)
            .arg("--server")
            .arg(socket)
            .arg("--remote")
            .arg(file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status(),
        Swap::Cli { .. } => cli(swap, file),
        Swap::Restart => return false,
    };
    status.is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Peer;
    use std::path::PathBuf;

    fn nvim() -> Swap {
        Swap::Nvim { socket: PathBuf::from("/h/.grind-tui/nvim.sock") }
    }

    fn code() -> Swap {
        Swap::Cli { program: "code -r".into() }
    }

    fn on(slug: &str) -> Board {
        Board::On(slug.into())
    }

    #[test]
    fn with_no_editor_open_it_waits_for_the_board_then_for_a_pick_then_opens() {
        for swap in [nvim(), code(), Swap::Restart] {
            assert_eq!(next(&swap, Editor::Closed, &Board::Missing), Step::Say("Waiting for grind…"));
            assert_eq!(next(&swap, Editor::Closed, &Board::OnList), Step::Say("Pick a problem in grind"));
            assert_eq!(next(&swap, Editor::Closed, &on("two-sum")), Step::Open("two-sum".into()));
        }
    }

    #[test]
    fn nvim_and_gui_editors_follow_the_board_in_place() {
        for swap in [nvim(), code()] {
            assert_eq!(next(&swap, Editor::Showing("two-sum"), &on("valid-parentheses")), Step::Switch("valid-parentheses".into()));
            assert_eq!(next(&swap, Editor::Showing("two-sum"), &on("two-sum")), Step::Stay);
        }
    }

    #[test]
    fn a_restart_editor_is_left_alone_until_it_quits_then_reopens_on_the_new_problem() {
        assert_eq!(next(&Swap::Restart, Editor::Showing("two-sum"), &on("valid-parentheses")), Step::Stay);
        assert_eq!(next(&Swap::Restart, Editor::Exited("two-sum"), &on("valid-parentheses")), Step::Open("valid-parentheses".into()));
    }

    #[test]
    fn quitting_the_editor_on_the_boards_problem_ends_grind_code() {
        for swap in [nvim(), Swap::Restart] {
            assert_eq!(next(&swap, Editor::Exited("two-sum"), &on("two-sum")), Step::Done);
        }
    }

    #[test]
    fn quitting_after_the_board_left_the_problem_goes_back_to_waiting() {
        assert_eq!(next(&Swap::Restart, Editor::Exited("two-sum"), &Board::OnList), Step::Say("Pick a problem in grind"));
        assert_eq!(next(&nvim(), Editor::Exited("two-sum"), &Board::Missing), Step::Say("Waiting for grind…"));
    }

    #[test]
    fn the_editor_stays_put_when_the_board_goes_back_to_the_list_or_closes() {
        for swap in [nvim(), code(), Swap::Restart] {
            assert_eq!(next(&swap, Editor::Showing("two-sum"), &Board::OnList), Step::Stay);
            assert_eq!(next(&swap, Editor::Showing("two-sum"), &Board::Missing), Step::Stay);
        }
    }

    #[test]
    fn the_board_counts_only_while_it_lives_and_only_on_a_known_problem() {
        let catalog = Catalog::embedded();
        let live = |problem: Option<&str>| Session { read: Some(Peer { pid: 1 }), write: None, problem: problem.map(str::to_owned) };
        assert_eq!(Board::of(&Session { problem: Some("two-sum".into()), ..Session::default() }, &catalog), Board::Missing);
        assert_eq!(Board::of(&live(None), &catalog), Board::OnList);
        assert_eq!(Board::of(&live(Some("not-a-problem")), &catalog), Board::OnList);
        assert_eq!(Board::of(&live(Some("two-sum")), &catalog), on("two-sum"));
    }
}
