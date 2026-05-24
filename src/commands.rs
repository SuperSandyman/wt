use anyhow::{Context, Result, bail};
use chrono::Utc;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::config::{
    Config, apply_cli_overrides, apply_env_overrides, load_config, resolve_meta_subdir,
};
use crate::copy::apply_copy_preset;
use crate::db::{DB_VERSION, Db, DbWorktree, load_db, save_db};
use crate::git::{
    git_branch_exists, list_git_worktrees, resolve_anchor, resolve_anchor_from,
    resolve_git_common_dir, run_git, run_remove_guards,
};
use crate::util::{ensure_valid_name, lock_meta, sanitize_dir_name, write_new_file};

const DEFAULT_REMOTE: &str = "origin";

#[derive(Debug, Serialize)]
struct ListItem {
    name: Option<String>,
    path: String,
    branch: Option<String>,
    head: Option<String>,
    detached: bool,
    derived_from: Option<String>,
    created_at: Option<String>,
    copy_preset: Option<String>,
    missing: bool,
}

pub(crate) fn cmd_init(cli: &crate::Cli) -> Result<()> {
    let anchor = resolve_anchor()?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    fs::create_dir_all(&meta_dir)
        .with_context(|| format!("create meta dir {}", meta_dir.display()))?;

    let config_path = meta_dir.join("config.toml");
    let db_path = meta_dir.join("db.json");

    let mut config = Config::default();
    apply_env_overrides(&mut config);
    apply_cli_overrides(&mut config, cli);
    config.paths.meta_subdir = meta_subdir;

    write_new_file(&config_path, toml::to_string_pretty(&config)?.as_bytes())?;
    let db = Db {
        version: DB_VERSION,
        worktrees: Vec::new(),
    };
    write_new_file(&db_path, serde_json::to_string_pretty(&db)?.as_bytes())?;

    println!("initialized {}", meta_dir.display());
    Ok(())
}

pub(crate) fn cmd_add(
    cli: &crate::Cli,
    name: &str,
    branch: Option<&str>,
    from: Option<&str>,
    detach: bool,
    copy: Option<&str>,
    no_copy: bool,
    branch_template_override: Option<&str>,
    start_dir: Option<&str>,
) -> Result<()> {
    ensure_valid_name(name)?;
    if detach && branch.is_some() {
        bail!("--detach cannot be used with --branch");
    }
    if no_copy && copy.is_some() {
        bail!("--no-copy cannot be used with --copy");
    }

    let anchor = resolve_anchor_from(start_dir.map(Path::new))?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    let config = load_config(&meta_dir, cli, false)?;
    let branch_template = branch_template_override.unwrap_or(&config.naming.branch_template);

    let copy_preset = match copy {
        Some(preset_name) if !no_copy => Some((
            preset_name.to_string(),
            config
                .copy_presets
                .get(preset_name)
                .cloned()
                .with_context(|| format!("copy preset not found: {preset_name}"))?,
        )),
        _ => None,
    };

    let _lock = lock_meta(&meta_dir)?;
    let mut db = load_db(&meta_dir)?;

    if db.worktrees.iter().any(|wt| wt.name == name) {
        bail!("worktree name already exists in db: {name}");
    }

    let worktrees_root = anchor.join(&config.paths.worktrees_dir);
    fs::create_dir_all(&worktrees_root)
        .with_context(|| format!("create worktrees dir {}", worktrees_root.display()))?;
    let sanitized_dir_name = sanitize_dir_name(name);
    let wt_path = worktrees_root.join(&sanitized_dir_name);
    if wt_path.exists() {
        bail!("worktree path already exists: {}", wt_path.display());
    }

    let wt_path_str = wt_path
        .to_str()
        .context("worktree path contains invalid utf-8")?;

    let (branch_name, derived_from) = if detach {
        (None, from.map(|s| s.to_string()))
    } else {
        let branch_name = branch
            .map(|s| s.to_string())
            .unwrap_or_else(|| branch_template.replace("{name}", name));
        (Some(branch_name), from.map(|s| s.to_string()))
    };

    let branch_exists = if let Some(branch_name) = &branch_name {
        git_branch_exists(&anchor, branch_name)?
    } else {
        false
    };

    if branch_exists && from.is_some() {
        bail!("--from cannot be used when the branch already exists");
    }

    let mut args = vec!["worktree", "add"];
    if detach {
        args.push("--detach");
        args.push(wt_path_str);
        args.push(from.unwrap_or("HEAD"));
    } else if let Some(branch_name) = &branch_name {
        if branch_exists {
            args.push(wt_path_str);
            args.push(branch_name);
        } else {
            args.push("-b");
            args.push(branch_name);
            args.push(wt_path_str);
            if let Some(from) = from {
                args.push(from);
            }
        }
    }

    run_git(&args, Some(&anchor))?;

    let (copy_preset_name, copy_results, copy_failed) = match copy_preset {
        Some((preset_name, preset)) => {
            let results = apply_copy_preset(&preset_name, &preset, &anchor, &wt_path);
            let failure = results.iter().any(|r| r.status == "fail");
            if failure {
                eprintln!("copy preset completed with failures");
            }
            (Some(preset_name), Some(results), failure)
        }
        _ => (None, None, false),
    };

    let entry = DbWorktree {
        name: name.to_string(),
        path: wt_path_str.to_string(),
        branch: branch_name,
        derived_from,
        created_at: Utc::now().to_rfc3339(),
        copy_preset: copy_preset_name,
        copy_results,
    };

    db.worktrees.push(entry);
    save_db(&meta_dir, &db)?;

    println!("added {}", wt_path.display());
    if copy_failed {
        bail!("copy preset had failures");
    }
    Ok(())
}

