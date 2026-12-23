//! In-memory library index built from a scan result.
//!
//! Answers the questions the rotation engine and the UI ask: which images are
//! included, how many there are, and how folders are structured for the
//! hierarchical random mode.

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::db::{StoredImage, StoredLibrary};
use crate::scanner::{image_id, ImageEntry, ScanIssue, ScanIssueKind, ScanOutcome};
use crate::settings::{AppSettings, FolderExclusion};

#[derive(Debug, Clone)]
pub struct Library {
    pub root: PathBuf,
    pub scanned_at: i64,
    pub images: Vec<ImageEntry>,
    /// Sorted relative folder paths (forward slashes), only folders that
    /// contain images below them.
    pub folders: Vec<String>,
    pub issues: Vec<ScanIssue>,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct LibrarySummary {
    pub root: String,
    pub image_count: usize,
    pub folder_count: usize,
    pub excluded_image_count: usize,
    pub issues: Vec<String>,
    pub scanned_at: i64,
    pub missing_root: bool,
    pub is_empty: bool,
}

/// A folder in the rotation tree. `depth` is the folder depth (top-level
/// folder = 1; the root folder itself = 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderNode {
    pub rel_path: String,
    pub depth: u32,
    pub top_level: String,
    /// Included images directly inside this folder.
    pub direct_images: Vec<u64>,
    pub has_image_descendant: bool,
    pub is_leaf: bool,
}

impl Library {
    pub fn empty(root: &str) -> Library {
        Library {
            root: PathBuf::from(root),
            scanned_at: 0,
            images: Vec::new(),
            folders: Vec::new(),
            issues: Vec::new(),
        }
    }

    pub fn from_outcome(outcome: ScanOutcome) -> Library {
        Library {
            root: PathBuf::from(&outcome.root),
            scanned_at: outcome.scanned_at,
            images: outcome.images,
            folders: outcome.folders,
            issues: outcome.issues,
        }
    }

    pub fn from_stored(stored: StoredLibrary) -> Library {
        let images = stored
            .images
            .into_iter()
            .map(|img| {
                let path = PathBuf::from(&img.path);
                let id = if img.image_id == 0 {
                    image_id(&path)
                } else {
                    img.image_id
                };
                let file_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ImageEntry {
                    id,
                    path: img.path,
                    folder: img.folder,
                    file_name,
                    size: img.size,
                    modified: img.modified,
                    format: img.format,
                }
            })
            .collect();
        Library {
            root: PathBuf::from(&stored.root),
            scanned_at: stored.scanned_at,
            images,
            folders: stored.folders,
            issues: Vec::new(),
        }
    }

    pub fn to_stored(&self) -> StoredLibrary {
        StoredLibrary {
            root: self.root.to_string_lossy().into_owned(),
            scanned_at: self.scanned_at,
            images: self
                .images
                .iter()
                .map(|img| StoredImage {
                    image_id: img.id,
                    path: img.path.clone(),
                    folder: img.folder.clone(),
                    size: img.size,
                    modified: img.modified,
                    format: img.format.clone(),
                })
                .collect(),
            folders: self.folders.clone(),
        }
    }

    pub fn find(&self, id: u64) -> Option<&ImageEntry> {
        self.images.iter().find(|img| img.id == id)
    }

    /// Whether a folder rule from settings covers this image's folder.
    pub fn folder_excluded(folder: &str, settings: &AppSettings) -> bool {
        if folder.is_empty() {
            return false;
        }
        settings
            .excluded_folders
            .iter()
            .any(|rule| rule_matches(rule, folder))
    }

    pub fn is_excluded(&self, image: &ImageEntry, settings: &AppSettings) -> bool {
        settings.excluded_images.contains(&image.id)
            || Self::folder_excluded(&image.folder, settings)
    }

