//! Recursive wallpaper scan.
//!
//! Walks a root folder to any depth (capped at 64 levels), keeps only
//! supported image files, never follows directory symlinks or junctions, and
//! never panics on a bad entry. Supported formats are matched
//! case-insensitively. Image IDs are a hash of the lowercased full path, so
//! they stay the same across scans and restarts.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use walkdir::WalkDir;

pub const SUPPORTED_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "bmp", "webp", "svg"];

/// Maximum folder depth the scanner descends into.
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEntry {
    pub id: u64,
    /// Full path as text.
    pub path: String,
    /// Folder relative to the root, forward slashes; `""` for the root itself.
    pub folder: String,
    pub file_name: String,
    pub size: u64,
    pub modified: u64,
    /// Lowercase extension without the dot.
    pub format: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanIssueKind {
    MissingRoot,
    NotADirectory,
    Unreadable,
    TooDeep,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanIssue {
    pub path: String,
    pub kind: ScanIssueKind,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct ScanOutcome {
    pub root: String,
    pub images: Vec<ImageEntry>,
    pub folders: Vec<String>,
    pub issues: Vec<ScanIssue>,
    pub scanned_at: i64,
}

/// Temporary helper kept for the old scheduler/commands until Task 5/7
/// replace them: lists image paths directly inside one folder.
pub fn top_level_images(folder: &str) -> Vec<String> {
    let path = Path::new(folder);
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
                out.push(p.to_string_lossy().into_owned());
            }
        }
    }
    out
}

