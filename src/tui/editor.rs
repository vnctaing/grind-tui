use crate::state::config_dir;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

// ── Editor config ─────────────────────────────────────────────────────────────

/// One configured editor. Stored in ~/.grind-tui/editors.json.
/// - detach = false → TUI suspends, waits for the editor to exit, reads file back
/// - detach = true  → editor is spawned in background, TUI auto-syncs on file save
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorDef {
    /// Display name shown in the UI
    pub name: String,
    /// Single character key to press (e.g. "e", "C")
    pub key: String,
    /// Command to invoke (e.g. "vim", "cursor", "nvim", "hx")
    pub command: String,
    /// If true, spawn without waiting (Cursor / VS Code style)
    #[serde(default)]
    pub detach: bool,
}

fn default_editors() -> Vec<EditorDef> {
    vec![
        EditorDef { name: "nvim".into(),   key: "e".into(), command: "nvim".into(),   detach: false },
        EditorDef { name: "vim".into(),    key: "v".into(), command: "vim".into(),    detach: false },
        EditorDef { name: "Cursor".into(), key: "C".into(), command: "cursor".into(), detach: true  },
        EditorDef { name: "VSCode".into(), key: "V".into(), command: "code".into(),   detach: true  },
    ]
}

fn editors_config_path() -> PathBuf {
    config_dir().join("editors.json")
}

pub fn load_editors() -> Vec<EditorDef> {
    let path = editors_config_path();
    if !path.exists() {
        // Write defaults so the user can discover and edit the file
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir).ok(); }
        let defaults = default_editors();
        if let Ok(json) = serde_json::to_string_pretty(&defaults) {
            std::fs::write(&path, json).ok();
        }
        return defaults;
    }
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(default_editors)
}

const ALLOWED_EDITORS: &[&str] = &[
    "vim", "nvim", "nano", "hx", "helix",
    "code", "cursor", "emacs", "micro", "vi",
];

pub fn is_trusted(ed: &EditorDef) -> bool {
    let binary = Path::new(&ed.command)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    ALLOWED_EDITORS.contains(&binary)
}

// ── Multiplexer panes ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Host { Herdr, Tmux }

impl Host {
    pub fn detect(var: impl Fn(&str) -> Option<String>) -> Option<Host> {
        let set = |key: &str| var(key).is_some_and(|v| !v.is_empty());
        if var("HERDR_ENV").as_deref() == Some("1") && set("HERDR_PANE_ID") {
            Some(Host::Herdr)
        } else if set("TMUX") {
            Some(Host::Tmux)
        } else {
            None
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Host::Herdr => "herdr",
            Host::Tmux => "tmux",
        }
    }
}

pub fn open_in_pane(host: Host, command: &str, file: &Path) -> Result<(), String> {
    let dir = file.parent().unwrap_or(Path::new("."));
    match host {
        Host::Tmux => {
            let mut split = Command::new("tmux");
            split.args(["split-window", "-h", "-c"]).arg(dir).arg(command).arg(file);
            run(&mut split, "tmux split-window").map(drop)
        }
        Host::Herdr => {
            let mut split = Command::new("herdr");
            split.args(["pane", "split", "--current", "--direction", "right", "--focus", "--cwd"]).arg(dir);
            let response = run(&mut split, "herdr pane split")?;
            let pane = herdr_pane_id(&response).ok_or("herdr pane split gave no pane id")?;
            let mut start = Command::new("herdr");
            start.args(["pane", "run", &pane, &shell_line(command, file)]);
            run(&mut start, "herdr pane run").map(drop)
        }
    }
}

fn run(cmd: &mut Command, what: &str) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("{what} failed: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{what} failed: {}", stderr.lines().next().unwrap_or("").trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn herdr_pane_id(response: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(response).ok()?;
    json.pointer("/result/pane/pane_id")?.as_str().map(str::to_owned)
}

/// `herdr pane run` types its text into the new pane's shell, so quote each word.
fn shell_line(command: &str, file: &Path) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    format!("{} {}", quote(command), quote(&file.to_string_lossy()))
}

// ── File helpers ──────────────────────────────────────────────────────────────

pub fn code_file_path(slug: &str) -> PathBuf {
    config_dir().join(format!("{slug}.js"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| vars.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
    }

    #[test]
    fn a_herdr_pane_is_detected_from_its_env_and_wins_over_tmux() {
        assert_eq!(Host::detect(env(&[("HERDR_ENV", "1"), ("HERDR_PANE_ID", "w1:p1")])), Some(Host::Herdr));
        assert_eq!(
            Host::detect(env(&[("HERDR_ENV", "1"), ("HERDR_PANE_ID", "w1:p1"), ("TMUX", "/tmp/s,1,0")])),
            Some(Host::Herdr)
        );
    }

    #[test]
    fn tmux_is_detected_from_tmux_and_nothing_else_means_no_host() {
        assert_eq!(Host::detect(env(&[("TMUX", "/tmp/s,1,0")])), Some(Host::Tmux));
        assert_eq!(Host::detect(env(&[("HERDR_ENV", "1")])), None);
        assert_eq!(Host::detect(env(&[("TMUX", "")])), None);
        assert_eq!(Host::detect(env(&[])), None);
    }

    #[test]
    fn the_new_herdr_pane_id_is_read_from_the_split_response() {
        let split = r#"{"id":"cli:pane:split","result":{"pane":{"pane_id":"wH:p7","tab_id":"wH:t2","workspace_id":"wH","focused":true},"type":"pane_split"}}"#;
        assert_eq!(herdr_pane_id(split), Some("wH:p7".into()));
        assert_eq!(herdr_pane_id(r#"{"error":{"message":"no such pane"}}"#), None);
        assert_eq!(herdr_pane_id("not json"), None);
    }

    #[test]
    fn a_path_with_spaces_and_quotes_survives_the_shell_in_the_herdr_pane() {
        assert_eq!(shell_line("nvim", Path::new("/h/it's here/a.js")), r#"'nvim' '/h/it'\''s here/a.js'"#);
    }
}