    /// Included image IDs, sorted ascending.
    pub fn included_ids(&self, settings: &AppSettings) -> Vec<u64> {
        let mut ids: Vec<u64> = self
            .images
            .iter()
            .filter(|img| !self.is_excluded(img, settings))
            .map(|img| img.id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Whether at least one image is included in rotation. Checks without
    /// allocating a list, for code that runs on every scheduler tick.
    pub fn has_included(&self, settings: &AppSettings) -> bool {
        self.images
            .iter()
            .any(|img| !self.is_excluded(img, settings))
    }

    /// Included images in path order (the sequential rotation order).
    pub fn included_images(&self, settings: &AppSettings) -> Vec<&ImageEntry> {
        self.images
            .iter()
            .filter(|img| !self.is_excluded(img, settings))
            .collect()
    }

    pub fn summary(&self, settings: &AppSettings) -> LibrarySummary {
        let excluded_image_count = self
            .images
            .iter()
            .filter(|img| self.is_excluded(img, settings))
            .count();
        let missing_root = self
            .issues
            .iter()
            .any(|issue| issue.kind == ScanIssueKind::MissingRoot);
        LibrarySummary {
            root: self.root.to_string_lossy().into_owned(),
            image_count: self.images.len(),
            folder_count: self.folders.len(),
            excluded_image_count,
            issues: self.issues.iter().map(|issue| issue.message.clone()).collect(),
            scanned_at: self.scanned_at,
            missing_root,
            is_empty: self.images.is_empty(),
        }
    }

    /// Folder tree nodes on paths to included images, sorted by path.
    ///
    /// The root folder is a node with `rel_path == ""` and depth 0 so images
    /// placed directly in the root can still be chosen by folder strategies.
    pub fn folder_nodes(&self, settings: &AppSettings) -> Vec<FolderNode> {
        let mut direct: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        for img in self.images.iter().filter(|img| !self.is_excluded(img, settings)) {
            direct.entry(img.folder.clone()).or_default().push(img.id);
        }

        // Every ancestor folder on the path to an included image is a node,
        // even when it holds no images itself.
        let mut all_folders: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for folder in direct.keys() {
            if folder.is_empty() {
                // Images placed directly in the root folder need a node too.
                all_folders.insert(String::new());
                continue;
            }
            let mut prefix = String::new();
            for part in folder.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                all_folders.insert(prefix.clone());
            }
        }

        let mut nodes = Vec::new();
        for folder in &all_folders {
            let ids = direct.get(folder).cloned().unwrap_or_default();
            let depth = if folder.is_empty() {
                0
            } else {
                folder.split('/').count() as u32
            };
            let top_level = folder
                .split('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("")
                .to_string();
            let has_descendant = direct.keys().any(|other| {
                other != folder
                    && (folder.is_empty() || other.starts_with(&format!("{folder}/")))
            });
            nodes.push(FolderNode {
                rel_path: folder.clone(),
                depth,
                top_level,
                direct_images: ids,
                has_image_descendant: has_descendant,
                is_leaf: !has_descendant,
            });
        }
        nodes
    }
}

fn rule_matches(rule: &FolderExclusion, folder: &str) -> bool {
    let excluded = rule.folder.trim_matches('/');
    if excluded.is_empty() {
        return false;
    }
    folder == excluded
        || (rule.recursive
            && folder
                .strip_prefix(excluded)
                .map(|rest| rest.starts_with('/'))
                .unwrap_or(false))
}

/// Check whether `path` is inside `root` (used to compare library roots).
pub fn same_root(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner;
    use crate::settings::{AppSettings, FolderExclusion};
    use std::fs;

    fn fixture(name: &str) -> Library {
        let root = std::env::temp_dir().join(format!(
            "wallshift-lib-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let files = [
            "Anime/Naruto/1.jpg",
            "Anime/Naruto/2.jpg",
            "Anime/One Piece/3.jpg",
            "Gaming/Valorant/4.jpg",
            "Cars/BMW/5.jpg",
            "root.jpg",
        ];
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        }
        Library::from_outcome(scanner::scan(&root))
    }

    fn id_of(lib: &Library, file_name: &str) -> u64 {
        lib.images
            .iter()
            .find(|img| img.file_name == file_name)
            .unwrap_or_else(|| panic!("missing {file_name}"))
            .id
    }

    #[test]
    fn summary_counts_images_and_folders() {
        let lib = fixture("summary");
        let summary = lib.summary(&AppSettings::default());
        assert_eq!(summary.image_count, 6);
        assert_eq!(summary.folder_count, 7);
        assert!(!summary.is_empty);
        assert!(!summary.missing_root);
    }

    #[test]
    fn excludes_single_image_by_id() {
        let lib = fixture("single");
        let mut settings = AppSettings::default();
        let target = id_of(&lib, "2.jpg");
        settings.excluded_images = vec![target];
        let ids = lib.included_ids(&settings);
        assert!(!ids.contains(&target));
        assert_eq!(ids.len(), 5);
        assert_eq!(lib.summary(&settings).excluded_image_count, 1);
    }

    #[test]
    fn non_recursive_folder_exclusion_keeps_subfolders() {
        let lib = fixture("nonrec");
        let settings = AppSettings {
            excluded_folders: vec![FolderExclusion {
                folder: "Anime/One Piece".into(),
                recursive: false,
            }],
            ..AppSettings::default()
        };
        let ids = lib.included_ids(&settings);
        assert!(!ids.contains(&id_of(&lib, "3.jpg")));
        assert_eq!(ids.len(), 5);
    }

    #[test]
    fn recursive_folder_exclusion_removes_subfolders() {
        let lib = fixture("rec");
        let settings = AppSettings {
            excluded_folders: vec![FolderExclusion {
                folder: "Anime".into(),
                recursive: true,
            }],
            ..AppSettings::default()
        };
        let ids = lib.included_ids(&settings);
        for name in ["1.jpg", "2.jpg", "3.jpg"] {
            assert!(!ids.contains(&id_of(&lib, name)), "{name} must be excluded");
        }
        for name in ["4.jpg", "5.jpg", "root.jpg"] {
            assert!(ids.contains(&id_of(&lib, name)), "{name} must be kept");
        }
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn single_level_folder_exclusion_does_not_exclude_children() {
        let lib = fixture("singlelevel");
        let settings = AppSettings {
            excluded_folders: vec![FolderExclusion {
                folder: "Anime".into(),
                recursive: false,
            }],
            ..AppSettings::default()
        };
        let ids = lib.included_ids(&settings);
        assert_eq!(ids.len(), 6, "Anime has no direct images, children stay");
    }

    #[test]
    fn folder_nodes_marks_leaves_and_depth_and_top_level() {
        let lib = fixture("nodes");
        let nodes = lib.folder_nodes(&AppSettings::default());
        let naruto = nodes
            .iter()
            .find(|n| n.rel_path == "Anime/Naruto")
            .expect("Naruto node");
        assert_eq!(naruto.depth, 2);
        assert_eq!(naruto.top_level, "Anime");
        assert!(naruto.is_leaf);
        assert_eq!(naruto.direct_images.len(), 2);

        let anime = nodes
            .iter()
            .find(|n| n.rel_path == "Anime")
            .expect("Anime node");
        assert!(anime.has_image_descendant);
        assert!(!anime.is_leaf);
        assert!(anime.direct_images.is_empty());

        let root = nodes
            .iter()
            .find(|n| n.rel_path.is_empty())
            .expect("root node must exist so root images stay selectable");
        assert_eq!(root.depth, 0);
        assert_eq!(root.direct_images, vec![id_of(&lib, "root.jpg")]);
    }
}
