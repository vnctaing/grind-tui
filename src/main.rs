mod api;
mod catalog;
mod cli;
mod code;
mod runner;
mod session;
mod state;
mod tui;

use catalog::{Catalog, Difficulty, Index, ListId, ProblemId};
use clap::{Parser, Subcommand, ValueEnum};
use runner::Suites;
use state::AppState;
use std::process::ExitCode;
use tui::{App, ListFilter};

#[derive(Parser)]
#[command(name = "grind", version, about = "grind-tui: Grind 75 and NeetCode 150 in your terminal, offline")]
#[command(args_conflicts_with_subcommands = true)]
struct Cli {
    #[arg(value_name = "PROBLEM", help = "Open this problem's page: a slug (two-sum) or a LeetCode number (1)")]
    problem: Option<String>,
    #[arg(long, value_enum, default_value_t = ListArg::All, help = "List to show on launch")]
    list: ListArg,
    #[arg(long, value_enum, help = "Only show problems of this difficulty")]
    difficulty: Option<DifficultyArg>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Run a problem's offline tests and print the result")]
    Test {
        #[arg(value_name = "PROBLEM", help = "A slug (two-sum), a LeetCode number (1) or a path to its .js solution file")]
        problem: String,
    },
    #[command(about = "Edit the problem open in grind, following it as grind moves ($VISUAL, $EDITOR, editors.json, else nvim)")]
    Code {
        #[arg(long, value_name = "CMD", help = "Editor to run instead of $VISUAL, $EDITOR or editors.json, such as hx or code")]
        editor: Option<String>,
    },
    #[command(about = "Save your LeetCode login so R runs the examples and s submits online")]
    Login,
}

fn prompt(label: &str) -> std::io::Result<String> {
    use std::io::Write;
    print!("{label} > ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_string())
}

fn login() -> Result<(), Box<dyn std::error::Error>> {
    println!("Sign in to leetcode.com in your browser, then copy these cookies from");
    println!("DevTools > Application > Cookies > https://leetcode.com");
    let session_token = prompt("LEETCODE_SESSION")?;
    let csrf_token = prompt("csrftoken")?;
    if session_token.is_empty() || csrf_token.is_empty() {
        return Err("empty value, nothing saved".into());
    }
    let session = api::Session { session_token, csrf_token };
    let user = api::verify_session(&session).map_err(|e| format!("{e} Nothing saved."))?;
    api::save_session(&session)?;
    println!("Signed in as {user}. Saved to {}", state::config_dir().join("session.json").display());
    Ok(())
}

#[derive(Clone, Copy, ValueEnum)]
enum ListArg { All, Grind75, Neetcode150 }

#[derive(Clone, Copy, ValueEnum)]
enum DifficultyArg { Easy, Medium, Hard }

impl From<ListArg> for ListFilter {
    fn from(arg: ListArg) -> Self {
        match arg {
            ListArg::All => ListFilter::All,
            ListArg::Grind75 => ListFilter::Only(ListId::Grind75),
            ListArg::Neetcode150 => ListFilter::Only(ListId::NeetCode150),
        }
    }
}

impl From<DifficultyArg> for Difficulty {
    fn from(arg: DifficultyArg) -> Self {
        match arg {
            DifficultyArg::Easy => Difficulty::Easy,
            DifficultyArg::Medium => Difficulty::Medium,
            DifficultyArg::Hard => Difficulty::Hard,
        }
    }
}

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let dir = state::config_dir();
    match cli.command {
        Some(Command::Test { problem }) => return Ok(test(&problem, &dir)),
        Some(Command::Login) => {
            login()?;
            return Ok(ExitCode::SUCCESS);
        }
        Some(Command::Code { editor }) => {
            let editor = cli::pick_editor(editor, |var| std::env::var(var).ok(), cli::configured_editor(&dir));
            return Ok(code::run(&editor));
        }
        None => {}
    }
    let catalog = Catalog::embedded();
    let mut unlisted = None;
    let open = match cli.problem.as_deref().map(|name| cli::find_problem(&catalog, name)).transpose() {
        Ok(open) => open,
        Err(cli::Usage::NotInLists(n)) if Index::embedded().get(ProblemId(n)).is_some() => {
            unlisted = Some(ProblemId(n));
            None
        }
        Err(cli::Usage::NotInLists(n)) => {
            eprintln!("grind: LeetCode has no problem #{n}.");
            return Ok(ExitCode::from(2));
        }
        Err(usage) => {
            eprintln!("{usage}");
            return Ok(ExitCode::from(2));
        }
    };
    let _board = match session::claim_read() {
        Ok(guard) => guard,
        Err(busy) => {
            eprintln!("{busy}");
            return Ok(ExitCode::FAILURE);
        }
    };
    let progress = AppState::load(&dir)?;

    let mut app = App::new(catalog, progress, cli.list.into(), cli.difficulty.map(Difficulty::from));
    if let Some(idx) = open {
        let Some(row) = app.filtered.iter().position(|&i| i == idx) else {
            eprintln!("grind: {} is not in the list chosen by --list and --difficulty.", cli.problem.unwrap_or_default());
            return Ok(ExitCode::from(2));
        };
        app.list_state.select(Some(row));
        app.open_selected();
    }
    if let Some(id) = unlisted {
        app.go_to(id);
    }
    tui::run(&mut app)?;

    if let Some(idx) = app.selected() {
        app.progress.last_problem_id = Some(app.catalog.problems()[idx].id);
    }
    app.progress.save(&dir)?;
    Ok(ExitCode::SUCCESS)
}

fn test(problem: &str, dir: &std::path::Path) -> ExitCode {
    let suites = Suites::embedded();
    let result = cli::resolve(problem, dir, &Catalog::embedded(), &suites).map(|request| {
        let outcome = runner::run(request.suite, &request.file);
        println!("{}", tui::outcome_text(&outcome, &request.slug));
        outcome
    });
    if let Err(usage) = &result {
        eprintln!("{usage}");
    }
    cli::exit_code(&result)
}
