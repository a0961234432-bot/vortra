use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use thiserror::Error;
use vortra_core::contract::SmokeWingResponse;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct VortraStore {
    data_dir: PathBuf,
    conn: Mutex<Connection>,
}

impl VortraStore {
    pub fn open(data_dir: &Path) -> Result<Self, StoreError> {
        let db_dir = data_dir.join("db");
        let cas_dir = data_dir.join("cas");
        std::fs::create_dir_all(&db_dir)?;
        std::fs::create_dir_all(&cas_dir)?;

        let db_path = db_dir.join("vortra.sqlite");
        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS smoke_runs (
                revision_id INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                step_sha256 TEXT NOT NULL,
                watertight INTEGER NOT NULL,
                has_b_spline_surface INTEGER NOT NULL,
                area_m2 REAL NOT NULL,
                volume_m3 REAL NOT NULL,
                worker_wall_ms REAL NOT NULL,
                response_json TEXT NOT NULL
            );",
        )?;

        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            conn: Mutex::new(conn),
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Store raw bytes in the content-addressed store under SHA-256 and return hex digest.
    pub fn put_cas_bytes(&self, bytes: &[u8], ext: &str) -> Result<String, StoreError> {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let digest = format!("{:x}", hasher.finalize());
        let prefix = &digest[0..2];
        let dir = self.data_dir.join("cas").join(prefix);
        std::fs::create_dir_all(&dir)?;
        let target = dir.join(format!("{digest}.{ext}"));
        if !target.exists() {
            std::fs::write(target, bytes)?;
        }
        Ok(digest)
    }

    pub fn next_revision_and_record(&self, resp: &mut SmokeWingResponse) -> Result<(), StoreError> {
        let conn = self.conn.lock().expect("sqlite mutex poisoned");
        let placeholder_json = "{}";
        conn.execute(
            "INSERT INTO smoke_runs (
                step_sha256, watertight, has_b_spline_surface,
                area_m2, volume_m3, worker_wall_ms, response_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                resp.step_sha256,
                if resp.mesh_invariants.watertight { 1 } else { 0 },
                if resp.has_b_spline_surface { 1 } else { 0 },
                resp.area_m2,
                resp.volume_m3,
                resp.worker_wall_ms,
                placeholder_json,
            ],
        )?;
        let rev_id = conn.last_insert_rowid() as u64;
        resp.revision_id = rev_id;
        let final_json = serde_json::to_string(resp)?;
        conn.execute(
            "UPDATE smoke_runs SET response_json = ?1 WHERE revision_id = ?2",
            params![final_json, rev_id as i64],
        )?;
        Ok(())
    }
}
