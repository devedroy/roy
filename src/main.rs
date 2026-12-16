mod codex_rules;
mod commands;
mod content;
mod fsutil;
mod install;
mod registry;
mod tools;
mod ui;
mod upgrade;

use std::path::{Path, PathBuf};

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

use crate::tools::{Scope, Tool};

#[derive(Parser, Debug)]
#[command(
    name = "roy",
    version,
    arg_required_else_help = true,
    about = "Install and manage reusable AI skills, rules and workflows for Claude Code, Cursor and Codex"
)]
struct Cli {
    /// Operate on user-level (home directory) tool configuration instead of the current repository.
    #[arg(long, global = true)]
    global: bool,
    /// Restrict to a tool (repeatable or comma-separated). Without it, tools are auto-detected.
    #[arg(long = "tool", value_enum, value_delimiter = ',', global = true)]
    tools: Vec<Tool>,
    /// Show what would change without writing files or the registry.
    #[arg(long, global = true)]
    dry_run: bool,
    /// Hide progress indicators and status markers; results and errors are still printed.
    #[arg(long, short, global = true)]
    quiet: bool,
    /// Show status markers without animated spinners.
    #[arg(long, global = true)]
    no_animated: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Initialize the current repository: choose content and install it.
    Init {
        /// Categories or components (e.g. `android ai` or `android/debugging`).
        items: Vec<String>,
    },
    /// Install categories or components into detected (or --tool) tools.
    Add {
        #[arg(required = true)]
        items: Vec<String>,
    },
    /// Show available content and what is installed here.
    List,
    /// Install already-selected content into newly detected tools (additive).
    Sync,
    /// Sync, then update installed content to the bundled versions.
    Update {
        /// Skip detection of newly added tools.
        #[arg(long)]
        no_sync: bool,
        /// Update every registered installation.
        #[arg(long)]
        all: bool,
    },
    /// Upgrade the roy binary from a verified GitHub Release.
    Upgrade {
        /// Install this release tag (e.g. v0.2.0) instead of the latest.
        #[arg(long, value_name = "VERSION")]
        to: Option<String>,
    },
    /// Remove categories or components; only unmodified Roy-managed files are deleted.
    Remove {
        #[arg(required = true)]
        items: Vec<String>,
    },
    /// Preview an opt-in Codex rules block for the repository's AGENTS.md.
    CodexRules {
        /// Categories or rule IDs for the entire managed block.
        #[arg(required_unless_present = "remove", conflicts_with = "remove")]
        items: Vec<String>,
        /// Write the previewed change instead of just showing it.
        #[arg(long)]
        apply: bool,
        /// Remove the intact managed block instead of replacing it.
        #[arg(long)]
        remove: bool,
    },
    /// Diagnose installation, registry and tool synchronization state.
    Doctor,
    /// Register existing Roy content that matches this Roy version exactly (e.g. after cloning).
    Adopt,
}

pub fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set".to_string())
}

/// Repository root: nearest ancestor containing `.git`, else the current directory.
fn project_root() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir()
        .and_then(|p| p.canonicalize())
        .map_err(|e| format!("cannot resolve current directory: {e}"))?;
    let root = cwd
        .ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
        .unwrap_or(cwd);
    let home = home_dir()?;
    if home.canonicalize().unwrap_or(home) == root {
        return Err("the current directory is your home directory; use --global for user-level configuration".into());
    }
    Ok(root)
}

fn run(cli: Cli) -> Result<i32, String> {
    if let Command::Upgrade { to } = &cli.command {
        return upgrade::run(to.as_deref(), cli.dry_run);
    }
    if let Command::CodexRules {
        items,
        apply,
        remove,
    } = &cli.command
    {
        if cli.global || cli.tools.iter().any(|tool| *tool != Tool::Codex) {
            return Err("codex-rules is only for project-level Codex instructions".into());
        }
        return codex_rules::run(&project_root()?, items, *apply && !cli.dry_run, *remove);
    }
    let (scope, root) = if cli.global {
        let home = home_dir()?;
        (Scope::Global, home.canonicalize().unwrap_or(home))
    } else {
        (Scope::Project, project_root()?)
    };
    let mut tools = cli.tools.clone();
    tools.sort();
    tools.dedup();
    let ctx = commands::Ctx {
        lib: content::Library::load()?,
        scope,
        root,
        tools: (!tools.is_empty()).then_some(tools),
        dry_run: cli.dry_run,
    };
    match cli.command {
        Command::Init { items } => commands::init(ctx, &items),
        Command::Add { items } => commands::add(&ctx, &items),
        Command::List => commands::list(&ctx),
        Command::Sync => commands::sync(&ctx),
        Command::Update { no_sync, all } => commands::update(&ctx, no_sync, all),
        Command::Remove { items } => commands::remove(&ctx, &items),
        Command::Doctor => commands::doctor(&ctx),
        Command::Adopt => commands::adopt(&ctx),
        Command::Upgrade { .. } | Command::CodexRules { .. } => unreachable!(),
    }
}

fn main() {
    let width = console::Term::stdout()
        .size_checked()
        .or_else(|| console::Term::stderr().size_checked())
        .map(|(_, columns)| usize::from(columns));
    let matches = Cli::command()
        .before_help(ui::banner::render(width, true))
        .get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    ui::init(ui::Settings::resolve(
        &ui::Terminal::current(),
        cli.quiet,
        cli.no_animated,
    ));
    let progress = matches!(
        cli.command,
        Command::Init { .. }
            | Command::Add { .. }
            | Command::Sync
            | Command::Update { .. }
            | Command::Upgrade { .. }
    );
    let dry_run = cli.dry_run;
    if progress {
        ui::intro();
    }
    let code = match run(cli) {
        Ok(code) => {
            if progress && code == 0 {
                ui::outro(dry_run);
            }
            code
        }
        Err(e) => {
            ui::error(&e);
            1
        }
    };
    std::process::exit(code);
}
