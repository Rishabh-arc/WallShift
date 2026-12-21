use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

use crate::context::Profile;
use crate::logging;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotationMode {
    Random,
    Sequential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RandomMode {
    Global,
    Hierarchical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FolderStrategy {
    AnyFolder,
    LeafOnly,
    TopLevelFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallpaperStyle {
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
    Span,
}

/// A folder excluded from rotation. `folder` is relative to the root folder,
/// uses forward slashes, and `""` is never stored (the root cannot be excluded).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderExclusion {
    pub folder: String,
    #[serde(default)]
    pub recursive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub folder_path: String,
    #[serde(default = "default_interval")]
    pub interval_minutes: u32,
    #[serde(default = "default_true")]
    pub auto_rotate: bool,
    #[serde(default = "default_rotation_mode")]
    pub mode: RotationMode,
    #[serde(default = "default_random_mode")]
    pub random_mode: RandomMode,
    #[serde(default = "default_folder_strategy")]
    pub folder_strategy: FolderStrategy,
    #[serde(default)]
    pub max_folder_depth: Option<u32>,
    #[serde(default = "default_wallpaper_style")]
    pub wallpaper_style: WallpaperStyle,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub pause_on_fullscreen: bool,
    #[serde(default)]
    pub pause_on_battery: bool,
    #[serde(default)]
    pub context_rules_enabled: bool,
    #[serde(default)]
    pub work_folder: Option<PathBuf>,
    #[serde(default)]
    pub personal_folder: Option<PathBuf>,
    #[serde(default = "default_work_days")]
    pub work_days: [bool; 7],
    #[serde(default = "default_work_start")]
    pub work_start_hour: u8,
    #[serde(default = "default_work_end")]
    pub work_end_hour: u8,
    #[serde(default)]
    pub force_mode: Option<Profile>,
    #[serde(default, with = "crate::ids::vec")]
    pub excluded_images: Vec<u64>,
    #[serde(default)]
    pub excluded_folders: Vec<FolderExclusion>,
}

fn default_interval() -> u32 {
    15
}
fn default_theme() -> String {
    "dark".to_string()
}
fn default_true() -> bool {
    true
}
fn default_rotation_mode() -> RotationMode {
    RotationMode::Random
}
fn default_random_mode() -> RandomMode {
    RandomMode::Global
}
fn default_folder_strategy() -> FolderStrategy {
    FolderStrategy::AnyFolder
}
fn default_wallpaper_style() -> WallpaperStyle {
    WallpaperStyle::Fill
}
fn default_work_days() -> [bool; 7] {
    [true, true, true, true, true, false, false]
}
fn default_work_start() -> u8 {
    9
}
fn default_work_end() -> u8 {
    18
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            folder_path: String::new(),
            interval_minutes: default_interval(),
            auto_rotate: true,
            mode: default_rotation_mode(),
            random_mode: default_random_mode(),
            folder_strategy: default_folder_strategy(),
            max_folder_depth: None,
            wallpaper_style: default_wallpaper_style(),
            autostart: false,
            theme: default_theme(),
            pause_on_fullscreen: true,
            pause_on_battery: false,
            context_rules_enabled: false,
            work_folder: None,
            personal_folder: None,
            work_days: default_work_days(),
            work_start_hour: default_work_start(),
            work_end_hour: default_work_end(),
            force_mode: None,
            excluded_images: Vec::new(),
            excluded_folders: Vec::new(),
        }
    }
}

impl AppSettings {
    /// Check the ranges the UI and scheduler depend on.
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=1440).contains(&self.interval_minutes) {
            return Err(format!(
                "interval must be between 1 and 1440 minutes (got {})",
                self.interval_minutes
            ));
        }
        if self.work_start_hour > 23 || self.work_end_hour > 23 {
            return Err("work hours must be between 0 and 23".to_string());
        }
        if let Some(depth) = self.max_folder_depth {
            if depth == 0 || depth > 64 {
                return Err(format!("folder depth must be between 1 and 64 (got {depth})"));
            }
        }
        Ok(())
    }
}

pub fn parse_settings(content: &str) -> Option<AppSettings> {
    serde_json::from_str::<AppSettings>(content).ok()
}

/// Import settings written by upstream ShufflePaper, when present and valid.
pub fn migrate_from_legacy(legacy: Option<String>) -> Option<AppSettings> {
    legacy.and_then(|content| parse_settings(&content))
}

