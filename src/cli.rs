use crate::catalog::{Catalog, ProblemId};
use crate::runner::{Outcome, Report, Suites};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub struct Request<'a> {
    pub slug: String,
    pub file: PathBuf,
    pub suite: &'a str,
}

#[derive(Debug, PartialEq)]
pub enum Usage {
    UnknownProblem(String),
    NotInLists(u32),
    NoSuite(String),
    MissingFile(PathBuf),
}

impl fmt::Display for Usage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Usage::UnknownProblem(slug) => write!(f, "grind: no problem named {slug} in the catalog."),
            Usage::NotInLists(n) => write!(f, "grind: LeetCode #{n} is not available offline. Log in with your LeetCode tokens to run it: grind login"),
            Usage::NoSuite(slug) => write!(f, "grind: {slug} has no offline test suite yet."),
            Usage::MissingFile(file) => write!(f, "grind: {} does not exist.", file.display()),
        }
    }
}

pub fn resolve<'a>(arg: &str, config_dir: &Path, catalog: &Catalog, suites: &'a Suites) -> Result<Request<'a>, Usage> {
    let as_path = Path::new(arg);
    let is_path = as_path.extension().is_some_and(|ext| ext == "js");
    let (slug, file) = if is_path {
        let stem = as_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        find_problem(catalog, &stem)?;
        (stem, as_path.to_path_buf())
    } else {
        let slug = catalog.problems()[find_problem(catalog, arg)?].slug.clone();
        let file = config_dir.join(format!("{slug}.js"));
        (slug, file)
    };
    let suite = suites.get(&slug).ok_or_else(|| Usage::NoSuite(slug.clone()))?;
    if !file.is_file() {
        return Err(Usage::MissingFile(file));
    }
    Ok(Request { slug, file, suite })
}

/// A problem named by its slug (two-sum) or its LeetCode number (1).
pub fn find_problem(catalog: &Catalog, name: &str) -> Result<usize, Usage> {
    if let Ok(n) = name.parse::<u32>() {
        return catalog.position(ProblemId(n)).ok_or(Usage::NotInLists(n));
    }
    catalog.problems().iter().position(|p| p.slug == name).ok_or_else(|| Usage::UnknownProblem(name.into()))
}

#[derive(serde::Deserialize)]
struct EditorDef {
    command: String,
    #[serde(default)]
    detach: bool,
}

/// The first terminal editor listed in ~/.grind-tui/editors.json, if any.
pub fn configured_editor(config_dir: &Path) -> Option<String> {
    let json = std::fs::read_to_string(config_dir.join("editors.json")).ok()?;
    let editors: Vec<EditorDef> = serde_json::from_str(&json).ok()?;
    editors.into_iter().find(|ed| !ed.detach).map(|ed| ed.command)
}

pub fn pick_editor(flag: Option<String>, var: impl Fn(&str) -> Option<String>, configured: Option<String>) -> String {
    let set = |v: Option<String>| v.filter(|v| !v.trim().is_empty());
    set(flag)
        .or_else(|| set(var("VISUAL")))
        .or_else(|| set(var("EDITOR")))
        .or_else(|| set(configured))
        .unwrap_or_else(|| "nvim".into())
}