pub(crate) fn cmd_list(cli: &crate::Cli, json: bool, verbose: bool) -> Result<()> {
    let anchor = resolve_anchor()?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    let config = load_config(&meta_dir, cli, false)?;
    let db = load_db(&meta_dir)?;
    let git_worktrees = list_git_worktrees(&anchor)?;

    let mut db_by_path: HashMap<String, DbWorktree> = HashMap::new();
    for entry in db.worktrees {
        db_by_path.insert(entry.path.clone(), entry);
    }

    let mut seen_paths = HashSet::new();
    let mut items = Vec::new();

    for git_entry in &git_worktrees {
        seen_paths.insert(git_entry.path.clone());
        let db_entry = db_by_path.get(&git_entry.path);
        let item = ListItem {
            name: db_entry.map(|e| e.name.clone()),
            path: git_entry.path.clone(),
            branch: git_entry.branch.clone(),
            head: git_entry.head.clone(),
            detached: git_entry.detached,
            derived_from: db_entry.and_then(|e| e.derived_from.clone()),
            created_at: db_entry.and_then(|e| Some(e.created_at.clone())),
            copy_preset: db_entry.and_then(|e| e.copy_preset.clone()),
            missing: false,
        };
        items.push(item);
    }

    for (path, entry) in db_by_path {
        if seen_paths.contains(&path) {
            continue;
        }
        items.push(ListItem {
            name: Some(entry.name),
            path,
            branch: entry.branch,
            head: None,
            detached: false,
            derived_from: entry.derived_from,
            created_at: Some(entry.created_at),
            copy_preset: entry.copy_preset,
            missing: true,
        });
    }

    if json {
        let out = serde_json::to_string_pretty(&items)?;
        println!("{out}");
        return Ok(());
    }

    let worktrees_dir = config.paths.worktrees_dir;
    for item in items {
        if verbose {
            println!("name: {}", item.name.unwrap_or_else(|| "-".to_string()));
            println!("path: {}", item.path);
            println!(
                "branch: {}",
                item.branch.clone().unwrap_or_else(|| {
                    if item.detached {
                        "(detached)".into()
                    } else {
                        "-".into()
                    }
                })
            );
            println!(
                "derived-from: {}",
                item.derived_from.unwrap_or_else(|| "-".into())
            );
            println!(
                "created-at: {}",
                item.created_at.unwrap_or_else(|| "-".into())
            );
            println!(
                "copy-preset: {}",
                item.copy_preset.unwrap_or_else(|| "-".into())
            );
            if item.missing {
                println!("status: missing");
            }
            println!();
        } else {
            let name = item.name.unwrap_or_else(|| "-".to_string());
            let branch = item.branch.unwrap_or_else(|| {
                if item.detached {
                    "(detached)".into()
                } else {
                    "-".into()
                }
            });
            let marker = if item.missing { "(missing)" } else { "" };
            println!("{name}\t{branch}\t{}{}", item.path, marker);
        }
    }

    if verbose {
        println!("worktrees_dir: {}", worktrees_dir);
    }

    Ok(())
}

pub(crate) fn cmd_path(cli: &crate::Cli, name: &str) -> Result<()> {
    let anchor = resolve_anchor()?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    let db = load_db(&meta_dir)?;
    let entry = db
        .worktrees
        .into_iter()
        .find(|wt| wt.name == name)
        .with_context(|| format!("worktree not found: {name}"))?;

    println!("{}", entry.path);
    Ok(())
}

