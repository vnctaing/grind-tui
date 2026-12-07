use crate::state::config_dir;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub read: Option<Peer>,
    pub write: Option<WritePeer>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Peer {
    pub pid: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WritePeer {
    pub pid: u32,
    pub editor: String,
    pub swap: Swap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Swap {
    Nvim { socket: PathBuf },
    Cli { program: String },
    Restart,
}

impl Swap {
    /// How `grind code` moves `editor` to another file without restarting it.
    pub fn for_editor(editor: &str, dir: &Path) -> Swap {
        let program = editor.split_whitespace().next().unwrap_or_default();
        let cli = |program: &str| Swap::Cli { program: program.into() };
        match Path::new(program).file_name().and_then(|n| n.to_str()).unwrap_or_default() {
            "nvim" => Swap::Nvim { socket: dir.join("nvim.sock") },
            "code" => cli("code -r"),
            "cursor" => cli("cursor -r"),
            "zed" => cli("zed"),
            "subl" => cli("subl"),
            "emacsclient" => cli("emacsclient -n"),
            _ => Swap::Restart,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side { Read, Write }

#[derive(Debug, PartialEq, Eq)]
pub struct Busy {
    pub side: Side,
    pub pid: u32,
}

impl fmt::Display for Busy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.side {
            Side::Read => write!(f, "grind is already open in another pane."),
            Side::Write => write!(f, "grind code is already open in another pane."),
        }
    }
}

/// Holds one side of the session; dropping it frees that side. Releasing the
/// read side also clears `problem`, because only the board chooses it.
#[derive(Debug)]
pub struct Guard {
    dir: PathBuf,
    side: Side,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let me = std::process::id();
        let side = self.side;
        update(&self.dir, |s| match side {
            Side::Read if s.read.as_ref().is_some_and(|p| p.pid == me) => {
                s.read = None;
                s.problem = None;
            }
            Side::Write if s.write.as_ref().is_some_and(|p| p.pid == me) => s.write = None,
            _ => {}
        })
        .ok();
    }
}

pub fn claim_read() -> Result<Guard, Busy> {
    claim(&config_dir(), Side::Read, |s, pid| {
        if let Some(holder) = s.read.as_ref().filter(|p| p.pid != pid) {
            return Err(Busy { side: Side::Read, pid: holder.pid });
        }
        s.read = Some(Peer { pid });
        Ok(())
    })
}

#[cfg_attr(not(test), expect(dead_code, reason = "grind code claims the write side with this"))]
pub fn claim_write(editor: &str) -> Result<Guard, Busy> {
    let dir = config_dir();
    claim(&dir, Side::Write, |s, pid| {
        if let Some(holder) = s.write.as_ref().filter(|p| p.pid != pid) {
            return Err(Busy { side: Side::Write, pid: holder.pid });
        }
        s.write = Some(WritePeer { pid, editor: editor.into(), swap: Swap::for_editor(editor, &dir) });
        Ok(())
    })
}

/// The session as the live processes hold it: a peer whose process is gone is dropped.
pub fn load() -> Session {
    load_in(&config_dir())
}

pub fn set_problem(slug: Option<&str>) {
    update(&config_dir(), |s| s.problem = slug.map(str::to_owned)).ok();
}

fn claim(dir: &Path, side: Side, take: impl FnOnce(&mut Session, u32) -> Result<(), Busy>) -> Result<Guard, Busy> {
    let mut outcome = Ok(());
    update(dir, |s| outcome = take(s, std::process::id())).ok();
    outcome.map(|()| Guard { dir: dir.into(), side })
}

fn load_in(dir: &Path) -> Session {
    let mut session: Session = std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    if session.read.as_ref().is_some_and(|p| !alive(p.pid)) {
        session.read = None;
    }
    if session.write.as_ref().is_some_and(|p| !alive(p.pid)) {
        session.write = None;
    }
    session
}

const FILE: &str = "session.json";

/// Read-modify-write under an exclusive lock, so the board setting `problem`
/// and `grind code` claiming its side never lose each other's change.
fn update(dir: &Path, change: impl FnOnce(&mut Session)) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let lock = File::create(dir.join("session.lock"))?;
    // SAFETY: flock on a descriptor this function owns; the lock ends when `lock` closes.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut session = load_in(dir);
    change(&mut session);
    write_atomically(&dir.join(FILE), &serde_json::to_vec_pretty(&session)?)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

fn alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else { return false };
    if pid <= 0 {
        return false;
    }
    // SAFETY: signal 0 only checks that the process exists; nothing is sent.
    let signalled = unsafe { libc::kill(pid, 0) } == 0;
    signalled || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    struct Sleeper(Child);

    impl Sleeper {
        fn start() -> Sleeper {
            Sleeper(Command::new("sleep").arg("600").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap())
        }

        fn pid(&self) -> u32 {
            self.0.id()
        }

        fn kill(mut self) -> u32 {
            let pid = self.pid();
            self.0.kill().unwrap();
            self.0.wait().unwrap();
            pid
        }
    }

    impl Drop for Sleeper {
        fn drop(&mut self) {
            self.0.kill().ok();
            self.0.wait().ok();
        }
    }

    fn seed(dir: &Path, session: &Session) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(FILE), serde_json::to_vec(session).unwrap()).unwrap();
    }

    fn on_disk(dir: &Path) -> Session {
        serde_json::from_slice(&std::fs::read(dir.join(FILE)).unwrap()).unwrap()
    }

    fn held_by(pid: u32) -> Session {
        Session {
            read: Some(Peer { pid }),
            write: Some(WritePeer { pid, editor: "vim".into(), swap: Swap::Restart }),
            problem: Some("two-sum".into()),
        }
    }

    #[test]
    fn the_first_board_takes_the_read_side_and_frees_it_on_exit() {
        let dir = config_dir();
        let guard = claim_read().unwrap();
        set_problem(Some("two-sum"));
        assert_eq!(load(), Session { read: Some(Peer { pid: std::process::id() }), write: None, problem: Some("two-sum".into()) });
        drop(guard);
        assert_eq!(on_disk(&dir), Session::default());
    }

    #[test]
    fn a_live_holder_refuses_a_second_claim_on_its_side_only() {
        let dir = config_dir();
        let other = Sleeper::start();
        seed(&dir, &Session { read: Some(Peer { pid: other.pid() }), ..Session::default() });

        let busy = claim_read().unwrap_err();
        assert_eq!(busy, Busy { side: Side::Read, pid: other.pid() });
        assert_eq!(busy.to_string(), "grind is already open in another pane.");
        assert_eq!(on_disk(&dir).read, Some(Peer { pid: other.pid() }));

        let _write = claim_write("nvim").unwrap();
        assert_eq!(load().read, Some(Peer { pid: other.pid() }));
    }

    #[test]
    fn a_second_editor_is_refused_while_the_first_lives() {
        let dir = config_dir();
        let other = Sleeper::start();
        seed(&dir, &held_by(other.pid()));
        let busy = claim_write("nvim").unwrap_err();
        assert_eq!(busy, Busy { side: Side::Write, pid: other.pid() });
        assert_eq!(busy.to_string(), "grind code is already open in another pane.");
    }

    #[test]
    fn a_claim_left_by_a_killed_process_is_free() {
        let dir = config_dir();
        let dead = Sleeper::start().kill();
        seed(&dir, &held_by(dead));

        assert_eq!(load(), Session { problem: Some("two-sum".into()), ..Session::default() });
        let _read = claim_read().unwrap();
        let _write = claim_write("code --wait").unwrap();
        let me = std::process::id();
        assert_eq!(
            on_disk(&dir),
            Session {
                read: Some(Peer { pid: me }),
                write: Some(WritePeer { pid: me, editor: "code --wait".into(), swap: Swap::Cli { program: "code -r".into() } }),
                problem: Some("two-sum".into()),
            }
        );
    }

    #[test]
    fn dropping_the_write_side_keeps_the_boards_claim_and_problem() {
        let dir = config_dir();
        let _read = claim_read().unwrap();
        set_problem(Some("valid-anagram"));
        drop(claim_write("nvim").unwrap());
        let s = on_disk(&dir);
        assert_eq!((s.read.is_some(), s.write, s.problem.as_deref()), (true, None, Some("valid-anagram")));
    }

    #[test]
    fn a_guard_never_releases_a_claim_someone_else_took_over() {
        let dir = config_dir();
        let guard = claim_read().unwrap();
        let next = Sleeper::start();
        seed(&dir, &Session { read: Some(Peer { pid: next.pid() }), ..Session::default() });
        drop(guard);
        assert_eq!(on_disk(&dir).read, Some(Peer { pid: next.pid() }));
    }

    #[test]
    fn a_missing_or_corrupt_file_is_an_empty_session() {
        let dir = config_dir();
        assert_eq!(load(), Session::default());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), "{\"read\": {\"pi").unwrap();
        assert_eq!(load(), Session::default());
        assert!(claim_read().is_ok());
    }

    #[test]
    fn each_editor_gets_the_swap_it_supports() {
        let dir = Path::new("/h/.grind-tui");
        let cases = [
            ("nvim", Swap::Nvim { socket: dir.join("nvim.sock") }),
            ("/opt/homebrew/bin/nvim", Swap::Nvim { socket: dir.join("nvim.sock") }),
            ("code --wait", Swap::Cli { program: "code -r".into() }),
            ("cursor", Swap::Cli { program: "cursor -r".into() }),
            ("zed", Swap::Cli { program: "zed".into() }),
            ("subl -w", Swap::Cli { program: "subl".into() }),
            ("emacsclient -t", Swap::Cli { program: "emacsclient -n".into() }),
            ("vim", Swap::Restart),
            ("hx", Swap::Restart),
            ("", Swap::Restart),
        ];
        for (editor, swap) in cases {
            assert_eq!(Swap::for_editor(editor, dir), swap, "{editor:?}");
        }
    }

    #[test]
    fn a_reader_never_sees_a_half_written_session() {
        let dir = config_dir();
        let long = "x".repeat(64 * 1024);
        update(&dir, |s| s.problem = Some(long.clone())).unwrap();
        let writer = {
            let dir = dir.clone();
            std::thread::spawn(move || {
                for i in 0..300 {
                    update(&dir, |s| s.problem = Some(format!("{long}{i}"))).unwrap();
                }
            })
        };
        while !writer.is_finished() {
            let bytes = std::fs::read(dir.join(FILE)).unwrap();
            assert!(serde_json::from_slice::<Session>(&bytes).is_ok(), "read {} bytes of a partial file", bytes.len());
        }
        writer.join().unwrap();
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }
}
