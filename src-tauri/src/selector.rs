//! Stateful next/previous selection.
//!
//! Dispatches to the pure helpers in `random` (random modes) or walks the
//! library in path order (sequential), and persists both shuffle bags and the
//! redo stack in the database so a restart continues the same cycle.

use std::path::Path;

use crate::random;
use crate::settings::{AppSettings, FolderStrategy, RandomMode, RotationMode};
use crate::state::{lock, AppState};

const REDO_KEY: &str = "redo_stack";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub image_id: u64,
    pub mode: RotationMode,
    pub strategy: Option<FolderStrategy>,
    pub from_redo: bool,
}

fn bag_key(mode: RandomMode) -> &'static str {
    match mode {
        RandomMode::Global => "bag:Global",
        RandomMode::Hierarchical => "bag:Hierarchical",
    }
}

fn load_redo(state: &AppState) -> Vec<u64> {
    state
        .db
        .get_meta(REDO_KEY)
        .and_then(|text| serde_json::from_str::<Vec<u64>>(&text).ok())
        .unwrap_or_default()
}

fn save_redo(state: &AppState, stack: &[u64]) {
    if stack.is_empty() {
        let _ = state.db.delete_meta(REDO_KEY);
    } else if let Ok(text) = serde_json::to_string(stack) {
        let _ = state.db.set_meta(REDO_KEY, &text);
    }
}

/// Add an image to the redo stack (called when navigating back).
pub fn push_redo(state: &AppState, image_id: u64) {
    let mut stack = load_redo(state);
    stack.push(image_id);
    if stack.len() > 100 {
        let excess = stack.len() - 100;
        stack.drain(..excess);
    }
    save_redo(state, &stack);
}

fn valid_redo(state: &AppState, settings: &AppSettings) -> Option<Selection> {
    let library = lock(&state.library);
    let current_id = lock(&state.current).as_ref().map(|c| c.image_id);
    let mut stack = load_redo(state);
    let mut chosen = None;
    while let Some(id) = stack.pop() {
        if Some(id) == current_id {
            continue;
        }
        if let Some(image) = library.find(id) {
            if !library.is_excluded(image, settings) && Path::new(&image.path).exists() {
                chosen = Some(id);
                break;
            }
        }
    }
    save_redo(state, &stack);
    chosen.map(|id| Selection {
        image_id: id,
        mode: settings.mode,
        strategy: None,
        from_redo: true,
    })
}

/// Choose the next image. `tried` holds IDs that already failed to apply in
/// this round; they are skipped but still consume their place in the bag.
pub fn select_next(
    state: &AppState,
    settings: &AppSettings,
    _pool_dir: &str,
    tried: &[u64],
) -> Option<Selection> {
    let library = lock(&state.library);
    let current_id = lock(&state.current).as_ref().map(|c| c.image_id);

    match settings.mode {
        RotationMode::Sequential => {
            let ids: Vec<u64> = library
                .included_images(settings)
                .iter()
                .map(|image| image.id)
                .collect();
            if ids.is_empty() {
                return None;
            }
            let start = current_id
                .and_then(|id| ids.iter().position(|candidate| *candidate == id))
                .map(|position| position + 1)
                .unwrap_or(0);
            (0..ids.len())
                .map(|offset| ids[(start + offset) % ids.len()])
                .find(|id| !tried.contains(id))
                .map(|id| Selection {
                    image_id: id,
                    mode: RotationMode::Sequential,
                    strategy: None,
                    from_redo: false,
                })
        }
        RotationMode::Random => {
            let random_mode = settings.random_mode;
            let key = bag_key(random_mode);
            let pool = library.included_ids(settings);
            if pool.is_empty() {
                return None;
            }
            let mut bag = state.db.load_bag(key);
            let pool_key = format!("pool:{key}");
            let saved_pool: Vec<u64> = state
                .db
                .get_meta(&pool_key)
                .and_then(|text| serde_json::from_str::<Vec<u64>>(&text).ok())
                .unwrap_or_default();
            // An empty bag means a fresh cycle, so every pool ID is new.
            // A non-empty bag with no saved pool keeps only its own IDs.
            let previous_pool: Vec<u64> = if bag.is_empty() {
                Vec::new()
            } else if saved_pool.is_empty() {
                pool.clone()
            } else {
                saved_pool
            };
            let mut rng = rand::thread_rng();
            random::sync_bag_against(&mut bag, &pool, &previous_pool, &mut rng);

            let mut chosen = None;
            let attempts = pool.len() + 2;
            match random_mode {
                RandomMode::Global => {
                    for _ in 0..attempts {
                        let Some(id) = random::pick_global(&mut bag, &pool, current_id, &mut rng)
                        else {
                            break;
                        };
                        if !tried.contains(&id) {
                            chosen = Some(id);
                            break;
                        }
                    }
                }
                RandomMode::Hierarchical => {
                    let mut nodes = library.folder_nodes(settings);
                    for node in &mut nodes {
                        node.direct_images.retain(|id| !tried.contains(id));
                    }
                    for _ in 0..attempts {
                        let Some(id) = random::pick_hierarchical(
                            &mut bag,
                            &nodes,
                            &pool,
                            settings.folder_strategy,
                            settings.max_folder_depth,
                            current_id,
                            &mut rng,
                        ) else {
                            break;
                        };
                        if !tried.contains(&id) {
                            chosen = Some(id);
                            break;
                        }
                    }
                }
            }

            if let Err(err) = state.db.save_bag(key, &bag) {
                crate::logging::warn(format!("could not save shuffle bag: {err}"));
            }
            if let Ok(text) = serde_json::to_string(&pool) {
                let _ = state.db.set_meta(&pool_key, &text);
            }
            chosen.map(|id| Selection {
                image_id: id,
                mode: RotationMode::Random,
                strategy: if random_mode == RandomMode::Hierarchical {
                    Some(settings.folder_strategy)
                } else {
                    None
                },
                from_redo: false,
            })
        }
    }
}

