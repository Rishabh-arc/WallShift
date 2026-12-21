//! Persistent wallpaper history.
//!
//! History rows store the path and metadata only, never copies of images, so
//! the user's wallpapers are untouched. A missing file is flagged on read.

use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

use crate::db::{Db, HistoryRow};
use crate::settings::{FolderStrategy, RotationMode};
use crate::state::CurrentWallpaper;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct HistoryEntry {
    pub id: i64,
    #[serde(with = "crate::ids::single")]
    pub image_id: u64,
    pub path: String,
    pub file_name: String,
    pub folder: String,
    pub mode: RotationMode,
    pub strategy: Option<FolderStrategy>,
    pub applied_at: i64,
    pub missing: bool,
}

pub(crate) fn mode_text(mode: RotationMode) -> &'static str {
    match mode {
        RotationMode::Random => "Random",
        RotationMode::Sequential => "Sequential",
    }
}

pub(crate) fn parse_mode(text: &str) -> RotationMode {
    match text {
        "Sequential" => RotationMode::Sequential,
        _ => RotationMode::Random,
    }
}

pub(crate) fn strategy_text(strategy: Option<FolderStrategy>) -> String {
    match strategy {
        Some(FolderStrategy::AnyFolder) => "AnyFolder".to_string(),
        Some(FolderStrategy::LeafOnly) => "LeafOnly".to_string(),
        Some(FolderStrategy::TopLevelFirst) => "TopLevelFirst".to_string(),
        None => String::new(),
    }
}

pub(crate) fn parse_strategy(text: &str) -> Option<FolderStrategy> {
    match text {
        "AnyFolder" => Some(FolderStrategy::AnyFolder),
        "LeafOnly" => Some(FolderStrategy::LeafOnly),
        "TopLevelFirst" => Some(FolderStrategy::TopLevelFirst),
        _ => None,
    }
}

fn from_row(row: HistoryRow) -> HistoryEntry {
    let file_name = Path::new(&row.path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| row.path.clone());
    HistoryEntry {
        id: row.id,
        image_id: row.image_id,
        missing: !Path::new(&row.path).exists(),
        path: row.path,
        file_name,
        folder: row.folder,
        mode: parse_mode(&row.mode),
        strategy: parse_strategy(&row.strategy),
        applied_at: row.applied_at,
    }
}

/// Record an applied wallpaper. Consecutive duplicates are skipped so manual
/// re-applies of the same image do not flood the list.
pub fn record(db: &Db, current: &CurrentWallpaper) -> Result<(), String> {
    if db.latest_history_image_id() == Some(current.image_id) {
        return Ok(());
    }
    db.insert_history(
        current.image_id,
        &current.path,
        &current.folder,
        mode_text(current.mode),
        &strategy_text(current.strategy),
        current.applied_at,
    )
    .map(|_| ())
}

/// Newest first, with pagination.
pub fn list(db: &Db, limit: usize, offset: usize) -> Vec<HistoryEntry> {
    db.history_rows(limit, offset)
        .into_iter()
        .map(from_row)
        .collect()
}

pub fn find(db: &Db, id: i64) -> Option<HistoryEntry> {
    db.history_row(id).map(from_row)
}

pub fn clear(db: &Db) -> Result<(), String> {
    db.clear_history()
}

#[allow(dead_code)]
pub fn latest_id(db: &Db) -> Option<i64> {
    db.latest_history_id()
}

pub fn last_applied_at(db: &Db) -> Option<i64> {
    db.last_history_applied_at()
}

/// image_id -> newest applied_at.
pub fn recent_used(db: &Db) -> HashMap<u64, i64> {
    db.recent_history().into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{FolderStrategy, RotationMode};

    fn temp_db(name: &str) -> Db {
        let path = std::env::temp_dir().join(format!(
            "wallshift-hist-{}-{name}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        Db::open(&path).unwrap()
    }

    fn current(image_id: u64, path: &str, applied_at: i64) -> CurrentWallpaper {
        CurrentWallpaper {
            image_id,
            path: path.to_string(),
            file_name: "f.jpg".into(),
            folder: "F".into(),
            applied_at,
            mode: RotationMode::Random,
            strategy: Some(FolderStrategy::AnyFolder),
        }
    }

    #[test]
    fn records_newest_first_and_survives_reopen() {
        let db_path = std::env::temp_dir().join(format!(
            "wallshift-hist-{}-reopen.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&db_path);
        {
            let db = Db::open(&db_path).unwrap();
            record(&db, &current(1, "C:/nope/a.jpg", 100)).unwrap();
            record(&db, &current(2, "C:/nope/b.jpg", 200)).unwrap();
            record(&db, &current(3, "C:/nope/c.jpg", 300)).unwrap();
        }
        let db = Db::open(&db_path).unwrap();
        let rows = list(&db, 10, 0);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].applied_at, 300);
        assert_eq!(rows[1].applied_at, 200);
        assert_eq!(rows[2].applied_at, 100);
        assert_eq!(rows[0].mode, RotationMode::Random);
    }

    #[test]
    fn consecutive_duplicate_is_not_recorded_twice() {
        let db = temp_db("dup");
        record(&db, &current(1, "C:/nope/a.jpg", 100)).unwrap();
        record(&db, &current(1, "C:/nope/a.jpg", 200)).unwrap();
        assert_eq!(list(&db, 10, 0).len(), 1);
    }

    #[test]
    fn list_paginates() {
        let db = temp_db("page");
        for i in 1..=5 {
            record(&db, &current(i, &format!("C:/nope/{i}.jpg"), i as i64 * 100)).unwrap();
        }
        let page = list(&db, 2, 2);
        assert_eq!(page.len(), 2);
        assert_eq!(page[0].applied_at, 300);
        assert_eq!(page[1].applied_at, 200);
    }

    #[test]
    fn cleared_history_is_empty_and_bags_are_kept() {
        let db = temp_db("clear");
        record(&db, &current(1, "C:/nope/a.jpg", 100)).unwrap();
        db.save_bag("bag:Global", &[1, 2, 3]).unwrap();
        clear(&db).unwrap();
        assert!(list(&db, 10, 0).is_empty());
        assert_eq!(db.load_bag("bag:Global"), vec![1, 2, 3]);
    }

    #[test]
    fn missing_file_is_flagged() {
        let db = temp_db("missing");
        let dir = std::env::temp_dir().join(format!("wallshift-hist-{}-file", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("gone.jpg");
        std::fs::write(&file, b"x").unwrap();
        record(&db, &current(1, file.to_str().unwrap(), 100)).unwrap();
        assert!(!list(&db, 10, 0)[0].missing);
        std::fs::remove_file(&file).unwrap();
        assert!(list(&db, 10, 0)[0].missing);
    }

    #[test]
    fn last_applied_at_returns_newest_timestamp() {
        let db = temp_db("last");
        record(&db, &current(1, "C:/nope/a.jpg", 100)).unwrap();
        record(&db, &current(2, "C:/nope/b.jpg", 200)).unwrap();
        record(&db, &current(3, "C:/nope/c.jpg", 300)).unwrap();
        assert_eq!(last_applied_at(&db), Some(300));
    }
}
