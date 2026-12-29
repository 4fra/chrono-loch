pub mod models;
pub mod queries;
pub mod run_queries;
pub mod schema;
pub mod v2_models;
pub mod v2_queries;
pub mod v3_models;
pub mod v3_queries;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, Result};

pub struct Database {
    pub(crate) conn: Mutex<Connection>,
}

impl Database {
    pub fn default_path() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("chrono-loch")
            .join("chrono_loch.db")
    }

    pub fn open_default() -> Result<Self> {
        let path = Self::default_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        schema::migrate(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        schema::migrate(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("database mutex poisoned")
    }
}
