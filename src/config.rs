use std::{
    net::SocketAddr,
    path::PathBuf,
};

use anyhow::{Context, Result};
use serde::Deserialize;
use toml::Value;

#[derive(Debug, Clone, Deserialize)]
pub struct FileConfig {
    pub server: ServerSection,
    pub workspace: WorkspaceSection,
    pub interpreters: InterpretersSection,
    pub terminal: TerminalSection,
    pub debug: DebugSection,
    pub vcs: VcsSection,
    pub ui: UiSection,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerSection {
    pub addr: String,
    pub static_dir: String,
    pub data_dir: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspaceSection {
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InterpretersSection {
    pub lua: String,
    pub luajit: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TerminalSection {
    pub shell: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DebugSection {
    pub mode: String,
    pub stop_on_entry: bool,
    pub count_hook: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VcsSection {
    pub backend: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UiSection {
    pub theme: String,
    pub font_size: u32,
    pub tab_size: u32,
}

/// Runtime configuration. Values are layered: compiled-in TOML defaults,
/// external TOML file, environment variables, then IDE settings (redb).
#[derive(Debug, Clone)]
pub struct Config {
    pub addr: SocketAddr,
    pub default_workspace: PathBuf,
    pub static_dir: PathBuf,
    pub data_dir: PathBuf,
    pub lua_bin: String,
    pub luajit_bin: String,
    pub shell: String,
    pub debug_mode: String,
    pub stop_on_entry: bool,
    pub count_hook: u32,
    pub vcs_backend: String,
    pub ui_theme: String,
    pub ui_font_size: u32,
    pub ui_tab_size: u32,
    pub embed_frontend: bool,
    pub config_path: Option<PathBuf>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let defaults: Value = toml::from_str(include_str!("../luaide.toml"))
            .context("parsing embedded luaide.toml defaults")?;

        let (merged, config_path) = match find_config_path()? {
            Some(path) => {
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading config {}", path.display()))?;
                let user: Value = toml::from_str(&text)
                    .with_context(|| format!("parsing config {}", path.display()))?;
                let mut base = defaults;
                merge_toml(&mut base, &user);
                (base, Some(path))
            }
            None => (defaults, None),
        };

        let file: FileConfig = merged
            .try_into()
            .context("validating merged luaide.toml")?;
        let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());

        let addr = env("LUAIDE_ADDR")
            .unwrap_or(file.server.addr)
            .parse()
            .context("invalid server.addr / LUAIDE_ADDR")?;

        let static_dir = env("LUAIDE_STATIC")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if file.server.static_dir.is_empty() {
                    PathBuf::from("frontend/dist")
                } else {
                    PathBuf::from(file.server.static_dir)
                }
            });

        let data_dir = env("LUAIDE_DATA").map(PathBuf::from).unwrap_or_else(|| {
            if file.server.data_dir.is_empty() {
                dirs::data_dir()
                    .map(|d| d.join("rustluaide"))
                    .unwrap_or_else(|| PathBuf::from("./data"))
            } else {
                PathBuf::from(file.server.data_dir)
            }
        });

        let default_workspace = env("LUAIDE_WORKSPACE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if file.workspace.path.is_empty() {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                } else {
                    PathBuf::from(file.workspace.path)
                }
            });
        let default_workspace = default_workspace
            .canonicalize()
            .unwrap_or(default_workspace);

        let shell = env("LUAIDE_SHELL").unwrap_or_else(|| {
            if file.terminal.shell.is_empty() {
                std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
            } else {
                file.terminal.shell
            }
        });

        let count_hook = env("LUAIDE_COUNT")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(file.debug.count_hook)
            .max(1000);

        let vcs_backend = env("LUAIDE_VCS_BACKEND")
            .unwrap_or(file.vcs.backend)
            .to_ascii_lowercase();

        Ok(Self {
            addr,
            default_workspace,
            static_dir,
            data_dir,
            lua_bin: env("LUAIDE_LUA").unwrap_or(file.interpreters.lua),
            luajit_bin: env("LUAIDE_LUAJIT").unwrap_or(file.interpreters.luajit),
            shell,
            debug_mode: file.debug.mode.to_ascii_lowercase(),
            stop_on_entry: file.debug.stop_on_entry,
            count_hook,
            vcs_backend,
            ui_theme: file.ui.theme,
            ui_font_size: file.ui.font_size,
            ui_tab_size: file.ui.tab_size,
            embed_frontend: cfg!(feature = "embed-frontend"),
            config_path,
        })
    }

    pub fn agent_path(&self) -> PathBuf {
        self.data_dir.join("agent.lua")
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("luaide.redb")
    }

    pub fn config_source(&self) -> String {
        self.config_path
            .as_ref()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_else(|| "built-in luaide.toml".into())
    }
}

fn merge_toml(base: &mut Value, overlay: &Value) {
    if let (Some(base_table), Some(overlay_table)) = (base.as_table_mut(), overlay.as_table()) {
        for (key, value) in overlay_table {
            match base_table.get_mut(key) {
                Some(existing) => merge_toml(existing, value),
                None => {
                    base_table.insert(key.clone(), value.clone());
                }
            }
        }
    } else {
        *base = overlay.clone();
    }
}

fn find_config_path() -> Result<Option<PathBuf>> {
    if let Some(explicit) = std::env::var("LUAIDE_CONFIG")
        .ok()
        .filter(|value| !value.trim().is_empty())
    {
        let path = PathBuf::from(explicit);
        if !path.is_file() {
            anyhow::bail!("LUAIDE_CONFIG points to a missing file: {}", path.display());
        }
        return Ok(Some(path.canonicalize().unwrap_or(path)));
    }

    let mut candidates = vec![PathBuf::from("luaide.toml")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("luaide.toml"));
        }
    }
    if let Some(dir) = dirs::config_dir() {
        candidates.push(dir.join("rustluaide").join("luaide.toml"));
    }
    for path in candidates {
        if path.is_file() {
            return Ok(Some(path.canonicalize().unwrap_or(path)));
        }
    }
    Ok(None)
}
