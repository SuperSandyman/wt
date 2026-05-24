use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::Config;
use crate::db::DbWorktree;

#[derive(Debug, Clone)]
pub(crate) struct GitWorktree {
    pub(crate) path: String,
    pub(crate) head: Option<String>,
    pub(crate) branch: Option<String>,
    pub(crate) detached: bool,
}

pub(crate) fn list_git_worktrees(anchor: &Path) -> Result<Vec<GitWorktree>> {
    let output = run_git(&["worktree", "list", "--porcelain"], Some(anchor))?;
    Ok(parse_worktree_list(&output))
}

fn parse_worktree_list(output: &str) -> Vec<GitWorktree> {
    let mut entries = Vec::new();
    let mut current: Option<GitWorktree> = None;

    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("worktree ") {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            current = Some(GitWorktree {
                path: rest.trim().to_string(),
                head: None,
                branch: None,
                detached: false,
            });
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("HEAD ") {
            entry.head = Some(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("branch ") {
            let branch = rest.trim();
            entry.branch = Some(
                branch
                    .strip_prefix("refs/heads/")
                    .unwrap_or(branch)
                    .to_string(),
            );
        } else if line.trim() == "detached" {
            entry.detached = true;
        }
    }

    if let Some(entry) = current {
        entries.push(entry);
    }

    entries
}

pub(crate) fn run_git(args: &[&str], cwd: Option<&Path>) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let output = cmd
        .output()
        .with_context(|| format!("run git {}", args.join(" ")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("git {} failed: {}", args.join(" "), stderr.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub(crate) fn resolve_anchor() -> Result<PathBuf> {
    resolve_anchor_from(None)
}

pub(crate) fn resolve_anchor_from(start_dir: Option<&Path>) -> Result<PathBuf> {
    let output = run_git(&["rev-parse", "--show-toplevel"], start_dir)?;
    Ok(PathBuf::from(output))
}

pub(crate) fn resolve_git_common_dir(anchor: &Path) -> Result<PathBuf> {
    let output = run_git(&["rev-parse", "--git-common-dir"], Some(anchor))?;
    let path = PathBuf::from(output);
    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(anchor.join(path))
    }
}

pub(crate) fn git_branch_exists(anchor: &Path, branch: &str) -> Result<bool> {
    let status = Command::new("git")
        .args(["show-ref", "--verify", &format!("refs/heads/{branch}")])
        .current_dir(anchor)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .with_context(|| "run git show-ref")?;
    Ok(status.success())
}

pub(crate) fn run_remove_guards(
    config: &Config,
    entry: &DbWorktree,
    git_entry: &GitWorktree,
    all_worktrees: &[GitWorktree],
) -> Result<()> {
    if config.remove.require_clean_worktree {
        let status = run_git(&["-C", &entry.path, "status", "--porcelain"], None)?;
        if !status.trim().is_empty() {
            bail!("worktree has uncommitted changes");
        }
    }

    if let Some(branch) = &git_entry.branch {
        let used_elsewhere = all_worktrees
            .iter()
            .any(|wt| wt.branch.as_ref() == Some(branch) && wt.path != entry.path);
        if used_elsewhere {
            bail!("branch is used by another worktree");
        }
    }

    if let Some(branch) = &git_entry.branch {
        if let Ok(upstream) = run_git(
            &[
                "-C",
                &entry.path,
                "rev-parse",
                "--abbrev-ref",
                "--symbolic-full-name",
                "@{u}",
            ],
            None,
        ) {
            let counts = run_git(
                &[
                    "-C",
                    &entry.path,
                    "rev-list",
                    "--left-right",
                    "--count",
                    "@{u}...HEAD",
                ],
                None,
            )?;
            let parts: Vec<&str> = counts.split_whitespace().collect();
            if parts.len() == 2 {
                let behind: i64 = parts[0].parse().unwrap_or(0);
                let ahead: i64 = parts[1].parse().unwrap_or(0);
                if ahead > 0 || behind > 0 {
                    bail!("branch {branch} diverges from upstream {upstream}");
                }
            }
        }
    }

    Ok(())
}