pub(crate) fn cmd_rm(
    cli: &crate::Cli,
    name: &str,
    with_branch: bool,
    keep_branch: bool,
    remote: Option<&str>,
    force: bool,
    no_guard: bool,
) -> Result<()> {
    if with_branch && keep_branch {
        bail!("--with-branch and --keep-branch cannot be used together");
    }

    let anchor = resolve_anchor()?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    let config = load_config(&meta_dir, cli, false)?;

    let _lock = lock_meta(&meta_dir)?;
    let mut db = load_db(&meta_dir)?;
    let entry_index = db
        .worktrees
        .iter()
        .position(|wt| wt.name == name)
        .with_context(|| format!("worktree not found: {name}"))?;
    let entry = db.worktrees[entry_index].clone();

    let git_worktrees = list_git_worktrees(&anchor)?;
    let git_entry = git_worktrees
        .iter()
        .find(|wt| wt.path == entry.path)
        .with_context(|| format!("worktree path not found in git: {}", entry.path))?;

    if !no_guard && !force {
        run_remove_guards(&config, &entry, git_entry, &git_worktrees)?;
    }

    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&entry.path);
    run_git(&args, Some(&anchor))?;

    db.worktrees.remove(entry_index);
    save_db(&meta_dir, &db)?;

    let delete_branch = if keep_branch {
        false
    } else if with_branch {
        true
    } else {
        config.remove.delete_branch_by_default
    };

    let branch_name = git_entry.branch.clone();
    if delete_branch {
        let branch_name = branch_name
            .as_deref()
            .context("branch name required to delete branch")?;
        run_git(&["branch", "-D", branch_name], Some(&anchor))?;
    }

    let remote_name = match remote {
        Some(name) => Some(name.to_string()),
        None if config.remove.delete_remote_by_default => Some(DEFAULT_REMOTE.to_string()),
        None => None,
    };

    if let Some(remote_name) = remote_name {
        let branch_name = branch_name
            .as_deref()
            .context("branch name required to delete remote branch")?;
        run_git(
            &["push", &remote_name, "--delete", branch_name],
            Some(&anchor),
        )?;
    }

    println!("removed {}", entry.path);
    Ok(())
}

pub(crate) fn cmd_nuke(
    cli: &crate::Cli,
    name: &str,
    remote: Option<&str>,
    force: bool,
    no_guard: bool,
) -> Result<()> {
    let anchor = resolve_anchor()?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    let config = load_config(&meta_dir, cli, false)?;

    let _lock = lock_meta(&meta_dir)?;
    let mut db = load_db(&meta_dir)?;
    let entry_index = db
        .worktrees
        .iter()
        .position(|wt| wt.name == name)
        .with_context(|| format!("worktree not found: {name}"))?;
    let entry = db.worktrees[entry_index].clone();

    let git_worktrees = list_git_worktrees(&anchor)?;
    let git_entry = git_worktrees
        .iter()
        .find(|wt| wt.path == entry.path)
        .with_context(|| format!("worktree path not found in git: {}", entry.path))?;

    if !no_guard && !force {
        run_remove_guards(&config, &entry, git_entry, &git_worktrees)?;
    }

    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&entry.path);
    run_git(&args, Some(&anchor))?;

    db.worktrees.remove(entry_index);
    save_db(&meta_dir, &db)?;

    let branch_name = git_entry
        .branch
        .as_deref()
        .context("branch name required to delete branch")?;
    run_git(&["branch", "-D", branch_name], Some(&anchor))?;

    let remote_name = remote.unwrap_or(DEFAULT_REMOTE);
    run_git(
        &["push", remote_name, "--delete", branch_name],
        Some(&anchor),
    )?;

    println!("nuked {}", entry.path);
    Ok(())
}

pub(crate) fn cmd_prune(cli: &crate::Cli, dry_run: bool) -> Result<()> {
    let anchor = resolve_anchor()?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    let _lock = lock_meta(&meta_dir)?;
    let mut db = load_db(&meta_dir)?;

    let mut args = vec!["worktree", "prune"];
    if dry_run {
        args.push("-n");
    }
    run_git(&args, Some(&anchor))?;

    let git_worktrees = list_git_worktrees(&anchor)?;
    let mut active_paths = HashSet::new();
    for wt in git_worktrees {
        active_paths.insert(wt.path);
    }

    let mut removed = Vec::new();
    db.worktrees.retain(|entry| {
        if active_paths.contains(&entry.path) {
            true
        } else {
            removed.push(entry.name.clone());
            false
        }
    });

    if dry_run {
        if removed.is_empty() {
            println!("no stale db entries");
        } else {
            println!("stale db entries: {}", removed.join(", "));
        }
        return Ok(());
    }

    save_db(&meta_dir, &db)?;
    if removed.is_empty() {
        println!("pruned: no stale db entries");
    } else {
        println!("pruned stale db entries: {}", removed.join(", "));
    }
    Ok(())
}

pub(crate) fn cmd_open(cli: &crate::Cli, name: &str) -> Result<()> {
    let anchor = resolve_anchor()?;
    let git_common = resolve_git_common_dir(&anchor)?;
    let meta_subdir = resolve_meta_subdir(cli)?;
    let meta_dir = git_common.join(&meta_subdir);

    let db = load_db(&meta_dir)?;
    let entry = db
        .worktrees
        .iter()
        .find(|wt| wt.name == name)
        .with_context(|| format!("worktree not found: {name}"))?;

    if !std::path::Path::new(&entry.path).exists() {
        bail!("worktree path not found on disk: {}", entry.path);
    }

    let status = Command::new("code")
        .arg(&entry.path)
        .status()
        .with_context(|| format!("run code {}", entry.path))?;
    if !status.success() {
        bail!("failed to open VS Code for {}", entry.path);
    }

    Ok(())
}
