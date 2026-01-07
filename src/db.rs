use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub(crate) const DB_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Db {
    pub(crate) version: u32,
    pub(crate) worktrees: Vec<DbWorktree>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct DbWorktree {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) branch: Option<String>,
    pub(crate) derived_from: Option<String>,
    pub(crate) created_at: String,
    pub(crate) copy_preset: Option<String>,
    pub(crate) copy_results: Option<Vec<CopyResult>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CopyResult {
    pub(crate) item: String,
    pub(crate) status: String,
    pub(crate) message: Option<String>,
}

pub(crate) fn load_db(meta_dir: &Path) -> Result<Db> {
    let db_path = meta_dir.join("db.json");
    let content = fs::read_to_string(&db_path)
        .with_context(|| format!("read db {}", db_path.display()))?;
    let db: Db = serde_json::from_str(&content)
        .with_context(|| format!("parse db {}", db_path.display()))?;
    if db.version != DB_VERSION {
        bail!("unsupported db version {}", db.version);
    }
    Ok(db)
}

pub(crate) fn save_db(meta_dir: &Path, db: &Db) -> Result<()> {
    let db_path = meta_dir.join("db.json");
    fs::write(&db_path, serde_json::to_string_pretty(db)?.as_bytes())
        .with_context(|| format!("write db {}", db_path.display()))?;
    Ok(())
}
