use anyhow::{Context, Result, bail};
use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

pub(crate) fn ensure_valid_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("name cannot be empty");
    }
    Ok(())
}

pub(crate) fn sanitize_dir_name(name: &str) -> String {
    name.chars()
        .map(|ch| if is_invalid_dir_char(ch) { '-' } else { ch })
        .collect()
}

fn is_invalid_dir_char(ch: char) -> bool {
    matches!(
        ch,
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
    ) || ch.is_control()
}

pub(crate) fn lock_meta(meta_dir: &Path) -> Result<File> {
    let lock_path = meta_dir.join("lock");
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&lock_path)
        .with_context(|| format!("open lock {}", lock_path.display()))?;
    file.lock_exclusive()
        .with_context(|| format!("lock {}", lock_path.display()))?;
    Ok(file)
}

pub(crate) fn write_new_file(path: &Path, content: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .with_context(|| format!("create {}", path.display()))?;
    file.write_all(content)
        .with_context(|| format!("write {}", path.display()))?;
    Ok(())
}
