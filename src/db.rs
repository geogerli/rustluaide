use std::{path::Path, sync::Arc};

use anyhow::{Context, Result};
use redb::{Database, TableDefinition};
use serde::{Serialize, de::DeserializeOwned};

const KV: TableDefinition<&str, &[u8]> = TableDefinition::new("kv");

/// Small JSON/binary key-value store on top of redb. Used for settings,
/// breakpoints and the built-in (git-less) version control snapshots.
#[derive(Clone)]
pub struct Db {
    inner: Arc<Database>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating data dir {}", parent.display()))?;
        }
        let db = Database::create(path)
            .with_context(|| format!("opening database {}", path.display()))?;
        // Make sure the table exists so read transactions don't fail on a fresh db.
        let write = db.begin_write()?;
        {
            write.open_table(KV)?;
        }
        write.commit()?;
        Ok(Self {
            inner: Arc::new(db),
        })
    }

    pub fn get_bytes(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let read = self.inner.begin_read()?;
        let table = read.open_table(KV)?;
        Ok(table.get(key)?.map(|v| v.value().to_vec()))
    }

    pub fn set_bytes(&self, key: &str, value: &[u8]) -> Result<()> {
        let write = self.inner.begin_write()?;
        {
            let mut table = write.open_table(KV)?;
            table.insert(key, value)?;
        }
        write.commit()?;
        Ok(())
    }

    pub fn get_json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        match self.get_bytes(key)? {
            Some(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            None => Ok(None),
        }
    }

    pub fn set_json<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> Result<()> {
        let bytes = serde_json::to_vec(value)?;
        self.set_bytes(key, &bytes)
    }

}
