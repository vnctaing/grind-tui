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
#[command(args_conflicts_with_subcommands = true)]
struct Cli {
    #[arg(value_name = "PROBLEM", help = "Open this problem's page (a slug such as two-sum)")]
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
        #[arg(value_name = "PROBLEM", help = "A slug (two-sum) or a path to its .js solution file")]
        problem: String,
    },
    #[command(about = "Open a problem's solution file in your editor, seeding the starter if it is missing")]
    Edit {
        #[arg(value_name = "PROBLEM", required = true, help = "A slug (two-sum), a title (two sum), or a unique part of either")]
        problem: Vec<String>,
        #[arg(long, value_name = "CMD", help = "Editor to run instead of $VISUAL, $EDITOR or editors.json")]
        editor: Option<String>,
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
    match cli.command {
        Some(Command::Test { problem }) => return Ok(test(&problem, &dir)),
        Some(Command::Edit { problem, editor }) => return Ok(edit(&problem.join(" "), editor)),
        None => {}
    }
    let catalog = Catalog::embedded();
    let open = match cli.problem.as_deref().map(|slug| cli::find_problem(&catalog, slug)).transpose() {
        Ok(open) => open,
        Err(usage) => {
            eprintln!("{usage}");
            return Ok(ExitCode::from(2));
        }
    };
    let progress = AppState::load(&dir)?;

    let mut app = App::new(
        catalog,
        progress,
        tui::load_editors(),
        cli.list.into(),
        cli.difficulty.map(Difficulty::from),
    );
    if let Some(idx) = open {
        let Some(row) = app.filtered.iter().position(|&i| i == idx) else {
            eprintln!("grind: {} is not in the list chosen by --list and --difficulty.", cli.problem.unwrap_or_default());
            return Ok(ExitCode::from(2));
        };
        app.list_state.select(Some(row));
        app.open_selected();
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

fn edit(query: &str, editor: Option<String>) -> ExitCode {
    use std::os::unix::process::CommandExt;
    let catalog = Catalog::embedded();
    let idx = match cli::find_by_query(&catalog, query) {
        Ok(idx) => idx,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    let file = tui::seed_solution(&catalog.problems()[idx]);
    let configured = tui::load_editors().into_iter().find(|ed| !ed.detach).map(|ed| ed.command);
    let editor = cli::pick_editor(editor, |key| std::env::var(key).ok(), configured);
    let mut words = editor.split_whitespace();
    let program = words.next().unwrap_or("nvim");
    let err = std::process::Command::new(program).args(words).arg(&file).exec();
    eprintln!("grind: cannot run {program}: {err}");
    ExitCode::from(127)
}
