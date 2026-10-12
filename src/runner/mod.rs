use serde::Deserialize;
use serde_json::value::RawValue;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const HARNESS_JS: &str = include_str!("harness.js");
const SUITES_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/tests.json"));

const WALL_CLOCK: Duration = Duration::from_secs(10);
const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";
const NO_NETWORK: &str = "(version 1)(allow default)(deny network*)";

pub struct Suites(HashMap<String, Box<RawValue>>);

impl Suites {
    pub fn embedded() -> Suites {
        Suites(serde_json::from_str(SUITES_JSON).expect("data/tests/*.json is valid JSON"))
    }

    pub fn get(&self, slug: &str) -> Option<&str> {
        self.0.get(slug).map(|raw| raw.get())
    }
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Report {
    Pass { total: u32 },
    Fail { passed: u32, total: u32, failure: Failure },
    LoadError { message: String },
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(try_from = "WireFailure")]
pub struct Failure {
    pub case: u32,
    pub example: bool,
    pub input: Vec<(String, String)>,
    pub expected: String,
    pub verdict: Verdict,
    pub logs: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Wrong { got: String },
    Threw { error: String },
    TimedOut,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireFailure {
    case: u32,
    example: bool,
    input: Vec<(String, String)>,
    expected: String,
    got: Option<String>,
    error: Option<String>,
    timed_out: bool,
    logs: Vec<String>,
}

impl TryFrom<WireFailure> for Failure {
    type Error = String;

    fn try_from(w: WireFailure) -> Result<Failure, String> {
        let verdict = match (w.timed_out, w.error, w.got) {
            (true, None, None) => Verdict::TimedOut,
            (false, Some(error), None) => Verdict::Threw { error },
            (false, None, Some(got)) => Verdict::Wrong { got },
            _ => return Err("a failure is exactly one of got, error, or timedOut".into()),
        };
        Ok(Failure { case: w.case, example: w.example, input: w.input, expected: w.expected, verdict, logs: w.logs })
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Report(Report),
    NodeMissing,
    NodeTooOld(String),
    Killed { after: Duration },
    Crashed { stderr_tail: String },
}

#[derive(Debug, Clone)]
pub enum Node {
    Ready { program: OsString, permission_flag: &'static str },
    Missing,
    TooOld(String),
}

impl Node {
    pub fn detect(program: &OsStr) -> Node {
        let Ok(out) = Command::new(program).arg("--version").stderr(Stdio::null()).output() else {
            return Node::Missing;
        };
        let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
        match permission_flag(&version) {
            Some(flag) => Node::Ready { program: program.to_owned(), permission_flag: flag },
            None => Node::TooOld(version),
        }
    }
}

fn permission_flag(version: &str) -> Option<&'static str> {
    let mut parts = version.strip_prefix('v')?.split('.').map(|p| p.parse::<u32>().ok());
    let (major, minor) = (parts.next()??, parts.next()??);
    let stable = match major {
        0..=19 => return None,
        20 | 21 => false,
        22 => minor >= 13,
        23 => minor >= 5,
        _ => true,
    };
    Some(if stable { "--permission" } else { "--experimental-permission" })
}

pub fn run(suite: &str, file: &Path) -> Outcome {
    static NODE: OnceLock<Node> = OnceLock::new();
    execute(NODE.get_or_init(|| Node::detect(OsStr::new("node"))), suite, file, WALL_CLOCK)
}

fn execute(node: &Node, suite: &str, file: &Path, wall_clock: Duration) -> Outcome {
    let (program, flag) = match node {
        Node::Ready { program, permission_flag } => (program, *permission_flag),
        Node::Missing => return Outcome::NodeMissing,
        Node::TooOld(version) => return Outcome::NodeTooOld(version.clone()),
    };
    let file = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let mut cmd = if Path::new(SANDBOX_EXEC).exists() {
        let mut c = Command::new(SANDBOX_EXEC);
        c.args(["-p", NO_NETWORK]).arg(program);
        c
    } else {
        Command::new(program)
    };
    cmd.arg(flag)
        .arg(format!("--allow-fs-read={}", file.display()))
        .arg("--max-old-space-size=256")
        .arg("-")
        .arg(&file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome::NodeMissing,
        Err(e) => return Outcome::Crashed { stderr_tail: format!("could not start node: {e}") },
    };

    let script = format!("const SUITE = {suite};\n{HARNESS_JS}");
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = std::thread::spawn(move || stdin.write_all(script.as_bytes()));
    let stdout = drain(child.stdout.take().expect("stdout is piped"));
    let stderr = drain(child.stderr.take().expect("stderr is piped"));

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed() >= wall_clock => {
                child.kill().ok();
                child.wait().ok();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break None,
        }
    };
    writer.join().ok();
    let (stdout, stderr) = (stdout.join().unwrap_or_default(), stderr.join().unwrap_or_default());
    if status.is_none() {
        return Outcome::Killed { after: wall_clock };
    }
    parse_output(&stdout, &stderr)
}

fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        pipe.read_to_end(&mut buf).ok();
        String::from_utf8_lossy(&buf).into_owned()
    })
}

