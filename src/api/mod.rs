use std::fmt;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{CONTENT_TYPE, COOKIE, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const LANG: &str = "javascript";
const BASE: &str = "https://leetcode.com";
const POLLS: u32 = 40;
const POLL_EVERY: Duration = Duration::from_millis(750);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub session_token: String,
    pub csrf_token: String,
}

#[derive(Debug)]
pub enum ApiError {
    Network(String),
    Expired,
    RateLimited,
    Parse(String),
    Timeout,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ApiError::Network(e) => write!(f, "Network error: {e}"),
            ApiError::Expired => write!(f, "Session expired or rejected. Run `grind login` to sign in again."),
            ApiError::RateLimited => write!(f, "LeetCode is rate limiting you. Wait a minute and retry."),
            ApiError::Parse(e) => write!(f, "Unexpected response from LeetCode: {e}"),
            ApiError::Timeout => write!(f, "LeetCode took too long to answer. Retry."),
        }
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(e: reqwest::Error) -> Self {
        ApiError::Network(e.without_url().to_string())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Run,
    Submit,
}

fn client(session: &Session) -> Result<Client, ApiError> {
    let mut headers = reqwest::header::HeaderMap::new();
    let cookie = format!("LEETCODE_SESSION={}; csrftoken={}", session.session_token, session.csrf_token);
    let value = |s: &str| {
        reqwest::header::HeaderValue::from_str(s).map_err(|_| ApiError::Parse("token has invalid characters".into()))
    };
    headers.insert(COOKIE, value(&cookie)?);
    headers.insert("x-csrftoken", value(&session.csrf_token)?);
    headers.insert(USER_AGENT, value("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")?);
    Ok(Client::builder().default_headers(headers).timeout(Duration::from_secs(30)).build()?)
}

fn check_status(resp: reqwest::blocking::Response) -> Result<Value, ApiError> {
    match resp.status().as_u16() {
        401 | 403 => return Err(ApiError::Expired),
        429 => return Err(ApiError::RateLimited),
        _ => {}
    }
    resp.json().map_err(|e| ApiError::Parse(e.without_url().to_string()))
}

fn graphql(c: &Client, body: Value, slug: &str) -> Result<Value, ApiError> {
    let resp = c
        .post(format!("{BASE}/graphql"))
        .header(CONTENT_TYPE, "application/json")
        .header(REFERER, format!("{BASE}/problems/{slug}/"))
        .json(&body)
        .send()?;
    check_status(resp)
}

pub fn verify_session(session: &Session) -> Result<String, ApiError> {
    let v = graphql(
        &client(session)?,
        json!({"query": "query { userStatus { username isSignedIn } }"}),
        "",
    )?;
    let status = &v["data"]["userStatus"];
    match (status["isSignedIn"].as_bool(), status["username"].as_str()) {
        (Some(true), Some(name)) => Ok(name.to_string()),
        _ => Err(ApiError::Expired),
    }
}

fn question_id(c: &Client, slug: &str) -> Result<String, ApiError> {
    let v = graphql(
        c,
        json!({
            "query": "query q($s: String!) { question(titleSlug: $s) { questionId } }",
            "variables": {"s": slug},
        }),
        slug,
    )?;
    v["data"]["question"]["questionId"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| ApiError::Parse("no questionId".into()))
}

fn execute(session: &Session, kind: Kind, slug: &str, code: &str, examples: &str) -> Result<String, ApiError> {
    let c = client(session)?;
    let qid = question_id(&c, slug)?;
    let (endpoint, mut body) = match kind {
        Kind::Run => ("interpret_solution", json!({"data_input": examples})),
        Kind::Submit => ("submit", json!({})),
    };
    body["lang"] = LANG.into();
    body["question_id"] = qid.into();
    body["typed_code"] = code.into();
    let resp = c
        .post(format!("{BASE}/problems/{slug}/{endpoint}/"))
        .header(CONTENT_TYPE, "application/json")
        .header(REFERER, format!("{BASE}/problems/{slug}/"))
        .json(&body)
        .send()?;
    let queued = check_status(resp)?;
    let id = queued["interpret_id"]
        .as_str()
        .map(str::to_string)
        .or_else(|| queued["submission_id"].as_u64().map(|n| n.to_string()))
        .ok_or_else(|| ApiError::Parse("no submission id".into()))?;
    for _ in 0..POLLS {
        std::thread::sleep(POLL_EVERY);
        let check = check_status(c.get(format!("{BASE}/submissions/detail/{id}/check/")).send()?)?;
        if !matches!(check["state"].as_str(), Some("STARTED" | "PENDING")) {
            return Ok(format_check(&check, kind, examples));
        }
    }
    Err(ApiError::Timeout)
}

