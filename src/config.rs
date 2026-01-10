use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Config {
    #[serde(default)]
    pub(crate) paths: PathsConfig,
    #[serde(default)]
    pub(crate) naming: NamingConfig,
    #[serde(default)]
    pub(crate) remove: RemoveConfig,
    #[serde(default)]
    pub(crate) copy_presets: HashMap<String, CopyPreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PathsConfig {
    pub(crate) worktrees_dir: String,
    pub(crate) meta_subdir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct NamingConfig {
    pub(crate) branch_template: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RemoveConfig {
    pub(crate) default_target_branch: String,
    pub(crate) delete_branch_by_default: bool,
    pub(crate) delete_remote_by_default: bool,
    pub(crate) require_clean_worktree: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CopyPreset {
    pub(crate) items: Vec<String>,
    #[serde(default)]
    pub(crate) overwrite: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            paths: PathsConfig::default(),
            naming: NamingConfig::default(),
            remove: RemoveConfig::default(),
            copy_presets: HashMap::new(),
        }
    }
}

impl Default for PathsConfig {
    fn default() -> Self {
        Self {
            worktrees_dir: "worktrees".to_string(),
            meta_subdir: "wt".to_string(),
        }
    }
}

impl Default for NamingConfig {
    fn default() -> Self {
        Self {
            branch_template: "{name}".to_string(),
        }
    }
}

impl Default for RemoveConfig {
    fn default() -> Self {
        Self {
            default_target_branch: "main".to_string(),
            delete_branch_by_default: false,
            delete_remote_by_default: false,
            require_clean_worktree: true,
        }
    }
}

#[derive(Debug, Deserialize, Default)]
struct ConfigPartial {
    paths: Option<PathsPartial>,
    naming: Option<NamingPartial>,
    remove: Option<RemovePartial>,
    copy_presets: Option<HashMap<String, CopyPreset>>,
}

#[derive(Debug, Deserialize, Default)]
struct PathsPartial {
    worktrees_dir: Option<String>,
    meta_subdir: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct NamingPartial {
    branch_template: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct RemovePartial {
    default_target_branch: Option<String>,
    delete_branch_by_default: Option<bool>,
    delete_remote_by_default: Option<bool>,
    require_clean_worktree: Option<bool>,
}

pub(crate) fn load_config(
    meta_dir: &Path,
    cli: &crate::Cli,
    allow_missing: bool,
) -> Result<Config> {
    let config_path = meta_dir.join("config.toml");
    if !config_path.exists() {
        if allow_missing {
            let mut config = Config::default();
            apply_env_overrides(&mut config);
            apply_cli_overrides(&mut config, cli);
            return Ok(config);
        }
        bail!("config not found, run wt init");
    }

    let content = fs::read_to_string(&config_path)
        .with_context(|| format!("read config {}", config_path.display()))?;
    let partial: ConfigPartial = toml::from_str(&content)
        .with_context(|| format!("parse config {}", config_path.display()))?;
    let mut config = Config::default();
    merge_config(&mut config, partial);
    apply_env_overrides(&mut config);
    apply_cli_overrides(&mut config, cli);
    Ok(config)
}

fn merge_config(config: &mut Config, partial: ConfigPartial) {
    if let Some(paths) = partial.paths {
        if let Some(worktrees_dir) = paths.worktrees_dir {
            config.paths.worktrees_dir = worktrees_dir;
        }
        if let Some(meta_subdir) = paths.meta_subdir {
            config.paths.meta_subdir = meta_subdir;
        }
    }
    if let Some(naming) = partial.naming {
        if let Some(branch_template) = naming.branch_template {
            config.naming.branch_template = branch_template;
        }
    }
    if let Some(remove) = partial.remove {
        if let Some(default_target_branch) = remove.default_target_branch {
            config.remove.default_target_branch = default_target_branch;
        }
        if let Some(delete_branch_by_default) = remove.delete_branch_by_default {
            config.remove.delete_branch_by_default = delete_branch_by_default;
        }
        if let Some(delete_remote_by_default) = remove.delete_remote_by_default {
            config.remove.delete_remote_by_default = delete_remote_by_default;
        }
        if let Some(require_clean_worktree) = remove.require_clean_worktree {
            config.remove.require_clean_worktree = require_clean_worktree;
        }
    }
    if let Some(copy_presets) = partial.copy_presets {
        config.copy_presets = copy_presets;
    }
}

pub(crate) fn apply_env_overrides(config: &mut Config) {
    if let Ok(val) = env::var("WT_PATHS_WORKTREES_DIR") {
        config.paths.worktrees_dir = val;
    }
    if let Ok(val) = env::var("WT_PATHS_META_SUBDIR") {
        config.paths.meta_subdir = val;
    }
    if let Ok(val) = env::var("WT_NAMING_BRANCH_TEMPLATE") {
        config.naming.branch_template = val;
    }
    if let Ok(val) = env::var("WT_REMOVE_DEFAULT_TARGET_BRANCH") {
        config.remove.default_target_branch = val;
    }
    if let Ok(val) = env::var("WT_REMOVE_DELETE_BRANCH_BY_DEFAULT") {
        if let Ok(parsed) = parse_bool(&val) {
            config.remove.delete_branch_by_default = parsed;
        }
    }
    if let Ok(val) = env::var("WT_REMOVE_DELETE_REMOTE_BY_DEFAULT") {
        if let Ok(parsed) = parse_bool(&val) {
            config.remove.delete_remote_by_default = parsed;
        }
    }
    if let Ok(val) = env::var("WT_REMOVE_REQUIRE_CLEAN_WORKTREE") {
        if let Ok(parsed) = parse_bool(&val) {
            config.remove.require_clean_worktree = parsed;
        }
    }
}

pub(crate) fn apply_cli_overrides(config: &mut Config, cli: &crate::Cli) {
    if let Some(worktrees_dir) = &cli.worktrees_dir {
        config.paths.worktrees_dir = worktrees_dir.clone();
    }
    if let Some(meta_subdir) = &cli.meta_subdir {
        config.paths.meta_subdir = meta_subdir.clone();
    }
}

pub(crate) fn resolve_meta_subdir(cli: &crate::Cli) -> Result<String> {
    if let Some(meta_subdir) = &cli.meta_subdir {
        return Ok(meta_subdir.clone());
    }
    if let Ok(val) = env::var("WT_PATHS_META_SUBDIR") {
        return Ok(val);
    }
    Ok(PathsConfig::default().meta_subdir)
}

fn parse_bool(input: &str) -> Result<bool> {
    match input.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => bail!("invalid bool: {input}"),
    }
}
