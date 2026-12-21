//! App data directories. Every file WallShift writes lives under one folder
//! (`%LOCALAPPDATA%\WallShift`) so nothing is scattered and removal is clean.

use std::path::PathBuf;
use std::sync::OnceLock;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// `%LOCALAPPDATA%\WallShift`, with the temp folder as a fallback.
pub fn data_dir() -> PathBuf {
    DATA_DIR
        .get_or_init(|| {
            let base = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            base.join("WallShift")
        })
        .clone()
}

pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

pub fn thumbs_dir() -> PathBuf {
    data_dir().join("thumbs")
}

pub fn convert_cache_dir() -> PathBuf {
    data_dir().join("convert-cache")
}

pub fn svg_cache_dir() -> PathBuf {
    data_dir().join("svg-cache")
}

pub fn db_path() -> PathBuf {
    data_dir().join("wallshift.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_live_under_one_data_folder() {
        let data = data_dir();
        assert_eq!(logs_dir(), data.join("logs"));
        assert_eq!(thumbs_dir(), data.join("thumbs"));
        assert_eq!(convert_cache_dir(), data.join("convert-cache"));
        assert_eq!(svg_cache_dir(), data.join("svg-cache"));
        assert_eq!(db_path(), data.join("wallshift.db"));
    }
}
