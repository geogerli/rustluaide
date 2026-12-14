use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::Result;
use parking_lot::RwLock;

use crate::{
    config::Config,
    db::Db,
    debug::DebugManager,
    intel::IntelService,
};

pub struct AppState {
    pub config: Config,
    pub db: Db,
    pub debug: Arc<DebugManager>,
    pub intel: IntelService,
    workspace: RwLock<PathBuf>,
}

impl AppState {
    pub fn new(config: Config, db: Db) -> Result<Arc<Self>> {
        let stored: Option<String> = db.get_json("settings.workspace")?;
        let mut workspace = stored
            .map(PathBuf::from)
            .unwrap_or_else(|| config.default_workspace.clone());
        if !workspace.is_dir() {
            workspace = config.default_workspace.clone();
        }
        let workspace = workspace
            .canonicalize()
            .unwrap_or_else(|_| workspace.to_path_buf());

        Ok(Arc::new(Self {
            config,
            db,
            debug: Arc::new(DebugManager::new()),
            intel: IntelService::new(),
            workspace: RwLock::new(workspace),
        }))
    }

    pub fn workspace(&self) -> PathBuf {
        self.workspace.read().clone()
    }

    pub fn set_workspace(&self, path: &Path) -> Result<PathBuf> {
        let canonical = path.canonicalize()?;
        if !canonical.is_dir() {
            anyhow::bail!("not a directory: {}", path.display());
        }
        *self.workspace.write() = canonical.clone();
        self.db
            .set_json("settings.workspace", &canonical.to_string_lossy().to_string())?;
        self.intel.invalidate();
        Ok(canonical)
    }


    pub fn get_string(&self, key: &str) -> Option<String> {
        self.db
            .get_json::<String>(key)
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
    }

    pub fn set_string(&self, key: &str, value: &str) -> Result<()> {
        self.db.set_json(key, &value.to_string())
    }
}
