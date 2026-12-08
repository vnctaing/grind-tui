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

#[derive(Debug, PartialEq)]
pub enum Report {
    Pass { total: u32, timing: Timing },
    Fail { passed: u32, total: u32, stopped_at: Option<u32>, failure: Failure, timing: Timing },
    LoadError { message: String, timing: Timing },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timing {
    pub took: Duration,
    pub finished_at: ClockTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl ClockTime {
    fn now() -> ClockTime {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()) as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        unsafe { libc::localtime_r(&secs, &mut tm) };
        let field = |v: libc::c_int| u8::try_from(v).unwrap_or(0);
        ClockTime { hour: field(tm.tm_hour), minute: field(tm.tm_min), second: field(tm.tm_sec) }
    }
}

impl std::fmt::Display for ClockTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum WireReport {
    Pass { total: u32 },
    Fail {
        passed: u32,
        total: u32,
        #[serde(rename = "stoppedAt")]
        stopped_at: Option<u32>,
        failure: Failure,
    },
    LoadError { message: String },
}

impl WireReport {
    fn timed(self, timing: Timing) -> Result<Report, String> {
        Ok(match self {
            WireReport::Pass { total } => Report::Pass { total, timing },
            WireReport::Fail { passed, total, stopped_at, failure } => {
                if failure.verdict == Verdict::TimedOut && stopped_at != Some(failure.case) {
                    return Err("a timed-out case must be where the run stopped".into());
                }
                Report::Fail { passed, total, stopped_at, failure, timing }
            }
            WireReport::LoadError { message } => Report::LoadError { message, timing },
        })
    }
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
    Wrong { got: String, difference: Option<String> },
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
    difference: Option<String>,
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
            (false, None, Some(got)) => Verdict::Wrong { got, difference: w.difference },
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
    let start = Instant::now();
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
    parse_output(&stdout, &stderr, Timing { took: start.elapsed(), finished_at: ClockTime::now() })
}

fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        pipe.read_to_end(&mut buf).ok();
        String::from_utf8_lossy(&buf).into_owned()
    })
}