/// FNV-1a 64-bit hash of the lowercased path.
///
/// Windows paths compare case-insensitively, so `D:\Pics\A.JPG` and
/// `d:\pics\a.jpg` produce the same ID.
pub fn image_id(path: &Path) -> u64 {
    let text = path.to_string_lossy().to_lowercase();
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn issue(path: &Path, kind: ScanIssueKind, message: String) -> ScanIssue {
    ScanIssue {
        path: path.to_string_lossy().into_owned(),
        kind,
        message,
    }
}

/// Scan `root` recursively. Never panics; problems are reported as issues.
pub fn scan(root: &Path) -> ScanOutcome {
    let root_text = root.to_string_lossy().into_owned();
    let mut outcome = ScanOutcome {
        root: root_text.clone(),
        images: Vec::new(),
        folders: Vec::new(),
        issues: Vec::new(),
        scanned_at: chrono::Utc::now().timestamp(),
    };

    if !root.exists() {
        outcome.issues.push(issue(
            root,
            ScanIssueKind::MissingRoot,
            format!("root folder not found: {root_text}"),
        ));
        return outcome;
    }
    if !root.is_dir() {
        outcome.issues.push(issue(
            root,
            ScanIssueKind::NotADirectory,
            format!("not a folder: {root_text}"),
        ));
        return outcome;
    }

    if let Err(err) = std::fs::read_dir(root) {
        outcome.issues.push(issue(
            root,
            ScanIssueKind::Unreadable,
            format!("could not read folder {root_text}: {err}"),
        ));
        return outcome;
    }

    let folders: RefCell<BTreeSet<String>> = RefCell::new(BTreeSet::new());
    let deep_issues: RefCell<Vec<ScanIssue>> = RefCell::new(Vec::new());

    let walker = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() > MAX_DEPTH {
                if entry.file_type().is_dir() {
                    let mut seen = deep_issues.borrow_mut();
                    if seen.len() < 20 {
                        seen.push(issue(
                            entry.path(),
                            ScanIssueKind::TooDeep,
                            format!(
                                "folder is deeper than {MAX_DEPTH} levels and was skipped: {}",
                                entry.path().to_string_lossy()
                            ),
                        ));
                    }
                }
                return false;
            }
            // Skip symlinks and junctions so a link cannot pull in a loop or a
            // folder outside the chosen root.
            !entry.file_type().is_symlink()
        });

    for entry in walker {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                let path = err
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| root.to_path_buf());
                outcome.issues.push(issue(
                    &path,
                    ScanIssueKind::Unreadable,
                    format!("could not read {}: {err}", path.display()),
                ));
                continue;
            }
        };
        if entry.depth() == 0 || !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let Some(ext) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
        else {
            continue;
        };
        if !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }

        let relative = path.strip_prefix(root).unwrap_or(path);
        let folder = relative
            .parent()
            .map(|parent| {
                parent
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .unwrap_or_default();

        if !folder.is_empty() {
            let mut set = folders.borrow_mut();
            let mut prefix = String::new();
            for part in folder.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                set.insert(prefix.clone());
            }
        }

        let (size, modified) = entry
            .metadata()
            .map(|meta| {
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|dur| dur.as_secs())
                    .unwrap_or(0);
                (meta.len(), modified)
            })
            .unwrap_or((0, 0));

        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        outcome.images.push(ImageEntry {
            id: image_id(path),
            path: path.to_string_lossy().into_owned(),
            folder,
            file_name,
            size,
            modified,
            format: ext,
        });
    }

    outcome.images.sort_by(|a, b| {
        a.path
            .to_lowercase()
            .cmp(&b.path.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    outcome.folders = folders.into_inner().into_iter().collect();
    outcome.issues.extend(deep_issues.into_inner());
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_tree(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wallshift-scan-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn scan_finds_images_at_every_depth() {
        let root = temp_tree("depth");
        touch(&root.join("Anime/Naruto/a.jpg"), b"a");
        touch(&root.join("Anime/One Piece/Posters/b.PNG"), b"b");
        touch(&root.join("Cars/BMW/c.webp"), b"c");
        touch(&root.join("root.jpg"), b"r");
        touch(&root.join("notes.txt"), b"n");

        let out = scan(&root);
        assert_eq!(out.images.len(), 4, "images: {:?}", out.images);
        assert!(out.issues.is_empty());
        for expected in [
            "Anime",
            "Anime/Naruto",
            "Anime/One Piece",
            "Anime/One Piece/Posters",
            "Cars",
            "Cars/BMW",
        ] {
            assert!(
                out.folders.iter().any(|f| f == expected),
                "missing folder {expected}: {:?}",
                out.folders
            );
        }
        let root_img = out.images.iter().find(|i| i.file_name == "root.jpg").unwrap();
        assert_eq!(root_img.folder, "");
        let png = out.images.iter().find(|i| i.file_name == "b.PNG").unwrap();
        assert_eq!(png.format, "png");
        assert_eq!(png.folder, "Anime/One Piece/Posters");
    }

    #[test]
    fn scan_ignores_unsupported_and_empty_folders() {
        let root = temp_tree("unsupported");
        fs::create_dir_all(root.join("empty")).unwrap();
        touch(&root.join("a.gif"), b"g");
        touch(&root.join("b.exe"), b"e");
        let out = scan(&root);
        assert!(out.images.is_empty());
        assert!(out.folders.is_empty());
    }

    #[test]
    fn scan_missing_root_reports_issue() {
        let root = temp_tree("missing").join("does-not-exist");
        let out = scan(&root);
        assert!(out.images.is_empty());
        assert_eq!(out.issues.len(), 1);
        assert_eq!(out.issues[0].kind, ScanIssueKind::MissingRoot);
    }

    #[test]
    fn scan_does_not_follow_directory_symlinks() {
        let base = temp_tree("symlink");
        let root = base.join("root");
        let outside = base.join("outside");
        touch(&root.join("inside.jpg"), b"i");
        touch(&outside.join("linked.jpg"), b"l");
        #[cfg(windows)]
        let created = std::os::windows::fs::symlink_dir(&outside, root.join("link")).is_ok();
        #[cfg(not(windows))]
        let created = std::os::unix::fs::symlink(&outside, root.join("link")).is_ok();
        if !created {
            return;
        }
        let out = scan(&root);
        assert_eq!(out.images.len(), 1);
        assert_eq!(out.images[0].file_name, "inside.jpg");
    }

    #[test]
    fn scan_handles_unicode_and_long_paths() {
        let root = temp_tree("unicode");
        let unicode = root.join("Anime/進撃の巨人/壁紙 ①.jpg");
        touch(&unicode, b"u");

        let mut deep = root.clone();
        let mut long_name = String::from("long-folder-name-");
        for _ in 0..4 {
            long_name.push_str("segment-0123456789-");
        }
        for _ in 0..20 {
            deep = deep.join(&long_name);
        }
        let deep_file = deep.join("deep.png");
        touch(&deep_file, b"d");

        let first = scan(&root);
        assert_eq!(first.images.len(), 2, "issues: {:?}", first.issues);
        let found = first
            .images
            .iter()
            .find(|i| i.file_name == "壁紙 ①.jpg")
            .expect("unicode image must be found");
        assert!(found.path.ends_with("壁紙 ①.jpg"));
        assert_eq!(found.folder, "Anime/進撃の巨人");

        let second = scan(&root);
        let ids = |o: &ScanOutcome| {
            let mut v: Vec<u64> = o.images.iter().map(|i| i.id).collect();
            v.sort();
            v
        };
        assert_eq!(ids(&first), ids(&second));
    }

    #[test]
    fn scan_reports_unreadable_subfolder_and_keeps_going() {
        if !cfg!(windows) {
            return;
        }
        let root = temp_tree("unreadable");
        let locked = root.join("Private");
        touch(&locked.join("hidden.jpg"), b"h");
        touch(&root.join("Sibling/visible.jpg"), b"v");

        let sid = "*S-1-1-0";
        let deny = std::process::Command::new("icacls")
            .arg(&locked)
            .arg("/deny")
            .arg(format!("{sid}:(OI)(CI)(RX)"))
            .output();
        let denied = matches!(&deny, Ok(out) if out.status.success());
        if !denied {
            return;
        }
        let out = scan(&root);
        // Restore access before asserting so cleanup works even on failure.
        let _ = std::process::Command::new("icacls")
            .arg(&locked)
            .arg("/remove:d")
            .arg(sid)
            .output();

        assert!(
            out.images.iter().any(|i| i.file_name == "visible.jpg"),
            "sibling image must still be found"
        );
        assert!(
            out.issues
                .iter()
                .any(|i| i.kind == ScanIssueKind::Unreadable),
            "unreadable folder must be reported: {:?}",
            out.issues
        );
    }

    #[test]
    fn scan_of_file_path_reports_not_a_directory() {
        let root = temp_tree("file-root");
        let file = root.join("file.jpg");
        touch(&file, b"x");
        let out = scan(&file);
        assert_eq!(out.issues.len(), 1);
        assert_eq!(out.issues[0].kind, ScanIssueKind::NotADirectory);
        assert!(out.images.is_empty());
    }
}
