//! Local SQLite storage: settings, profiles, recovery snapshots, plugin state.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

use crate::Result;

pub struct Store {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    data TEXT NOT NULL,
    builtin INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS recovery (
    device_key TEXT PRIMARY KEY,
    data TEXT NOT NULL,
    captured_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS plugins (
    id TEXT PRIMARY KEY,
    enabled INTEGER NOT NULL,
    config TEXT NOT NULL DEFAULT '{}'
);
PRAGMA user_version = 1;
"#;

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T> {
        let c = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        Ok(f(&c)?)
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let raw: Option<String> =
            self.with(|c| c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional())?;
        Ok(match raw {
            Some(s) => serde_json::from_str(&s).ok(),
            None => None,
        })
    }

    pub fn set<T: Serialize>(&self, key: &str, v: &T) -> Result<()> {
        let s = serde_json::to_string(v)?;
        self.with(|c| c.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, s]))?;
        Ok(())
    }

    // ---- profiles ---------------------------------------------------------

    pub fn profiles_raw(&self) -> Result<Vec<String>> {
        self.with(|c| {
            let mut st = c.prepare("SELECT data FROM profiles ORDER BY builtin DESC, name COLLATE NOCASE")?;
            let rows = st.query_map([], |r| r.get::<_, String>(0))?;
            rows.collect()
        })
    }

    pub fn profile_count(&self) -> Result<i64> {
        self.with(|c| c.query_row("SELECT COUNT(*) FROM profiles", [], |r| r.get(0)))
    }

    pub fn upsert_profile(&self, id: &str, name: &str, data: &str, builtin: bool, created: &str, updated: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO profiles(id,name,data,builtin,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, data=excluded.data, updated_at=excluded.updated_at",
                params![id, name, data, builtin as i32, created, updated],
            )
        })?;
        Ok(())
    }

    pub fn delete_profile(&self, id: &str) -> Result<bool> {
        Ok(self.with(|c| c.execute("DELETE FROM profiles WHERE id=?1", [id]))? > 0)
    }

    // ---- recovery -----------------------------------------------------------

    pub fn recovery_exists(&self, key: &str) -> Result<bool> {
        self.with(|c| c.query_row("SELECT 1 FROM recovery WHERE device_key=?1", [key], |_| Ok(())).optional())
            .map(|o| o.is_some())
    }

    pub fn save_recovery(&self, key: &str, data: &str, at: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO recovery(device_key,data,captured_at) VALUES(?1,?2,?3)
                 ON CONFLICT(device_key) DO UPDATE SET data=excluded.data, captured_at=excluded.captured_at",
                params![key, data, at],
            )
        })?;
        Ok(())
    }

    pub fn recovery(&self) -> Result<Vec<(String, String, String)>> {
        self.with(|c| {
            let mut st = c.prepare("SELECT device_key,data,captured_at FROM recovery")?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect()
        })
    }

    // ---- plugins ------------------------------------------------------------

    pub fn plugin_states(&self) -> Result<Vec<(String, bool, String)>> {
        self.with(|c| {
            let mut st = c.prepare("SELECT id,enabled,config FROM plugins")?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get::<_, i32>(1)? != 0, r.get(2)?)))?;
            rows.collect()
        })
    }

    pub fn set_plugin_state(&self, id: &str, enabled: bool, config: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO plugins(id,enabled,config) VALUES(?1,?2,?3)
                 ON CONFLICT(id) DO UPDATE SET enabled=excluded.enabled, config=excluded.config",
                params![id, enabled as i32, config],
            )
        })?;
        Ok(())
    }

    pub fn remove_plugin_state(&self, id: &str) -> Result<()> {
        self.with(|c| c.execute("DELETE FROM plugins WHERE id=?1", [id]))?;
        Ok(())
    }
}
