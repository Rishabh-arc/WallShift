use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

use crate::state::lock;

/// One image row in the cached library. Mirrors `scanner::ImageEntry` without
/// depending on it, so the store can be built before the scanner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredImage {
    pub image_id: u64,
    pub path: String,
    pub folder: String,
    pub size: u64,
    pub modified: u64,
    pub format: String,
}

/// The cached result of the last scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredLibrary {
    pub root: String,
    pub scanned_at: i64,
    pub images: Vec<StoredImage>,
    pub folders: Vec<String>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS shuffle_bags(key TEXT PRIMARY KEY, ids TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS library_images(image_id INTEGER PRIMARY KEY, path TEXT NOT NULL, folder TEXT NOT NULL, size INTEGER NOT NULL, modified INTEGER NOT NULL, format TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS library_folders(folder TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS library_meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS history(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  image_id INTEGER NOT NULL,
  path TEXT NOT NULL,
  folder TEXT NOT NULL,
  mode TEXT NOT NULL,
  strategy TEXT NOT NULL,
  applied_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS history_applied_at ON history(applied_at DESC);
";

/// One history row. Paths and ids only; no image data is stored.
#[derive(Debug, Clone)]
pub struct HistoryRow {
    pub id: i64,
    pub image_id: u64,
    pub path: String,
    pub folder: String,
    pub mode: String,
    pub strategy: String,
    pub applied_at: i64,
}

/// SQLite store for small key/value state, shuffle bags, and the library cache.
/// One connection behind a mutex: every call is short and local.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Db, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("could not create database folder: {e}"))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("could not open database {}: {e}", path.display()))?;
        let db = Db {
            conn: Mutex::new(conn),
        };
        {
            let conn = lock(&db.conn);
            conn.execute_batch(SCHEMA)
                .map_err(|e| format!("could not create database schema: {e}"))?;
            conn.pragma_update(None, "user_version", 1)
                .map_err(|e| format!("could not set database version: {e}"))?;
        }
        Ok(db)
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        let conn = lock(&self.conn);
        conn.query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = lock(&self.conn);
        conn.execute(
            "INSERT INTO meta(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map(|_| ())
        .map_err(|e| format!("could not write meta {key}: {e}"))
    }

    pub fn delete_meta(&self, key: &str) -> Result<(), String> {
        let conn = lock(&self.conn);
        conn.execute("DELETE FROM meta WHERE key = ?1", params![key])
            .map(|_| ())
            .map_err(|e| format!("could not delete meta {key}: {e}"))
    }

    pub fn load_bag(&self, key: &str) -> Vec<u64> {
        let conn = lock(&self.conn);
        let raw: Option<String> = conn
            .query_row(
                "SELECT ids FROM shuffle_bags WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();
        raw.and_then(|text| serde_json::from_str::<Vec<u64>>(&text).ok())
            .unwrap_or_default()
    }

    pub fn save_bag(&self, key: &str, ids: &[u64]) -> Result<(), String> {
        let text = serde_json::to_string(ids).map_err(|e| e.to_string())?;
        let conn = lock(&self.conn);
        conn.execute(
            "INSERT INTO shuffle_bags(key, ids) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET ids = excluded.ids",
            params![key, text],
        )
        .map(|_| ())
        .map_err(|e| format!("could not save bag {key}: {e}"))
    }

    pub fn clear_bags(&self) -> Result<(), String> {
        let conn = lock(&self.conn);
        conn.execute("DELETE FROM shuffle_bags", [])
            .map(|_| ())
            .map_err(|e| format!("could not clear bags: {e}"))
    }

    pub fn replace_library(&self, lib: &StoredLibrary) -> Result<(), String> {
        let mut conn = lock(&self.conn);
        let tx = conn
            .transaction()
            .map_err(|e| format!("could not start library transaction: {e}"))?;
        tx.execute("DELETE FROM library_images", [])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM library_folders", [])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM library_meta", [])
            .map_err(|e| e.to_string())?;
        {
            let mut insert_image = tx
                .prepare("INSERT INTO library_images(image_id, path, folder, size, modified, format) VALUES(?1, ?2, ?3, ?4, ?5, ?6)")
                .map_err(|e| e.to_string())?;
            for img in &lib.images {
                insert_image
                    .execute(params![
                        img.image_id as i64,
                        img.path,
                        img.folder,
                        img.size as i64,
                        img.modified as i64,
                        img.format
                    ])
                    .map_err(|e| e.to_string())?;
            }
            let mut insert_folder = tx
                .prepare("INSERT OR IGNORE INTO library_folders(folder) VALUES(?1)")
                .map_err(|e| e.to_string())?;
            for folder in &lib.folders {
                insert_folder
                    .execute(params![folder])
                    .map_err(|e| e.to_string())?;
            }
            tx.execute(
                "INSERT INTO library_meta(key, value) VALUES('root', ?1), ('scanned_at', ?2)",
                params![lib.root, lib.scanned_at.to_string()],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn load_library(&self) -> Option<StoredLibrary> {
        let conn = lock(&self.conn);
        let root: Option<String> = conn
            .query_row(
                "SELECT value FROM library_meta WHERE key = 'root'",
                [],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();
        let root = root?;
        let scanned_at: i64 = conn
            .query_row(
                "SELECT value FROM library_meta WHERE key = 'scanned_at'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);

        let images = conn
            .prepare("SELECT image_id, path, folder, size, modified, format FROM library_images ORDER BY path")
            .ok()
            .and_then(|mut stmt| {
                stmt.query_map([], |row| {
                    Ok(StoredImage {
                        image_id: row.get::<_, i64>(0)? as u64,
                        path: row.get(1)?,
                        folder: row.get(2)?,
                        size: row.get::<_, i64>(3)? as u64,
                        modified: row.get::<_, i64>(4)? as u64,
                        format: row.get(5)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
            })
            .unwrap_or_default();

        let folders = conn
            .prepare("SELECT folder FROM library_folders ORDER BY folder")
            .ok()
            .and_then(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(0))
                    .ok()
                    .map(|rows| rows.flatten().collect())
            })
            .unwrap_or_default();

        Some(StoredLibrary {
            root,
            scanned_at,
            images,
            folders,
        })
    }

    pub fn latest_history_image_id(&self) -> Option<u64> {
        let conn = lock(&self.conn);
        conn.query_row(
            "SELECT image_id FROM history ORDER BY applied_at DESC, id DESC LIMIT 1",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .ok()
        .flatten()
        .map(|id| id as u64)
    }

    pub fn insert_history(
        &self,
        image_id: u64,
        path: &str,
        folder: &str,
        mode: &str,
        strategy: &str,
        applied_at: i64,
    ) -> Result<i64, String> {
        let conn = lock(&self.conn);
        conn.execute(
            "INSERT INTO history(image_id, path, folder, mode, strategy, applied_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
            params![image_id as i64, path, folder, mode, strategy, applied_at],
        )
        .map_err(|e| format!("could not record history: {e}"))?;
        Ok(conn.last_insert_rowid())
    }

    fn history_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryRow> {
        Ok(HistoryRow {
            id: row.get(0)?,
            image_id: row.get::<_, i64>(1)? as u64,
            path: row.get(2)?,
            folder: row.get(3)?,
            mode: row.get(4)?,
            strategy: row.get(5)?,
            applied_at: row.get(6)?,
        })
    }

    pub fn history_rows(&self, limit: usize, offset: usize) -> Vec<HistoryRow> {
        let conn = lock(&self.conn);
        conn.prepare("SELECT id, image_id, path, folder, mode, strategy, applied_at FROM history ORDER BY applied_at DESC, id DESC LIMIT ?1 OFFSET ?2")
            .ok()
            .and_then(|mut stmt| {
                stmt.query_map(params![limit as i64, offset as i64], Self::history_from_row)
                    .ok()
                    .map(|rows| rows.flatten().collect())
            })
            .unwrap_or_default()
    }

    pub fn history_row(&self, id: i64) -> Option<HistoryRow> {
        let conn = lock(&self.conn);
        conn.query_row(
            "SELECT id, image_id, path, folder, mode, strategy, applied_at FROM history WHERE id = ?1",
            params![id],
            Self::history_from_row,
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn clear_history(&self) -> Result<(), String> {
        let conn = lock(&self.conn);
        conn.execute("DELETE FROM history", [])
            .map(|_| ())
            .map_err(|e| format!("could not clear history: {e}"))
    }

    #[allow(dead_code)]
    pub fn latest_history_id(&self) -> Option<i64> {
        let conn = lock(&self.conn);
        conn.query_row("SELECT MAX(id) FROM history", [], |row| row.get::<_, Option<i64>>(0))
            .ok()
            .flatten()
    }

    pub fn last_history_applied_at(&self) -> Option<i64> {
        let conn = lock(&self.conn);
        conn.query_row("SELECT MAX(applied_at) FROM history", [], |row| {
            row.get::<_, Option<i64>>(0)
        })
        .ok()
        .flatten()
    }

    pub fn recent_history(&self) -> Vec<(u64, i64)> {
        let conn = lock(&self.conn);
        conn.prepare("SELECT image_id, MAX(applied_at) FROM history GROUP BY image_id")
            .ok()
            .and_then(|mut stmt| {
                stmt.query_map([], |row| {
                    Ok((row.get::<_, i64>(0)? as u64, row.get::<_, i64>(1)?))
                })
                .ok()
                .map(|rows| rows.flatten().collect())
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_db_path(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "wallshift-test-{}-{name}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn meta_values_survive_reopen() {
        let path = temp_db_path("meta");
        {
            let db = Db::open(&path).unwrap();
            db.set_meta("current_image_id", "42").unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.get_meta("current_image_id").as_deref(), Some("42"));
        assert_eq!(db.get_meta("missing"), None);
    }

    #[test]
    fn bags_round_trip_and_clear() {
        let path = temp_db_path("bags");
        let db = Db::open(&path).unwrap();
        db.save_bag("bag:Global", &[3, 1, 2]).unwrap();
        db.save_bag("bag:Hierarchical", &[9, 8]).unwrap();
        assert_eq!(db.load_bag("bag:Global"), vec![3, 1, 2]);
        assert_eq!(db.load_bag("bag:Hierarchical"), vec![9, 8]);
        db.clear_bags().unwrap();
        assert!(db.load_bag("bag:Global").is_empty());
        assert!(db.load_bag("bag:Hierarchical").is_empty());
    }

    #[test]
    fn replace_library_overwrites_previous_rows() {
        let path = temp_db_path("library");
        let db = Db::open(&path).unwrap();
        let first = StoredLibrary {
            root: "D:/Pics".into(),
            scanned_at: 100,
            images: vec![
                StoredImage { image_id: 1, path: "D:/Pics/a.jpg".into(), folder: String::new(), size: 10, modified: 5, format: "jpg".into() },
                StoredImage { image_id: 2, path: "D:/Pics/x/b.png".into(), folder: "x".into(), size: 20, modified: 6, format: "png".into() },
            ],
            folders: vec!["x".into()],
        };
        db.replace_library(&first).unwrap();
        let lib = db.load_library().unwrap();
        assert_eq!(lib.images.len(), 2);
        assert_eq!(lib.folders, vec!["x".to_string()]);

        let second = StoredLibrary {
            root: "D:/Pics".into(),
            scanned_at: 200,
            images: vec![
                StoredImage { image_id: 3, path: "D:/Pics/c.webp".into(), folder: "y".into(), size: 30, modified: 7, format: "webp".into() },
            ],
            folders: vec!["y".into()],
        };
        db.replace_library(&second).unwrap();
        let lib = db.load_library().unwrap();
        assert_eq!(lib.images.len(), 1);
        assert_eq!(lib.images[0].image_id, 3);
        assert_eq!(lib.folders, vec!["y".to_string()]);
        assert_eq!(lib.root, "D:/Pics");
        assert_eq!(lib.scanned_at, 200);
    }
}