fn parse_output(stdout: &str, stderr: &str) -> Outcome {
    let line = stdout.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
    match serde_json::from_str::<Report>(line) {
        Ok(report) => Outcome::Report(report),
        Err(e) => {
            let tail = tail(stderr, 12);
            Outcome::Crashed {
                stderr_tail: if tail.is_empty() { format!("the harness printed no report ({e})") } else { tail },
            }
        }
    }
}

fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn parse(line: &str) -> Outcome {
        parse_output(&format!("{line}\n"), "")
    }

    fn failure(verdict: Verdict, logs: &[&str]) -> Outcome {
        Outcome::Report(Report::Fail {
            passed: 11,
            total: 15,
            failure: Failure {
                case: 12,
                example: false,
                input: vec![("nums".into(), "[3,3]".into()), ("target".into(), "6".into())],
                expected: "[0,1]".into(),
                verdict,
                logs: logs.iter().map(|l| l.to_string()).collect(),
            },
        })
    }

    const FAIL_HEAD: &str = r#"{"status":"fail","passed":11,"total":15,"failure":{"case":12,"example":false,"input":[["nums","[3,3]"],["target","6"]],"expected":"[0,1]","#;

    #[test]
    fn pass_report_parses() {
        assert_eq!(parse(r#"{"status":"pass","total":15}"#), Outcome::Report(Report::Pass { total: 15 }));
    }

    #[test]
    fn wrong_answer_parses_into_got() {
        let line = format!(r#"{FAIL_HEAD}"got":"[0,0]","error":null,"timedOut":false,"logs":["a","b"]}}}}"#);
        assert_eq!(parse(&line), failure(Verdict::Wrong { got: "[0,0]".into() }, &["a", "b"]));
    }

    #[test]
    fn a_throw_parses_into_its_error() {
        let error = "TypeError: x is undefined\n    at twoSum (two-sum.js:4:12)";
        let line = format!(
            r#"{FAIL_HEAD}"got":null,"error":{},"timedOut":false,"logs":[]}}}}"#,
            serde_json::to_string(error).unwrap()
        );
        assert_eq!(parse(&line), failure(Verdict::Threw { error: error.into() }, &[]));
    }

    #[test]
    fn a_timeout_parses() {
        let line = format!(r#"{FAIL_HEAD}"got":null,"error":null,"timedOut":true,"logs":[]}}}}"#);
        assert_eq!(parse(&line), failure(Verdict::TimedOut, &[]));
    }

    #[test]
    fn load_errors_parse() {
        for message in [
            "SyntaxError: Unexpected token (two-sum.js:3:5)",
            "twoSum is not defined. Keep the starter's function name.",
        ] {
            let line = serde_json::json!({ "status": "load_error", "message": message }).to_string();
            assert_eq!(parse(&line), Outcome::Report(Report::LoadError { message: message.into() }));
        }
    }

    #[test]
    fn a_failure_with_two_verdicts_is_a_crash_not_a_guess() {
        let line = format!(r#"{FAIL_HEAD}"got":"[0,0]","error":"boom","timedOut":false,"logs":[]}}}}"#);
        assert!(matches!(parse(&line), Outcome::Crashed { .. }), "{:?}", parse(&line));
        let line = format!(r#"{FAIL_HEAD}"got":null,"error":null,"timedOut":false,"logs":[]}}}}"#);
        assert!(matches!(parse(&line), Outcome::Crashed { .. }));
    }

    #[test]
    fn no_report_is_a_crash_carrying_the_stderr_tail() {
        let stderr = "<--- Last few GCs --->\nFATAL ERROR: Reached heap limit Allocation failed - JavaScript heap out of memory\n";
        let Outcome::Crashed { stderr_tail } = parse_output("", stderr) else { panic!() };
        assert!(stderr_tail.ends_with("JavaScript heap out of memory"), "{stderr_tail}");
        let Outcome::Crashed { stderr_tail } = parse_output("not json\n", "") else { panic!() };
        assert!(stderr_tail.starts_with("the harness printed no report"), "{stderr_tail}");
        assert!(matches!(parse(r#"{"status":"maybe"}"#), Outcome::Crashed { .. }));
    }

    #[test]
    fn the_report_is_the_last_stdout_line() {
        let out = "stray\n{\"status\":\"pass\",\"total\":3}\n\n";
        assert_eq!(parse_output(out, ""), Outcome::Report(Report::Pass { total: 3 }));
    }

    #[test]
    fn permission_flag_follows_the_node_version() {
        for (version, flag) in [
            ("v18.19.0", None),
            ("v20.11.1", Some("--experimental-permission")),
            ("v22.12.0", Some("--experimental-permission")),
            ("v22.13.0", Some("--permission")),
            ("v23.4.0", Some("--experimental-permission")),
            ("v23.5.0", Some("--permission")),
            ("v24.0.0", Some("--permission")),
            ("garbage", None),
        ] {
            assert_eq!(permission_flag(version), flag, "{version}");
        }
    }

    #[test]
    fn every_embedded_suite_names_its_own_catalog_slug() {
        let catalog = Catalog::embedded();
        let suites = Suites::embedded();
        assert!(!suites.0.is_empty());
        for (slug, raw) in &suites.0 {
            #[derive(Deserialize)]
            struct Head { slug: String }
            let head: Head = serde_json::from_str(raw.get()).unwrap_or_else(|e| panic!("{slug}: {e}"));
            assert_eq!(&head.slug, slug);
            assert!(catalog.problems().iter().any(|p| &p.slug == slug), "{slug} is not in the catalog");
        }
    }

    #[test]
    fn the_embedded_bundle_stays_within_the_phase_one_budget() {
        assert!(SUITES_JSON.len() < 400 * 1024, "{} bytes embedded", SUITES_JSON.len());
    }

    #[test]
    fn a_problem_without_a_suite_has_none() {
        let suites = Suites::embedded();
        assert!(suites.get("two-sum").is_some_and(|s| s.contains("twoSum")));
        assert!(suites.get("meeting-rooms").is_none());
    }

    const SUITE: &str = r#"{"slug":"two-sum","kind":"function","entry":"twoSum","inputs":["nums","target"],
        "params":null,"output":"json","check":"unordered",
        "cases":[{"in":[[2,7,11,15],9],"out":[0,1],"example":true},{"in":[[3,3],6],"out":[0,1]}]}"#;

    const CORRECT: &str = "var twoSum = function(nums, target) {\n  const seen = new Map();\n  for (let i = 0; i < nums.length; i++) {\n    if (seen.has(target - nums[i])) return [seen.get(target - nums[i]), i];\n    seen.set(nums[i], i);\n  }\n};\n";

    fn node() -> Option<Node> {
        match Node::detect(OsStr::new("node")) {
            node @ Node::Ready { .. } => Some(node),
            other => {
                eprintln!("skipping: no usable node on PATH ({other:?})");
                None
            }
        }
    }

    fn solve(source: &str) -> Option<Outcome> {
        solve_within(source, WALL_CLOCK)
    }

    fn solve_within(source: &str, wall_clock: Duration) -> Option<Outcome> {
        let node = node()?;
        let dir = crate::state::config_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("two-sum.js");
        std::fs::write(&file, source).unwrap();
        Some(execute(&node, SUITE, &file, wall_clock))
    }

    #[test]
    fn a_correct_solution_passes() {
        let Some(outcome) = solve(CORRECT) else { return };
        assert_eq!(outcome, Outcome::Report(Report::Pass { total: 2 }));
    }

    #[test]
    fn a_wrong_answer_reports_the_first_failing_case() {
        let Some(outcome) = solve("var twoSum = function(nums) { console.log('n', nums.length); return [0, 0]; };") else { return };
        let Outcome::Report(Report::Fail { passed: 0, total: 2, failure }) = outcome else { panic!("{outcome:?}") };
        assert_eq!(failure.case, 1);
        assert_eq!(failure.input, vec![("nums".into(), "[2,7,11,15]".into()), ("target".into(), "9".into())]);
        assert_eq!(failure.expected, "[0,1]");
        assert_eq!(failure.verdict, Verdict::Wrong { got: "[0,0]".into() });
        assert_eq!(failure.logs, vec!["n 4".to_string()]);
    }

    #[test]
    fn a_throw_names_the_solution_file_and_line() {
        let Some(outcome) = solve("var twoSum = function() {\n  return null.next;\n};") else { return };
        let Outcome::Report(Report::Fail { failure, .. }) = outcome else { panic!("{outcome:?}") };
        let Verdict::Threw { error } = failure.verdict else { panic!("{:?}", failure.verdict) };
        assert!(error.starts_with("TypeError"), "{error}");
        assert!(error.contains("two-sum.js:2"), "{error}");
    }

    #[test]
    fn an_infinite_loop_times_out_its_case() {
        let Some(outcome) = solve("var twoSum = function() { while (true) {} };") else { return };
        let Outcome::Report(Report::Fail { failure, .. }) = outcome else { panic!("{outcome:?}") };
        assert_eq!(failure.verdict, Verdict::TimedOut);
    }

    #[test]
    fn a_syntax_error_is_a_load_error() {
        let Some(outcome) = solve("var twoSum = function() {\n  }}\n") else { return };
        let Outcome::Report(Report::LoadError { message }) = outcome else { panic!("{outcome:?}") };
        assert!(message.starts_with("SyntaxError"), "{message}");
    }

    #[test]
    fn a_renamed_entry_is_a_load_error_naming_it() {
        let Some(outcome) = solve("var two_sum = () => [0, 1];") else { return };
        let Outcome::Report(Report::LoadError { message }) = outcome else { panic!("{outcome:?}") };
        assert!(message.contains("twoSum"), "{message}");
    }

    #[test]
    fn a_hang_outside_any_case_is_killed_at_the_wall_clock() {
        let hang = format!("{CORRECT}(async () => {{ for (;;) await null; }})();\n");
        let started = Instant::now();
        let Some(outcome) = solve_within(&hang, Duration::from_secs(1)) else { return };
        assert_eq!(outcome, Outcome::Killed { after: Duration::from_secs(1) });
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    }

    #[test]
    fn the_solution_cannot_write_files_or_reach_require() {
        let source = format!("{CORRECT}var leaked = typeof require + typeof process;\nvar twoSumReal = twoSum;\ntwoSum = function(n, t) {{ if (leaked !== 'undefinedundefined') throw new Error(leaked); return twoSumReal(n, t); }};\n");
        let Some(outcome) = solve(&source) else { return };
        assert_eq!(outcome, Outcome::Report(Report::Pass { total: 2 }));
    }

    #[test]
    fn a_missing_node_binary_is_node_missing() {
        let absent = crate::state::config_dir().join("no-such-dir").join("node");
        let node = Node::detect(absent.as_os_str());
        assert!(matches!(node, Node::Missing), "{node:?}");
        assert_eq!(execute(&node, SUITE, Path::new("two-sum.js"), WALL_CLOCK), Outcome::NodeMissing);
    }
}
