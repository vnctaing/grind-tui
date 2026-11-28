use crate::catalog::Catalog;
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
    Ambiguous { query: String, matches: Vec<String> },
    NoSuite(String),
    MissingFile(PathBuf),
}

impl fmt::Display for Usage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Usage::UnknownProblem(slug) => write!(f, "grind: no problem named {slug} in the catalog."),
            Usage::Ambiguous { query, matches } => {
                write!(f, "grind: {query:?} matches {} problems. Name one:", matches.len())?;
                for name in matches.iter().take(SHOWN_MATCHES) {
                    write!(f, "\n  {name}")?;
                }
                if matches.len() > SHOWN_MATCHES {
                    write!(f, "\n  … and {} more", matches.len() - SHOWN_MATCHES)?;
                }
                Ok(())
            }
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
        (stem, as_path.to_path_buf())
    } else {
        (arg.to_string(), config_dir.join(format!("{arg}.js")))
    };
    find_problem(catalog, &slug)?;
    let suite = suites.get(&slug).ok_or_else(|| Usage::NoSuite(slug.clone()))?;
    if !file.is_file() {
        return Err(Usage::MissingFile(file));
    }
    Ok(Request { slug, file, suite })
}

pub fn find_problem(catalog: &Catalog, slug: &str) -> Result<usize, Usage> {
    catalog.problems().iter().position(|p| p.slug == slug).ok_or_else(|| Usage::UnknownProblem(slug.into()))
}

const SHOWN_MATCHES: usize = 10;

/// An exact slug, or the query with spaces as dashes ("two sum"), wins.
/// Otherwise the query must be part of exactly one slug or title.
pub fn find_by_query(catalog: &Catalog, query: &str) -> Result<usize, Usage> {
    let problems = catalog.problems();
    let q = query.trim().to_lowercase();
    let dashed = q.split_whitespace().collect::<Vec<_>>().join("-");
    if let Some(idx) = problems.iter().position(|p| p.slug == q || p.slug == dashed) {
        return Ok(idx);
    }
    let hits: Vec<usize> = (0..problems.len())
        .filter(|&i| problems[i].slug.contains(&dashed) || problems[i].title.to_lowercase().contains(&q))
        .collect();
    match hits[..] {
        [] => Err(Usage::UnknownProblem(query.into())),
        [idx] => Ok(idx),
        _ => Err(Usage::Ambiguous {
            query: query.into(),
            matches: hits.iter().map(|&i| problems[i].slug.clone()).collect(),
        }),
    }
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
    fn a_problem_without_a_suite_says_so_before_looking_for_the_file() {
        assert_eq!(run("group-anagrams"), Err(Usage::NoSuite("group-anagrams".into())));
    }

    #[test]
    fn a_slug_with_no_solution_file_is_a_missing_file() {
        assert_eq!(run("two-sum"), Err(Usage::MissingFile(config_dir().join("two-sum.js"))));
    }

    fn query(q: &str) -> Result<String, Usage> {
        let catalog = Catalog::embedded();
        find_by_query(&catalog, q).map(|i| catalog.problems()[i].slug.clone())
    }

    #[test]
    fn a_query_names_a_problem_by_slug_title_or_a_unique_part_of_either() {
        assert_eq!(query("two-sum"), Ok("two-sum".into()), "exact slug beats two-sum-ii");
        assert_eq!(query("two sum"), Ok("two-sum".into()));
        assert_eq!(query("Two Sum"), Ok("two-sum".into()));
        assert_eq!(query("sudoku"), Ok("valid-sudoku".into()));
        assert_eq!(query("Valid PARENTHESES"), Ok("valid-parentheses".into()));
        assert_eq!(query("input array is sorted"), Ok("two-sum-ii-input-array-is-sorted".into()));
    }

    #[test]
    fn an_ambiguous_query_lists_its_matches_and_an_unmatched_one_is_unknown() {
        let Err(Usage::Ambiguous { matches, .. }) = query("valid") else { panic!("valid is ambiguous") };
        assert!(matches.contains(&"valid-parentheses".into()) && matches.contains(&"valid-anagram".into()), "{matches:?}");
        assert_eq!(query("zzz"), Err(Usage::UnknownProblem("zzz".into())));
    }

    #[test]
    fn an_ambiguous_message_shows_ten_matches_and_counts_the_rest() {
        let matches: Vec<String> = (1..=12).map(|n| format!("p{n}")).collect();
        let text = Usage::Ambiguous { query: "p".into(), matches }.to_string();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], r#"grind: "p" matches 12 problems. Name one:"#);
        assert_eq!(lines[1..11], (1..=10).map(|n| format!("  p{n}")).collect::<Vec<_>>()[..]);
        assert_eq!(lines[11], "  … and 2 more");
        assert_eq!(lines.len(), 12);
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
            (Err(Usage::Ambiguous { query: "x".into(), matches: vec![] }), ExitCode::from(2)),
            (Err(Usage::NoSuite("x".into())), ExitCode::from(2)),
            (Err(Usage::MissingFile("x.js".into())), ExitCode::from(2)),
        ];
        for (result, code) in cases {
            assert_eq!(exit_code(&result), code, "{result:?}");
        }
    }
}
