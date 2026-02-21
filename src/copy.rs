use anyhow::{Context, Result, bail};
use glob::{MatchOptions, glob_with};
use std::fs;
use std::path::{Path, PathBuf};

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
        let result = match copy_item(anchor, worktree_path, item, preset.overwrite) {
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

fn copy_item(anchor: &Path, worktree_path: &Path, item: &str, overwrite: bool) -> Result<String> {
    let sources = resolve_sources(anchor, item)?;
    let mut copied = false;
    for src in sources {
        let rel = src
            .strip_prefix(anchor)
            .with_context(|| format!("source outside anchor: {}", src.display()))?;
        let dest = worktree_path.join(rel);
        let status = copy_path(&src, &dest, overwrite)?;
        if status == "copied" {
            copied = true;
        }
    }
    Ok(if copied { "copied" } else { "skip" }.to_string())
}

fn resolve_sources(anchor: &Path, item: &str) -> Result<Vec<PathBuf>> {
    if !has_glob(item) {
        return Ok(vec![anchor.join(item)]);
    }

    let pattern = anchor.join(item);
    let pattern_str = pattern.to_string_lossy().to_string();
    let mut sources = Vec::new();
    let options = MatchOptions {
        case_sensitive: true,
        require_literal_separator: false,
        // include dotfiles such as ".env"
        require_literal_leading_dot: false,
    };
    for entry in glob_with(&pattern_str, options)
        .with_context(|| format!("invalid copy pattern: {item}"))?
    {
        let path = entry.with_context(|| format!("glob failed: {item}"))?;
        sources.push(path);
    }
    if sources.is_empty() {
        bail!("source not found: {}", pattern.display());
    }
    Ok(sources)
}

fn has_glob(item: &str) -> bool {
    item.contains('*') || item.contains('?') || item.contains('[')
}

fn copy_path(src: &Path, dest: &Path, overwrite: bool) -> Result<String> {
    if !src.exists() {
        bail!("source not found: {}", src.display());
    }
    if dest.exists() && !overwrite {
        return Ok("skip".to_string());
    }
    let metadata = fs::symlink_metadata(src).with_context(|| format!("stat {}", src.display()))?;
    if metadata.file_type().is_symlink() {
        bail!("symlink copy not supported: {}", src.display());
    }
    if metadata.is_dir() {
        copy_dir_recursive(src, dest, overwrite)?;
    } else {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
        }
        fs::copy(src, dest).with_context(|| format!("copy {}", src.display()))?;
    }
    Ok("copied".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CopyPreset;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time should be monotonic")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("wt-copy-{tag}-{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn glob_copies_dotfiles() {
        let anchor = make_temp_dir("anchor");
        let wt = make_temp_dir("worktree");
        fs::write(anchor.join(".env"), "SECRET=1\n").expect("write dotfile");
        fs::write(anchor.join("plain.txt"), "ok\n").expect("write plain file");

        let preset = CopyPreset {
            items: vec!["*".to_string()],
            overwrite: false,
        };
        let results = apply_copy_preset("test", &preset, &anchor, &wt);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].status, "copied");
        assert!(wt.join(".env").exists());
        assert!(wt.join("plain.txt").exists());

        let _ = fs::remove_dir_all(anchor);
        let _ = fs::remove_dir_all(wt);
    }
}

fn copy_dir_recursive(src: &Path, dest: &Path, overwrite: bool) -> Result<()> {
    fs::create_dir_all(dest).with_context(|| format!("create {}", dest.display()))?;
    for entry in fs::read_dir(src).with_context(|| format!("read {}", src.display()))? {
        let entry = entry?;
        let path = entry.path();
        let dest_path = dest.join(entry.file_name());
        let metadata =
            fs::symlink_metadata(&path).with_context(|| format!("stat {}", path.display()))?;
        if metadata.file_type().is_symlink() {
            bail!("symlink copy not supported: {}", path.display());
        }
        if metadata.is_dir() {
            copy_dir_recursive(&path, &dest_path, overwrite)?;
        } else {
            if dest_path.exists() && !overwrite {
                continue;
            }
            fs::copy(&path, &dest_path).with_context(|| format!("copy {}", path.display()))?;
        }
    }
    Ok(())
}
