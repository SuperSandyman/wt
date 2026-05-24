mod commands;
mod config;
mod copy;
mod db;
mod git;
mod util;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "wt", version, about = "Worktree management CLI")]
struct Cli {
    #[arg(long)]
    worktrees_dir: Option<String>,
    #[arg(long)]
    meta_subdir: Option<String>,
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    Init,
    Add {
        name: String,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        detach: bool,
        #[arg(long)]
        copy: Option<String>,
        #[arg(long)]
        no_copy: bool,
        #[arg(long)]
        branch_template: Option<String>,
        #[arg(long)]
        start_dir: Option<String>,
    },
    List {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        verbose: bool,
    },
    Path {
        name: String,
    },
    Rm {
        name: String,
        #[arg(long)]
        with_branch: bool,
        #[arg(long)]
        keep_branch: bool,
        #[arg(long)]
        remote: Option<String>,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        no_guard: bool,
    },
    Nuke {
        name: String,
        #[arg(long)]
        remote: Option<String>,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        no_guard: bool,
    },
    Prune {
        #[arg(long)]
        dry_run: bool,
    },
    Open {
        name: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match &cli.cmd {
        Commands::Init => commands::cmd_init(&cli),
        Commands::Add {
            name,
            branch,
            from,
            detach,
            copy,
            no_copy,
            branch_template,
            start_dir,
        } => commands::cmd_add(
            &cli,
            name,
            branch.as_deref(),
            from.as_deref(),
            *detach,
            copy.as_deref(),
            *no_copy,
            branch_template.as_deref(),
            start_dir.as_deref(),
        ),
        Commands::List { json, verbose } => commands::cmd_list(&cli, *json, *verbose),
        Commands::Path { name } => commands::cmd_path(&cli, name),
        Commands::Rm {
            name,
            with_branch,
            keep_branch,
            remote,
            force,
            no_guard,
        } => commands::cmd_rm(
            &cli,
            name,
            *with_branch,
            *keep_branch,
            remote.as_deref(),
            *force,
            *no_guard,
        ),
        Commands::Prune { dry_run } => commands::cmd_prune(&cli, *dry_run),
        Commands::Open { name } => commands::cmd_open(&cli, name),
        Commands::Nuke {
            name,
            remote,
            force,
            no_guard,
        } => commands::cmd_nuke(&cli, name, remote.as_deref(), *force, *no_guard),
    }
}