pub fn spawn(session: Session, kind: Kind, slug: String, code: String, examples: String) -> Receiver<Result<String, ApiError>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        tx.send(execute(&session, kind, &slug, &code, &examples)).ok();
    });
    rx
}

fn text(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() { break; }
                }
            }
        } else if c == '\n' || !c.is_control() {
            out.push(c);
        }
    }
    out
}

fn list_item(v: &Value, i: usize) -> Option<&str> {
    v.as_array()?.get(i)?.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn percentile(v: &Value) -> String {
    v.as_f64().map_or(String::new(), |p| format!(" (beats {p:.1}%)"))
}

pub fn format_check(v: &Value, kind: Kind, examples: &str) -> String {
    let mut out = Vec::new();
    let msg = text(&v["status_msg"]).unwrap_or("Unknown");
    let compare = text(&v["compare_result"]).unwrap_or("");
    let ran_all_right = kind == Kind::Run && msg == "Accepted" && !compare.is_empty();
    let headline = if ran_all_right && compare.contains('0') { "Wrong Answer" } else { msg };
    out.push(headline.to_string());

    if let Some(e) = text(&v["full_compile_error"]).or(text(&v["compile_error"])) {
        out.push(e.to_string());
    } else if let Some(e) = text(&v["full_runtime_error"]).or(text(&v["runtime_error"])) {
        out.push(e.to_string());
    }

    if kind == Kind::Submit {
        if let (Some(ok), Some(total)) = (v["total_correct"].as_u64(), v["total_testcases"].as_u64()) {
            out.push(format!("Passed {ok}/{total} testcases"));
        }
        if let Some(rt) = text(&v["status_runtime"]) {
            out.push(format!("Runtime {rt}{}", percentile(&v["runtime_percentile"])));
        }
        if let Some(mem) = text(&v["status_memory"]) {
            out.push(format!("Memory {mem}{}", percentile(&v["memory_percentile"])));
        }
        if msg != "Accepted" {
            for (label, val) in [
                ("Input", &v["last_testcase"]),
                ("Output", &v["code_output"]),
                ("Expected", &v["expected_output"]),
                ("Stdout", &v["std_output"]),
            ] {
                if let Some(s) = text(val) {
                    out.push(format!("{label}: {s}"));
                }
            }
        }
    } else if ran_all_right {
        let lines: Vec<&str> = examples.lines().collect();
        let per = (lines.len() / compare.len()).max(1);
        for (i, ok) in compare.chars().enumerate() {
            out.push(format!("Case {} {}", i + 1, if ok == '1' { "ok" } else { "FAILED" }));
            if let Some(chunk) = lines.chunks(per).nth(i) {
                out.push(format!("Input: {}", chunk.join(" ")));
            }
            out.push(format!("Output: {}", list_item(&v["code_answer"], i).unwrap_or("")));
            out.push(format!("Expected: {}", list_item(&v["expected_code_answer"], i).unwrap_or("")));
            if let Some(s) = list_item(&v["std_output_list"], i) {
                out.push(format!("Stdout: {s}"));
            }
        }
    } else if let Some(s) = text(&v["last_testcase"]) {
        out.push(format!("Input: {s}"));
    }
    clean(&out.join("\n"))
}

pub fn login_path() -> std::path::PathBuf {
    crate::state::config_dir().join("leetcode.json")
}

pub fn load_session() -> Option<Session> {
    let s = std::fs::read_to_string(login_path()).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn save_session(session: &Session) -> std::io::Result<()> {
    use std::io::Write;
    let path = login_path();
    std::fs::create_dir_all(crate::state::config_dir())?;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(&path)?;
    #[cfg(unix)]
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    f.write_all(serde_json::to_string_pretty(session).map_err(std::io::Error::other)?.as_bytes())
}

pub const LOGIN_HINT: &str = "Not signed in. Quit and run `grind login`, then press R again.";

#[cfg(test)]
mod tests {
    use super::*;

    const EX: &str = "[2,7,11,15]\n9\n[3,2,4]\n6";

    fn fmt(kind: Kind, raw: &str) -> String {
        format_check(&serde_json::from_str(raw).unwrap(), kind, EX)
    }

    #[test]
    fn run_accepted_lists_every_example() {
        let out = fmt(Kind::Run, r#"{"state":"SUCCESS","status_msg":"Accepted","run_success":true,"compare_result":"11","code_answer":["[0,1]","[1,2]"],"expected_code_answer":["[0,1]","[1,2]"],"std_output_list":["",""]}"#);
        assert!(out.starts_with("Accepted\nCase 1 ok\nInput: [2,7,11,15] 9\nOutput: [0,1]\nExpected: [0,1]\nCase 2 ok"), "{out}");
    }

    #[test]
    fn run_wrong_answer_shows_input_output_expected_stdout() {
        let out = fmt(Kind::Run, r#"{"state":"SUCCESS","status_msg":"Accepted","run_success":true,"compare_result":"10","code_answer":["[0,1]","[0,2]"],"expected_code_answer":["[0,1]","[1,2]"],"std_output_list":["","debug 3"]}"#);
        assert!(out.starts_with("Wrong Answer\n"), "{out}");
        assert!(out.contains("Case 2 FAILED\nInput: [3,2,4] 6\nOutput: [0,2]\nExpected: [1,2]\nStdout: debug 3"), "{out}");
    }

    #[test]
    fn run_compile_and_runtime_errors_show_the_message_without_escapes() {
        let out = fmt(Kind::Run, r#"{"status_msg":"Compile Error","full_compile_error":"SyntaxError: Unexpected token '}'"}"#);
        assert_eq!(out, "Compile Error\nSyntaxError: Unexpected token '}'");
        let out = fmt(Kind::Run, "{\"status_msg\":\"Runtime Error\",\"full_runtime_error\":\"\\u001b[31mTypeError\\u001b[0m: x is not a function\"}");
        assert_eq!(out, "Runtime Error\nTypeError: x is not a function");
    }

    #[test]
    fn run_time_limit() {
        assert!(fmt(Kind::Run, r#"{"status_msg":"Time Limit Exceeded"}"#).starts_with("Time Limit Exceeded"));
    }

    #[test]
    fn submit_accepted_shows_counts_and_percentiles() {
        let out = fmt(Kind::Submit, r#"{"status_msg":"Accepted","total_correct":63,"total_testcases":63,"status_runtime":"3 ms","runtime_percentile":91.25,"status_memory":"48.1 MB","memory_percentile":70.0}"#);
        assert_eq!(out, "Accepted\nPassed 63/63 testcases\nRuntime 3 ms (beats 91.2%)\nMemory 48.1 MB (beats 70.0%)");
    }

    #[test]
    fn submit_without_percentiles_still_parses() {
        let out = fmt(Kind::Submit, r#"{"status_msg":"Accepted","total_correct":63,"total_testcases":63,"status_runtime":"3 ms","runtime_percentile":null,"status_memory":"48.1 MB"}"#);
        assert_eq!(out, "Accepted\nPassed 63/63 testcases\nRuntime 3 ms\nMemory 48.1 MB");
    }

    #[test]
    fn submit_wrong_answer_shows_the_failing_testcase() {
        let out = fmt(Kind::Submit, r#"{"status_msg":"Wrong Answer","total_correct":12,"total_testcases":63,"last_testcase":"[3,3]\n6","code_output":"[0,2]","expected_output":"[0,1]","std_output":""}"#);
        assert_eq!(out, "Wrong Answer\nPassed 12/63 testcases\nInput: [3,3]\n6\nOutput: [0,2]\nExpected: [0,1]");
    }

    #[test]
    fn session_round_trips_with_owner_only_permissions() {
        let s = Session { session_token: "a".into(), csrf_token: "b".into() };
        save_session(&s).unwrap();
        let path = login_path();
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(path).unwrap().permissions()) & 0o777, 0o600);
        let back = load_session().unwrap();
        assert_eq!((back.session_token.as_str(), back.csrf_token.as_str()), ("a", "b"));
    }

    #[test]
    fn the_login_and_the_editor_session_leave_each_other_alone() {
        save_session(&Session { session_token: "a".into(), csrf_token: "b".into() }).unwrap();
        let _board = crate::session::claim_read().unwrap();
        crate::session::set_problem(Some("two-sum"));
        assert_eq!(load_session().unwrap().session_token, "a");

        let editor = crate::session::load();
        save_session(&Session { session_token: "c".into(), csrf_token: "d".into() }).unwrap();
        assert_eq!(crate::session::load(), editor);
        assert_eq!(editor.problem.as_deref(), Some("two-sum"));
        assert_eq!(load_session().unwrap().session_token, "c");
    }
}
