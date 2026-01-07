use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;

use crate::config::CopyPreset;
use crate::db::CopyResult;

pub(crate) fn apply_copy_preset(
    preset_name: &str,
    preset: &CopyPreset,
    anchor: &Path,
    worktree_path: &Path,
) -> Vec<CopyResult> {
    let mut results = Vec::new();
    for item in &preset.items {
        let src = anchor.join(item);
        let dest = worktree_path.join(item);
        let result = match copy_path(&src, &dest, preset.overwrite) {
            Ok(status) => CopyResult {
                item: item.clone(),
                status,
                message: None,
            },
            Err(err) => CopyResult {
                item: item.clone(),
                status: "fail".to_string(),
                message: Some(err.to_string()),
            },
        };
        results.push(result);
    }
    if results.iter().any(|r| r.status == "fail") {
        eprintln!("copy preset {preset_name} had failures");
    }
    results
}

fn copy_path(src: &Path, dest: &Path, overwrite: bool) -> Result<String> {
    if !src.exists() {
        bail!("source not found: {}", src.display());
    }
    if dest.exists() && !overwrite {
        return Ok("skip".to_string());
    }
    let metadata = fs::symlink_metadata(src)
        .with_context(|| format!("stat {}", src.display()))?;
    if metadata.file_type().is_symlink() {
        bail!("symlink copy not supported: {}", src.display());
    }
    if metadata.is_dir() {
        copy_dir_recursive(src, dest, overwrite)?;
    } else {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        fs::copy(src, dest).with_context(|| format!("copy {}", src.display()))?;
    }
    Ok("copied".to_string())
}

fn copy_dir_recursive(src: &Path, dest: &Path, overwrite: bool) -> Result<()> {
    fs::create_dir_all(dest).with_context(|| format!("create {}", dest.display()))?;
    for entry in fs::read_dir(src).with_context(|| format!("read {}", src.display()))? {
        let entry = entry?;
        let path = entry.path();
        let dest_path = dest.join(entry.file_name());
        let metadata = fs::symlink_metadata(&path)
            .with_context(|| format!("stat {}", path.display()))?;
        if metadata.file_type().is_symlink() {
            bail!("symlink copy not supported: {}", path.display());
        }
        if metadata.is_dir() {
            copy_dir_recursive(&path, &dest_path, overwrite)?;
        } else {
            if dest_path.exists() && !overwrite {
                continue;
            }
            fs::copy(&path, &dest_path)
                .with_context(|| format!("copy {}", path.display()))?;
        }
    }
    Ok(())
}
