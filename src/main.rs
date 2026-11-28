mod catalog;
mod cli;
mod runner;
mod state;
mod tui;

use catalog::{Catalog, Difficulty, ListId};
use clap::{Parser, Subcommand, ValueEnum};
use runner::Suites;
use state::AppState;
use std::process::ExitCode;
use tui::{App, ListFilter};

#[derive(Parser)]
#[command(name = "grind", version, about = "grind-tui: Grind 75 and NeetCode 150 in your terminal, offline")]
struct Cli {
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
        #[arg(value_name = "PROBLEM", help = "A slug (two-sum) or a path to its .js solution file")]
        problem: String,
    },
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
    if let Some(Command::Test { problem }) = cli.command {
        return Ok(test(&problem, &dir));
    }
    let progress = AppState::load(&dir)?;

    let mut app = App::new(
        Catalog::embedded(),
        progress,
        tui::load_editors(),
        cli.list.into(),
        cli.difficulty.map(Difficulty::from),
    );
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