pub fn exit_code(result: &Result<Outcome, Usage>) -> ExitCode {
    match result {
        Ok(Outcome::Report(Report::Pass { .. })) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(1),
        Err(_) => ExitCode::from(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{ClockTime, Failure, Timing, Verdict};
    use crate::state::config_dir;
    use std::time::Duration;

    fn write_solution(dir: &Path, slug: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let file = dir.join(format!("{slug}.js"));
        std::fs::write(&file, "var twoSum = () => [0, 1];").unwrap();
        file
    }

    fn run(arg: &str) -> Result<(String, PathBuf), Usage> {
        let suites = Suites::embedded();
        resolve(arg, &config_dir(), &Catalog::embedded(), &suites).map(|r| {
            assert!(r.suite.contains(&format!("\"{}\"", r.slug)), "suite belongs to {}", r.slug);
            (r.slug, r.file)
        })
    }

    #[test]
    fn a_slug_resolves_to_its_file_in_the_config_dir() {
        let file = write_solution(&config_dir(), "two-sum");
        assert_eq!(run("two-sum"), Ok(("two-sum".into(), file)));
    }

    #[test]
    fn a_path_is_used_as_is_and_its_stem_names_the_problem() {
        let elsewhere = config_dir().join("work");
        let file = write_solution(&elsewhere, "two-sum");
        let arg = file.to_str().unwrap();
        assert_eq!(run(arg), Ok(("two-sum".into(), file.clone())));
    }

    #[test]
    fn a_relative_js_name_is_a_path_not_a_slug() {
        assert_eq!(run("two-sum.js"), Err(Usage::MissingFile(PathBuf::from("two-sum.js"))));
    }

    #[test]
    fn unknown_slugs_and_unknown_stems_are_unknown_problems() {
        assert_eq!(run("not-a-problem"), Err(Usage::UnknownProblem("not-a-problem".into())));
        assert_eq!(run("/tmp/scratch.js"), Err(Usage::UnknownProblem("scratch".into())));
    }

    #[test]
    fn a_slug_names_its_catalog_problem_and_an_unknown_slug_is_a_usage_error() {
        let catalog = Catalog::embedded();
        let idx = find_problem(&catalog, "two-sum").unwrap();
        assert_eq!(catalog.problems()[idx].title, "Two Sum");
        assert_eq!(find_problem(&catalog, "nope"), Err(Usage::UnknownProblem("nope".into())));
    }

    #[test]
    fn a_leetcode_number_names_its_catalog_problem() {
        let catalog = Catalog::embedded();
        assert_eq!(catalog.problems()[find_problem(&catalog, "21").unwrap()].slug, "merge-two-sorted-lists");
        assert_eq!(find_problem(&catalog, "6"), Err(Usage::NotInLists(6)));
        assert_eq!(run("1"), Err(Usage::MissingFile(config_dir().join("two-sum.js"))));
    }

    #[test]
    fn a_problem_without_a_suite_says_so_before_looking_for_the_file() {
        assert_eq!(run("meeting-rooms"), Err(Usage::NoSuite("meeting-rooms".into())));
    }

    #[test]
    fn a_slug_with_no_solution_file_is_a_missing_file() {
        assert_eq!(run("two-sum"), Err(Usage::MissingFile(config_dir().join("two-sum.js"))));
    }

    #[test]
    fn the_editor_is_the_flag_then_visual_then_editor_then_the_configured_one() {
        let env = |vars: &'static [(&str, &str)]| {
            move |key: &str| vars.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
        };
        let both = env(&[("VISUAL", "code --wait"), ("EDITOR", "vim")]);
        assert_eq!(pick_editor(Some("hx".into()), &both, Some("nvim".into())), "hx");
        assert_eq!(pick_editor(None, &both, Some("nvim".into())), "code --wait");
        assert_eq!(pick_editor(None, env(&[("VISUAL", ""), ("EDITOR", "vim")]), None), "vim");
        assert_eq!(pick_editor(None, env(&[]), Some("micro".into())), "micro");
        assert_eq!(pick_editor(None, env(&[]), None), "nvim");
    }

    #[test]
    fn the_configured_editor_is_the_first_terminal_one_in_editors_json() {
        let dir = config_dir();
        assert_eq!(configured_editor(&dir), None);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("editors.json"),
            r#"[{"name": "Cursor", "key": "C", "command": "cursor", "detach": true},
                {"name": "vim", "key": "v", "command": "vim"},
                {"name": "nvim", "key": "e", "command": "nvim", "detach": false}]"#,
        )
        .unwrap();
        assert_eq!(configured_editor(&dir), Some("vim".into()));
    }

    #[test]
    fn only_a_pass_exits_zero_and_usage_errors_exit_two() {
        let failure = Failure {
            case: 1,
            example: true,
            input: vec![],
            expected: "[0,1]".into(),
            verdict: Verdict::Wrong { got: "[0,0]".into(), difference: None },
            logs: vec![],
        };
        let timing = Timing { took: Duration::from_millis(5), finished_at: ClockTime { hour: 0, minute: 0, second: 0 } };
        let cases: Vec<(Result<Outcome, Usage>, ExitCode)> = vec![
            (Ok(Outcome::Report(Report::Pass { total: 3, timing })), ExitCode::SUCCESS),
            (Ok(Outcome::Report(Report::Fail { passed: 0, total: 3, stopped_at: None, failure, timing })), ExitCode::from(1)),
            (Ok(Outcome::Report(Report::LoadError { message: "SyntaxError".into(), timing })), ExitCode::from(1)),
            (Ok(Outcome::Killed { after: Duration::from_secs(10) }), ExitCode::from(1)),
            (Ok(Outcome::NodeMissing), ExitCode::from(1)),
            (Ok(Outcome::NodeTooOld("v18.0.0".into())), ExitCode::from(1)),
            (Ok(Outcome::Crashed { stderr_tail: String::new() }), ExitCode::from(1)),
            (Err(Usage::UnknownProblem("x".into())), ExitCode::from(2)),
            (Err(Usage::NoSuite("x".into())), ExitCode::from(2)),
            (Err(Usage::MissingFile("x.js".into())), ExitCode::from(2)),
        ];
        for (result, code) in cases {
            assert_eq!(exit_code(&result), code, "{result:?}");
        }
    }
}