pub fn get_settings_path(app: &AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("settings.json"))
        .unwrap_or_else(|_| PathBuf::from("settings.json"))
}

fn legacy_settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|base| {
        PathBuf::from(base)
            .join("com.shuffle-paper.dev")
            .join("settings.json")
    })
}

pub fn load_settings(app: &AppHandle) -> AppSettings {
    let path = get_settings_path(app);
    if path.exists() {
        match fs::read_to_string(&path) {
            Ok(content) => match parse_settings(&content) {
                Some(settings) => return settings,
                None => {
                    logging::warn(format!(
                        "settings file {} is invalid; using defaults",
                        path.display()
                    ));
                    return AppSettings::default();
                }
            },
            Err(err) => {
                logging::warn(format!(
                    "could not read settings file {}: {err}; using defaults",
                    path.display()
                ));
                return AppSettings::default();
            }
        }
    }

    // First run after the rename: import the old ShufflePaper settings once.
    let legacy = legacy_settings_path().and_then(|p| fs::read_to_string(p).ok());
    if let Some(settings) = migrate_from_legacy(legacy) {
        logging::info("imported settings from previous ShufflePaper installation");
        if let Err(err) = save_settings(app, &settings) {
            logging::warn(format!("could not save imported settings: {err}"));
        }
        return settings;
    }

    AppSettings::default()
}

pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    settings.validate()?;
    let path = get_settings_path(app);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("could not create config folder: {e}"))?;
    }
    let content = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, content).map_err(|e| format!("could not write settings: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_dark_global_and_auto() {
        let s = AppSettings::default();
        assert_eq!(s.theme, "dark");
        assert_eq!(s.random_mode, RandomMode::Global);
        assert!(s.auto_rotate);
        assert_eq!(s.wallpaper_style, WallpaperStyle::Fill);
        assert!(!s.pause_on_battery);
        assert_eq!(s.interval_minutes, 15);
        assert_eq!(s.mode, RotationMode::Random);
        assert_eq!(s.folder_strategy, FolderStrategy::AnyFolder);
        assert!(s.excluded_images.is_empty());
        assert!(s.excluded_folders.is_empty());
    }

    #[test]
    fn parses_upstream_v040_settings_json() {
        let json = r#"{
            "folder_path": "D:/Wallpapers",
            "interval_minutes": 30,
            "mode": "Random",
            "autostart": true,
            "theme": "system",
            "pause_on_fullscreen": false,
            "context_rules_enabled": true,
            "work_folder": "D:/Work",
            "personal_folder": null,
            "work_days": [true, true, true, true, true, false, false],
            "work_start_hour": 9,
            "work_end_hour": 18,
            "force_mode": "Work"
        }"#;
        let s = parse_settings(json).expect("legacy json must parse");
        assert_eq!(s.folder_path, r"D:/Wallpapers");
        assert_eq!(s.mode, RotationMode::Random);
        assert_eq!(s.theme, "system");
        assert_eq!(s.interval_minutes, 30);
        assert!(s.autostart);
        assert!(!s.pause_on_fullscreen);
        assert!(s.context_rules_enabled);
        assert_eq!(s.work_folder, Some(PathBuf::from(r"D:/Work")));
        assert_eq!(s.force_mode, Some(Profile::Work));
        assert!(s.auto_rotate);
        assert_eq!(s.random_mode, RandomMode::Global);
        assert_eq!(s.wallpaper_style, WallpaperStyle::Fill);
    }

    #[test]
    fn validate_rejects_interval_out_of_range() {
        let mut s = AppSettings {
            interval_minutes: 0,
            ..AppSettings::default()
        };
        assert!(s.validate().is_err());
        s.interval_minutes = 1441;
        assert!(s.validate().is_err());
        s.interval_minutes = 1;
        assert!(s.validate().is_ok());
        s.interval_minutes = 1440;
        assert!(s.validate().is_ok());
        s.work_start_hour = 24;
        assert!(s.validate().is_err());
    }

    #[test]
    fn legacy_shufflepaper_settings_are_imported_when_new_file_missing() {
        let old = r#"{"folder_path":"C:/Pics","interval_minutes":5,"mode":"Sequential","autostart":false}"#;
        let imported = migrate_from_legacy(Some(old.to_string())).expect("must import");
        assert_eq!(imported.folder_path, r"C:/Pics");
        assert_eq!(imported.mode, RotationMode::Sequential);
        assert!(migrate_from_legacy(None).is_none());
        assert!(migrate_from_legacy(Some("not json".into())).is_none());
    }
}