/// Take the most recent valid redo entry (used by manual Next to replay images
/// skipped with Previous).
pub fn take_redo(state: &AppState, settings: &AppSettings) -> Option<Selection> {
    valid_redo(state, settings)
}

/// Choose the previous image: replay the redo stack first. Task 6 adds a
/// history fallback when the redo stack is empty.
pub fn select_previous(state: &AppState, settings: &AppSettings) -> Option<Selection> {
    if let Some(selection) = valid_redo(state, settings) {
        return Some(selection);
    }
    let current_id = lock(&state.current).as_ref().map(|c| c.image_id);
    let library = lock(&state.library);
    for entry in crate::history::list(&state.db, 50, 0) {
        if Some(entry.image_id) == current_id || entry.missing {
            continue;
        }
        if let Some(image) = library.find(entry.image_id) {
            if !library.is_excluded(image, settings) {
                return Some(Selection {
                    image_id: entry.image_id,
                    mode: settings.mode,
                    strategy: if settings.mode == RotationMode::Random
                        && settings.random_mode == RandomMode::Hierarchical
                    {
                        Some(settings.folder_strategy)
                    } else {
                        None
                    },
                    from_redo: false,
                });
            }
        }
    }
    None
}

/// Start a fresh no-repeat cycle for both random modes.
pub fn reset_cycle(state: &AppState) -> Result<(), String> {
    state.db.clear_bags()?;
    state.db.delete_meta(REDO_KEY)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::library::Library;
    use crate::settings::{AppSettings, RandomMode, RotationMode};
    use crate::state::AppState;
    use std::time::Instant;

    fn fixture(name: &str, count: usize) -> (Library, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "wallshift-sel-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for i in 1..=count {
            let folder = root.join("F");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(format!("img{i:02}.jpg")), b"x").unwrap();
        }
        let lib = Library::from_outcome(crate::scanner::scan(&root));
        (lib, root)
    }

    fn temp_db(name: &str) -> Db {
        let path = std::env::temp_dir().join(format!(
            "wallshift-sel-{}-{name}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        Db::open(&path).unwrap()
    }

    fn make_state(settings: AppSettings, db: Db, library: Library) -> AppState {
        AppState::new(settings, db, library, None, Instant::now())
    }

    fn draw(state: &AppState, settings: &AppSettings) -> u64 {
        let selection = select_next(state, settings, "", &[]).expect("selection");
        let image = lock(&state.library)
            .find(selection.image_id)
            .cloned()
            .expect("image exists");
        *lock(&state.current) = Some(crate::state::CurrentWallpaper {
            image_id: selection.image_id,
            path: image.path.clone(),
            file_name: image.file_name.clone(),
            folder: image.folder.clone(),
            applied_at: 0,
            mode: selection.mode,
            strategy: selection.strategy,
        });
        selection.image_id
    }

    #[test]
    fn global_selection_persists_bag_across_restart() {
        let (library, _root) = fixture("persist", 10);
        let db_path = std::env::temp_dir().join(format!(
            "wallshift-sel-{}-persist.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&db_path);
        let db = Db::open(&db_path).unwrap();
        let settings = AppSettings::default();
        let state = make_state(settings.clone(), db, library.clone());
        let mut first = Vec::new();
        for _ in 0..4 {
            first.push(draw(&state, &settings));
        }
        let current_id = *first.last().unwrap();

        // Rebuild state from the same DB and library, as after a restart.
        let db = Db::open(&db_path).unwrap();
        let mut restored = make_state(settings.clone(), db, library);
        let image = lock(&restored.library).find(current_id).cloned().unwrap();
        *lock(&restored.current) = Some(crate::state::CurrentWallpaper {
            image_id: current_id,
            path: image.path,
            file_name: image.file_name,
            folder: image.folder,
            applied_at: 0,
            mode: RotationMode::Random,
            strategy: None,
        });

        let mut next = Vec::new();
        for _ in 0..6 {
            next.push(draw(&restored, &settings));
        }
        let first_set: std::collections::HashSet<u64> = first.iter().copied().collect();
        let next_set: std::collections::HashSet<u64> = next.iter().copied().collect();
        assert_eq!(first_set.len(), 4);
        assert_eq!(next_set.len(), 6);
        assert!(
            first_set.is_disjoint(&next_set),
            "remaining draws must be the 6 unseen images"
        );
    }

    #[test]
    fn hierarchical_and_global_bags_are_independent() {
        let (library, _root) = fixture("bags", 10);
        let db = temp_db("bags");
        let mut settings = AppSettings::default();
        let state = make_state(settings.clone(), db, library);

        let mut global_first = Vec::new();
        for _ in 0..3 {
            global_first.push(draw(&state, &settings));
        }
        settings.random_mode = RandomMode::Hierarchical;
        for _ in 0..3 {
            draw(&state, &settings);
        }
        let hierarchical_bag = state.db.load_bag("bag:Hierarchical");
        let global_bag_before = state.db.load_bag("bag:Global");
        assert_eq!(hierarchical_bag.len(), 7);
        assert_eq!(global_bag_before.len(), 7);

        settings.random_mode = RandomMode::Global;
        let next = draw(&state, &settings);
        assert!(
            !global_first.contains(&next),
            "global bag must continue where it left off"
        );
    }

    #[test]
    fn reset_cycle_starts_new_cycle() {
        let (library, _root) = fixture("reset", 10);
        let db = temp_db("reset");
        let settings = AppSettings::default();
        let state = make_state(settings.clone(), db, library);

        for _ in 0..4 {
            draw(&state, &settings);
        }
        assert_eq!(state.db.load_bag("bag:Global").len(), 6);
        reset_cycle(&state).unwrap();
        assert!(state.db.load_bag("bag:Global").is_empty());
        let next = draw(&state, &settings);
        assert!(next != 0);
        assert_eq!(state.db.load_bag("bag:Global").len(), 9);
    }

    #[test]
    fn sequential_follows_path_order_and_wraps() {
        let (library, _root) = fixture("seq", 3);
        let db = temp_db("seq");
        let settings = AppSettings {
            mode: RotationMode::Sequential,
            ..AppSettings::default()
        };
        let state = make_state(settings.clone(), db, library);
        let expected: Vec<u64> = lock(&state.library)
            .included_images(&settings)
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(expected.len(), 3);

        let mut drawn = Vec::new();
        for _ in 0..4 {
            drawn.push(draw(&state, &settings));
        }
        assert_eq!(&drawn[..3], &expected[..]);
        assert_eq!(drawn[3], drawn[0], "sequential wraps to the first image");
    }

    #[test]
    fn selection_skips_tried_and_excluded() {
        let (library, _root) = fixture("tried", 4);
        let db = temp_db("tried");
        let mut settings = AppSettings::default();
        let state = make_state(settings.clone(), db, library);
        let ids: Vec<u64> = lock(&state.library).included_ids(&settings);
        settings.excluded_images = vec![ids[0]];
        lock(&state.settings).excluded_images = vec![ids[0]];

        // Draw normally once to leave a bag.
        let first = draw(&state, &settings);
        let bag_before = state.db.load_bag("bag:Global");
        let next_candidate = bag_before.last().copied().expect("bag has items");

        let selection = select_next(&state, &settings, "", &[next_candidate]).unwrap();
        assert_ne!(selection.image_id, next_candidate);
        assert_ne!(selection.image_id, ids[0], "excluded id never returned");

        for _ in 0..20 {
            let id = draw(&state, &settings);
            assert_ne!(id, ids[0], "excluded image must never be chosen again");
        }
        let _ = first;
    }
}