fn parse_output(stdout: &str, stderr: &str, timing: Timing) -> Outcome {
    let line = stdout.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
    let report = serde_json::from_str::<WireReport>(line).map_err(|e| e.to_string()).and_then(|w| w.timed(timing));
    match report {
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

    const TIMING: Timing = Timing { took: Duration::from_millis(42), finished_at: ClockTime { hour: 14, minute: 3, second: 12 } };

    fn parse(line: &str) -> Outcome {
        parse_output(&format!("{line}\n"), "", TIMING)
    }

    fn failure(verdict: Verdict, logs: &[&str]) -> Outcome {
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
                logs: logs.iter().map(|l| l.to_string()).collect(),
            },
        })
    }

    const FAIL_HEAD: &str = r#"{"status":"fail","passed":11,"total":15,"stoppedAt":null,"failure":{"case":12,"example":false,"input":[["nums","[3,3]"],["target","6"]],"expected":"[0,1]","#;

    #[test]
    fn pass_report_parses() {
        assert_eq!(parse(r#"{"status":"pass","total":15}"#), Outcome::Report(Report::Pass { total: 15, timing: TIMING }));
    }

    #[test]
    fn wrong_answer_parses_into_got() {
        let line = format!(r#"{FAIL_HEAD}"got":"[0,0]","difference":"first difference at [1]: expected 1, got 0","error":null,"timedOut":false,"logs":["a","b"]}}}}"#);
        let difference = Some("first difference at [1]: expected 1, got 0".into());
        assert_eq!(parse(&line), failure(Verdict::Wrong { got: "[0,0]".into(), difference }, &["a", "b"]));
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
    fn a_timeout_parses_with_where_the_run_stopped() {
        let head = FAIL_HEAD.replace(r#""stoppedAt":null"#, r#""stoppedAt":12"#);
        let line = format!(r#"{head}"got":null,"error":null,"timedOut":true,"logs":[]}}}}"#);
        assert_eq!(parse(&line), failure(Verdict::TimedOut, &[]));
        let unstopped = format!(r#"{FAIL_HEAD}"got":null,"error":null,"timedOut":true,"logs":[]}}}}"#);
        assert!(matches!(parse(&unstopped), Outcome::Crashed { .. }), "{:?}", parse(&unstopped));
    }

    #[test]
    fn load_errors_parse() {
        for message in [
            "SyntaxError: Unexpected token (two-sum.js:3:5)",
            "twoSum is not defined. Keep the starter's function name.",
        ] {
            let line = serde_json::json!({ "status": "load_error", "message": message }).to_string();
            assert_eq!(parse(&line), Outcome::Report(Report::LoadError { message: message.into(), timing: TIMING }));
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
        let Outcome::Crashed { stderr_tail } = parse_output("", stderr, TIMING) else { panic!() };
        assert!(stderr_tail.ends_with("JavaScript heap out of memory"), "{stderr_tail}");
        let Outcome::Crashed { stderr_tail } = parse_output("not json\n", "", TIMING) else { panic!() };
        assert!(stderr_tail.starts_with("the harness printed no report"), "{stderr_tail}");
        assert!(matches!(parse(r#"{"status":"maybe"}"#), Outcome::Crashed { .. }));
    }

    #[test]
    fn the_report_is_the_last_stdout_line() {
        let out = "stray\n{\"status\":\"pass\",\"total\":3}\n\n";
        assert_eq!(parse_output(out, "", TIMING), Outcome::Report(Report::Pass { total: 3, timing: TIMING }));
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
    fn the_embedded_bundle_has_room_for_a_suite_per_catalog_problem() {
        let budget = 640 * 1024;
        assert!(
            SUITES_JSON.len() < budget,
            "{} bytes embedded; the budget is about 3.3 KB a suite for all 167 catalog problems plus 15% slack",
            SUITES_JSON.len()
        );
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
        run_suite(SUITE, source, wall_clock)
    }

    fn run_suite(suite: &str, source: &str, wall_clock: Duration) -> Option<Outcome> {
        let node = node()?;
        let dir = crate::state::config_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("two-sum.js");
        std::fs::write(&file, source).unwrap();
        Some(execute(&node, suite, &file, wall_clock))
    }

    fn suite_of(check: &str, cases: serde_json::Value) -> String {
        serde_json::json!({ "slug": "two-sum", "kind": "function", "entry": "f", "inputs": ["n"], "params": null,
            "output": "json", "check": check, "cases": cases }).to_string()
    }

    fn first_failure(suite: &str, source: &str) -> Option<((u32, u32, Option<u32>), Failure)> {
        let outcome = run_suite(suite, source, WALL_CLOCK)?;
        let Outcome::Report(Report::Fail { passed, total, stopped_at, failure, .. }) = outcome else { panic!("{outcome:?}") };
        Some(((passed, total, stopped_at), failure))
    }

    fn wrong(failure: &Failure) -> (&str, Option<&str>) {
        match &failure.verdict {
            Verdict::Wrong { got, difference } => (got, difference.as_deref()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_correct_solution_passes_and_reports_how_long_it_took() {
        let Some(outcome) = solve(CORRECT) else { return };
        let Outcome::Report(Report::Pass { total: 2, timing }) = outcome else { panic!("{outcome:?}") };
        assert!(timing.took > Duration::ZERO && timing.took < WALL_CLOCK, "{timing:?}");
        assert!(timing.finished_at.hour < 24 && timing.finished_at.minute < 60, "{timing:?}");
    }

    #[test]
    fn a_long_wrong_answer_names_its_first_difference_and_clips_around_it() {
        let out: Vec<u32> = (0..100).collect();
        let suite = suite_of("exact", serde_json::json!([{ "in": [100], "out": out }]));
        let source = "var f = (n) => Array.from({ length: n }, (_, i) => (i === 60 ? -1 : i));";
        let Some((_, failure)) = first_failure(&suite, source) else { return };
        let (got, difference) = wrong(&failure);
        assert_eq!(difference, Some("first difference at [60]: expected 60, got -1"));
        assert!(got.contains(",59,-1,61,"), "{got}");
        assert!(failure.expected.contains(",59,60,61,"), "{}", failure.expected);
        assert!(got.starts_with('…') && got.chars().count() <= 160, "{got}");
    }

    #[test]
    fn the_first_difference_reaches_into_nested_arrays_and_strings() {
        let cases = [
            (serde_json::json!([[1, 2], [3, 4]]), "var f = () => [[1, 2], [3, 5]];", "first difference at [1][1]: expected 4, got 5"),
            (serde_json::json!("abcdef"), "var f = () => 'abcxef';", r#"first difference at [3]: expected "d", got "x""#),
            (serde_json::json!([1, 2, 3]), "var f = () => [1, 2];", "first difference at [2]: expected 3, got nothing"),
        ];
        for (out, source, sentence) in cases {
            let suite = suite_of("exact", serde_json::json!([{ "in": [0], "out": out }]));
            let Some((_, failure)) = first_failure(&suite, source) else { return };
            assert_eq!(wrong(&failure).1, Some(sentence), "{source}");
        }
    }

    #[test]
    fn unordered_and_float_checks_describe_the_difference_in_their_own_terms() {
        let Some(Outcome::Report(Report::Fail { failure, .. })) = solve("var twoSum = () => [2, 0];") else { return };
        assert_eq!(wrong(&failure).1, Some("missing 1 · unexpected 2 (order ignored)"));
        let suite = suite_of("float", serde_json::json!([{ "in": [0], "out": [0.5, 0.25] }]));
        let Some((_, failure)) = first_failure(&suite, "var f = () => [0.5, 0.3];") else { return };
        assert_eq!(wrong(&failure).1, Some("first difference at [1]: expected 0.25, got 0.3 (beyond 1e-5)"));
        let suite = suite_of("exact", serde_json::json!([{ "in": [0], "out": 4 }]));
        let Some((_, failure)) = first_failure(&suite, "var f = () => 5;") else { return };
        assert_eq!(wrong(&failure).1, None, "short scalars need no pointer");
    }

    fn suite_with(head: serde_json::Value, cases: serde_json::Value) -> String {
        let mut suite = serde_json::json!({ "slug": "two-sum", "kind": "function", "entry": "f", "cases": cases });
        suite.as_object_mut().unwrap().extend(head.as_object().unwrap().clone());
        suite.to_string()
    }

    fn passes(suite: &str, source: &str) -> Option<bool> {
        let outcome = run_suite(suite, source, WALL_CLOCK)?;
        Some(matches!(outcome, Outcome::Report(Report::Pass { .. })))
    }

    const RANDOM_LIST_COPY: &str = "var f = function(head) {\n  const copies = new Map();\n  for (let n = head; n; n = n.next) copies.set(n, new _Node(n.val, null, null));\n  for (let n = head; n; n = n.next) {\n    copies.get(n).next = n.next ? copies.get(n.next) : null;\n    copies.get(n).random = n.random ? copies.get(n.random) : null;\n  }\n  return head ? copies.get(head) : null;\n};";

    #[test]
    fn a_random_pointer_list_is_compared_by_shape_and_must_be_a_fresh_copy() {
        let head = serde_json::json!({ "inputs": ["head"], "params": [{ "randomList": 0 }], "output": "randomList" });
        let list = serde_json::json!([[7, null], [13, 0], [11, 4], [10, 2], [1, 0]]);
        let suite = suite_with(head, serde_json::json!([{ "in": [list.clone()], "out": list }, { "in": [[]], "out": [] }]));
        let Some(copy_passes) = passes(&suite, RANDOM_LIST_COPY) else { return };
        assert!(copy_passes, "a deep copy passes");
        let Some((_, failure)) = first_failure(&suite, "var f = (head) => head;") else { return };
        let Verdict::Threw { error } = &failure.verdict else { panic!("{:?}", failure.verdict) };
        assert!(error.contains("reuses a node from the input"), "{error}");
        let lazy = "var f = function(head) {\n  const nodes = [];\n  for (let n = head; n; n = n.next) nodes.push(new _Node(n.val, null, n.random));\n  nodes.forEach((n, i) => { n.next = nodes[i + 1] || null; });\n  return nodes[0] || null;\n};";
        let Some((_, failure)) = first_failure(&suite, lazy) else { return };
        let Verdict::Threw { error } = &failure.verdict else { panic!("{:?}", failure.verdict) };
        assert!(error.contains("reuses a node from the input"), "random pointing into the input is caught: {error}");
        let no_random = "var f = function(head) {\n  const nodes = [];\n  for (let n = head; n; n = n.next) nodes.push(new _Node(n.val, null, null));\n  nodes.forEach((n, i) => { n.next = nodes[i + 1] || null; });\n  return nodes[0] || null;\n};";
        let Some((_, failure)) = first_failure(&suite, no_random) else { return };
        assert_eq!(failure.case, 1);
        assert_eq!(wrong(&failure).0, "[[7,null],[13,null],[11,null],[10,null],[1,null]]");
    }

    #[test]
    fn an_in_place_list_result_is_read_back_from_the_argument() {
        let head = serde_json::json!({ "inputs": ["head"], "params": [{ "list": 0 }], "output": { "arg": 0 } });
        let suite = suite_with(head, serde_json::json!([{ "in": [[1, 2, 3]], "out": [3, 2, 1] }]));
        let swap_ends = "var f = function(head) {\n  let tail = head;\n  while (tail.next) tail = tail.next;\n  const v = head.val; head.val = tail.val; tail.val = v;\n};";
        let Some(swapped) = passes(&suite, swap_ends) else { return };
        assert!(swapped);
        let Some((_, failure)) = first_failure(&suite, "var f = () => {};") else { return };
        assert_eq!(wrong(&failure).0, "[1,2,3]");
    }

    #[test]
    fn a_topological_order_check_accepts_any_order_that_respects_every_prerequisite() {
        let head = serde_json::json!({ "inputs": ["numCourses", "prerequisites"], "check": "topological-order" });
        let cases = serde_json::json!([{ "in": [4, [[1, 0], [2, 0], [3, 1], [3, 2]]], "out": [0, 1, 2, 3] }, { "in": [2, [[0, 1], [1, 0]]], "out": [] }]);
        let suite = suite_with(head, cases);
        let other_order = "var f = (n, pre) => (pre.length === 4 ? [0, 2, 1, 3] : []);";
        let Some(ok) = passes(&suite, other_order) else { return };
        assert!(ok, "a different valid order passes");
        let Some((_, failure)) = first_failure(&suite, "var f = (n, pre) => (pre.length === 4 ? [0, 3, 1, 2] : []);") else { return };
        assert_eq!(wrong(&failure).1, Some("course 3 comes before its prerequisite 1"));
        let Some((_, failure)) = first_failure(&suite, "var f = (n, pre) => (pre.length === 4 ? [0, 1, 2] : []);") else { return };
        assert_eq!(wrong(&failure).1, Some("expected each of the 4 courses exactly once"));
        let Some((_, failure)) = first_failure(&suite, "var f = (n, pre) => (pre.length === 4 ? [0, 1, 2, 3] : [0, 1]);") else { return };
        assert_eq!(failure.case, 2);
        assert_eq!(wrong(&failure).1, Some("expected [] because the prerequisites have a cycle"));
    }

    #[test]
    fn a_timeout_stops_the_run_and_leaves_later_cases_not_run() {
        let cases = serde_json::json!([{ "in": [1], "out": 1 }, { "in": [2], "out": 2 }, { "in": [3], "out": 3 }, { "in": [4], "out": 4 }]);
        let suite = suite_of("exact", cases);
        let Some((counts, failure)) = first_failure(&suite, "var f = (n) => { while (n === 3) {} return n === 2 ? 0 : n; };") else { return };
        assert_eq!(counts, (1, 4, Some(3)), "passed, total, stopped at");
        assert_eq!(failure.case, 2, "the first failure is still the wrong answer before the timeout");
    }

    #[test]
    fn a_wrong_answer_reports_the_first_failing_case() {
        let Some(outcome) = solve("var twoSum = function(nums) { console.log('n', nums.length); return [0, 0]; };") else { return };
        let Outcome::Report(Report::Fail { passed: 0, total: 2, failure, .. }) = outcome else { panic!("{outcome:?}") };
        assert_eq!(failure.case, 1);
        assert_eq!(failure.input, vec![("nums".into(), "[2,7,11,15]".into()), ("target".into(), "9".into())]);
        assert_eq!(failure.expected, "[0,1]");
        assert_eq!(failure.verdict, Verdict::Wrong { got: "[0,0]".into(), difference: Some("missing 1 · unexpected 0 (order ignored)".into()) });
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
        let Outcome::Report(Report::LoadError { message, .. }) = outcome else { panic!("{outcome:?}") };
        assert!(message.starts_with("SyntaxError"), "{message}");
    }

    #[test]
    fn a_renamed_entry_is_a_load_error_naming_it() {
        let Some(outcome) = solve("var two_sum = () => [0, 1];") else { return };
        let Outcome::Report(Report::LoadError { message, .. }) = outcome else { panic!("{outcome:?}") };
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
        assert!(matches!(outcome, Outcome::Report(Report::Pass { total: 2, .. })), "{outcome:?}");
    }

    #[test]
    fn a_missing_node_binary_is_node_missing() {
        let absent = crate::state::config_dir().join("no-such-dir").join("node");
        let node = Node::detect(absent.as_os_str());
        assert!(matches!(node, Node::Missing), "{node:?}");
        assert_eq!(execute(&node, SUITE, Path::new("two-sum.js"), WALL_CLOCK), Outcome::NodeMissing);
    }
}
