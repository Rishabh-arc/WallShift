//! Pure randomization helpers: shuffle bags and folder selection.
//!
//! A bag holds the IDs that are still unseen in the current cycle. The bag is
//! refilled (pool minus the current image) only when it runs out, so every
//! image is shown once before any image repeats. With a single eligible image
//! the refill falls back to the full pool so that image is returned again.

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashSet;

use crate::library::FolderNode;
use crate::settings::FolderStrategy;

/// Build a new bag from `pool` without the current image, shuffled.
/// Falls back to the full pool when nothing would remain (single image).
pub fn refill_bag(pool: &[u64], current: Option<u64>, rng: &mut impl Rng) -> Vec<u64> {
    let mut bag: Vec<u64> = pool
        .iter()
        .copied()
        .filter(|id| Some(*id) != current)
        .collect();
    if bag.is_empty() {
        bag = pool.to_vec();
    }
    bag.shuffle(rng);
    bag
}

/// Bring an existing bag in line with a changed pool: drop IDs that are gone,
/// add newly discovered IDs, shuffle so the new IDs are not stuck at the end.
///
/// Without a record of the previous pool every missing ID is treated as new.
#[allow(dead_code)]
pub fn sync_bag(bag: &mut Vec<u64>, pool: &[u64], rng: &mut impl Rng) {
    sync_bag_against(bag, pool, &[], rng);
}

/// Sync a bag when the previous pool is known: IDs were drawn from the bag on
/// purpose, so only IDs that were not in the previous pool are new and get
/// added back. Drawn IDs stay out until the bag runs out.
pub fn sync_bag_against(
    bag: &mut Vec<u64>,
    pool: &[u64],
    previous_pool: &[u64],
    rng: &mut impl Rng,
) {
    bag.retain(|id| pool.contains(id));
    for id in pool {
        if !bag.contains(id) && !previous_pool.contains(id) {
            bag.push(*id);
        }
    }
    bag.shuffle(rng);
}

/// Draw the next image from a flat no-repeat bag.
pub fn pick_global(
    bag: &mut Vec<u64>,
    pool: &[u64],
    current: Option<u64>,
    rng: &mut impl Rng,
) -> Option<u64> {
    if pool.is_empty() {
        return None;
    }
    if bag.is_empty() {
        *bag = refill_bag(pool, current, rng);
    }
    bag.pop()
}

/// Indices into `nodes` that may be chosen under the folder rules.
///
/// A folder is eligible when it is within `max_depth`, has at least one
/// unseen direct image, and satisfies the strategy (LeafOnly skips folders
/// that have image subfolders).
pub fn eligible_folders(
    nodes: &[FolderNode],
    strategy: FolderStrategy,
    max_depth: Option<u32>,
    unseen: &HashSet<u64>,
) -> Vec<usize> {
    nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| {
            let within_depth = max_depth.is_none_or(|depth| node.depth <= depth);
            let has_unseen = node.direct_images.iter().any(|id| unseen.contains(id));
            let strategy_ok = match strategy {
                FolderStrategy::AnyFolder | FolderStrategy::TopLevelFirst => true,
                FolderStrategy::LeafOnly => node.is_leaf,
            };
            within_depth && has_unseen && strategy_ok
        })
        .map(|(index, _)| index)
        .collect()
}

fn choose_folder(
    nodes: &[FolderNode],
    eligible: &[usize],
    strategy: FolderStrategy,
    rng: &mut impl Rng,
) -> Option<usize> {
    if eligible.is_empty() {
        return None;
    }
    match strategy {
        FolderStrategy::TopLevelFirst => {
            // Group eligible folders by their top-level category, pick a
            // category uniformly, then a folder inside it uniformly.
            let mut categories: Vec<&str> = Vec::new();
            for &index in eligible {
                let top = nodes[index].top_level.as_str();
                if !categories.contains(&top) {
                    categories.push(top);
                }
            }
            let top = *categories.choose(rng)?;
            let in_top: Vec<usize> = eligible
                .iter()
                .copied()
                .filter(|&index| nodes[index].top_level == top)
                .collect();
            in_top.choose(rng).copied()
        }
        FolderStrategy::AnyFolder | FolderStrategy::LeafOnly => {
            eligible.choose(rng).copied()
        }
    }
}

/// Draw the next image using a folder strategy.
///
/// Every eligible folder has the same weight, whatever its image count. When
/// no folder has an unseen image the bag is refilled (pool minus current) and
/// the choice is retried once; a second miss falls back to the full pool so
/// strategies that leave few folders eligible (LeafOnly, MaxDepth) still
/// return something instead of stopping rotation.
pub fn pick_hierarchical(
    bag: &mut Vec<u64>,
    nodes: &[FolderNode],
    pool: &[u64],
    strategy: FolderStrategy,
    max_depth: Option<u32>,
    current: Option<u64>,
    rng: &mut impl Rng,
) -> Option<u64> {
    if pool.is_empty() {
        return None;
    }
    for attempt in 0..3 {
        if attempt == 1 {
            *bag = refill_bag(pool, current, rng);
        } else if attempt == 2 {
            *bag = pool.to_vec();
            bag.shuffle(rng);
        }
        let unseen: HashSet<u64> = bag.iter().copied().collect();
        let eligible = eligible_folders(nodes, strategy, max_depth, &unseen);
        let Some(node_index) = choose_folder(nodes, &eligible, strategy, rng) else {
            continue;
        };
        let node = &nodes[node_index];
        let candidates: Vec<u64> = node
            .direct_images
            .iter()
            .copied()
            .filter(|id| unseen.contains(id))
            .collect();
        let chosen = *candidates.choose(rng)?;
        if let Some(position) = bag.iter().position(|id| *id == chosen) {
            bag.remove(position);
        }
        return Some(chosen);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::collections::HashSet;

    fn node(rel: &str, ids: Vec<u64>, leaf: bool) -> FolderNode {
        let depth = if rel.is_empty() {
            0
        } else {
            rel.split('/').count() as u32
        };
        let top_level = rel.split('/').next().unwrap_or("").to_string();
        FolderNode {
            rel_path: rel.to_string(),
            depth,
            top_level,
            direct_images: ids,
            has_image_descendant: !leaf,
            is_leaf: leaf,
        }
    }

    #[test]
    fn refill_bag_excludes_current_and_shuffles() {
        let pool: Vec<u64> = (1..=20).collect();
        let mut a = StdRng::seed_from_u64(1);
        let mut b = StdRng::seed_from_u64(2);
        let bag_a = refill_bag(&pool, Some(7), &mut a);
        let bag_b = refill_bag(&pool, Some(7), &mut b);
        assert_eq!(bag_a.len(), 19);
        assert!(!bag_a.contains(&7));
        assert_ne!(bag_a, bag_b);
    }

    #[test]
    fn pick_global_covers_pool_once_before_repeat() {
        let pool: Vec<u64> = (1..=20).collect();
        let mut rng = StdRng::seed_from_u64(42);
        let mut bag = Vec::new();
        let mut current = None;
        let mut drawn = Vec::new();
        for _ in 0..20 {
            let id = pick_global(&mut bag, &pool, current, &mut rng).unwrap();
            drawn.push(id);
            current = Some(id);
        }
        let unique: HashSet<u64> = drawn.iter().copied().collect();
        assert_eq!(unique.len(), 20);
        let next = pick_global(&mut bag, &pool, current, &mut rng).unwrap();
        assert_ne!(next, drawn[19]);
    }

    #[test]
    fn pick_global_single_image_returns_it_again() {
        let pool = vec![5];
        let mut rng = StdRng::seed_from_u64(7);
        let mut bag = Vec::new();
        let first = pick_global(&mut bag, &pool, Some(5), &mut rng).unwrap();
        let second = pick_global(&mut bag, &pool, Some(5), &mut rng).unwrap();
        assert_eq!(first, 5);
        assert_eq!(second, 5);
    }

    #[test]
    fn sync_bag_drops_removed_and_adds_new() {
        let mut bag = vec![1, 2, 3];
        let mut rng = StdRng::seed_from_u64(3);
        sync_bag(&mut bag, &[1, 3, 4], &mut rng);
        assert!(bag.contains(&1));
        assert!(bag.contains(&3));
        assert!(bag.contains(&4));
        assert!(!bag.contains(&2));
        assert_eq!(bag.len(), 3);
    }

    #[test]
    fn pick_hierarchical_exhausts_every_image_once() {
        let nodes = vec![
            node("A", vec![1, 2, 3], true),
            node("B", vec![4, 5, 6], true),
            node("C", vec![7, 8, 9], true),
            node("D", vec![10, 11, 12], true),
        ];
        let pool: Vec<u64> = (1..=12).collect();
        let mut rng = StdRng::seed_from_u64(11);
        let mut bag: Vec<u64> = pool.clone();
        let mut current = None;
        let mut drawn = Vec::new();
        for _ in 0..12 {
            let id = pick_hierarchical(
                &mut bag,
                &nodes,
                &pool,
                FolderStrategy::AnyFolder,
                None,
                current,
                &mut rng,
            )
            .unwrap();
            drawn.push(id);
            current = Some(id);
        }
        let unique: HashSet<u64> = drawn.iter().copied().collect();
        assert_eq!(unique.len(), 12);
        assert_eq!(unique, pool.into_iter().collect());
    }

    #[test]
    fn pick_hierarchical_single_image_returns_it_again() {
        let nodes = vec![node("Only", vec![9], true)];
        let pool = vec![9];
        let mut rng = StdRng::seed_from_u64(5);
        let mut bag = Vec::new();
        let a = pick_hierarchical(
            &mut bag,
            &nodes,
            &pool,
            FolderStrategy::AnyFolder,
            None,
            Some(9),
            &mut rng,
        );
        let b = pick_hierarchical(
            &mut bag,
            &nodes,
            &pool,
            FolderStrategy::AnyFolder,
            None,
            Some(9),
            &mut rng,
        );
        assert_eq!(a, Some(9));
        assert_eq!(b, Some(9));
    }

    #[test]
    fn any_folder_does_not_favour_large_folder() {
        let big: Vec<u64> = (1..=1000).collect();
        let nodes = vec![
            node("A", big.clone(), true),
            node("B", vec![1001], true),
            node("C", vec![1002], true),
            node("D", vec![1003], true),
        ];
        let pool: Vec<u64> = (1..=1003).collect();
        let mut rng = StdRng::seed_from_u64(99);
        let mut current = None;
        let mut big_count = 0;
        for _ in 0..4000 {
            // Every draw sees every image as unseen, so folder choice is the
            // only thing measured here.
            let mut bag: Vec<u64> = pool.clone();
            let id = pick_hierarchical(
                &mut bag,
                &nodes,
                &pool,
                FolderStrategy::AnyFolder,
                None,
                current,
                &mut rng,
            )
            .unwrap();
            if id <= 1000 {
                big_count += 1;
            }
            current = Some(id);
        }
        assert!(
            (800..=1200).contains(&big_count),
            "folder A chosen {big_count} of 4000 times"
        );
    }

    #[test]
    fn leaf_only_skips_parent_folders() {
        let nodes = vec![
            node("Anime", vec![1], false),
            node("Anime/Naruto", vec![2], true),
            node("Cars", vec![], false),
            node("Cars/BMW", vec![3], true),
        ];
        let pool = vec![1, 2, 3];
        let mut rng = StdRng::seed_from_u64(21);
        let mut bag: Vec<u64> = pool.clone();
        let mut current = None;
        for _ in 0..100 {
            let id = pick_hierarchical(
                &mut bag,
                &nodes,
                &pool,
                FolderStrategy::LeafOnly,
                None,
                current,
                &mut rng,
            )
            .unwrap();
            assert_ne!(id, 1, "direct image of parent folder must not be chosen");
            assert!(id == 2 || id == 3);
            current = Some(id);
        }
    }

    #[test]
    fn top_level_first_is_uniform_across_categories() {
        let nodes = vec![node("A/One", vec![1], true), node("B/One", vec![2], true)];
        let pool = vec![1, 2];
        let mut rng = StdRng::seed_from_u64(31);
        let mut bag: Vec<u64> = pool.clone();
        let mut current = None;
        let mut a_count = 0;
        for _ in 0..1000 {
            let id = pick_hierarchical(
                &mut bag,
                &nodes,
                &pool,
                FolderStrategy::TopLevelFirst,
                None,
                current,
                &mut rng,
            )
            .unwrap();
            if id == 1 {
                a_count += 1;
            }
            current = Some(id);
        }
        assert!(
            (400..=600).contains(&a_count),
            "top-level A chosen {a_count} of 1000 times"
        );
    }

    #[test]
    fn max_depth_limits_folders() {
        let nodes = vec![
            node("A", vec![1], false),
            node("A/B", vec![], false),
            node("A/B/C", vec![2], true),
        ];
        let pool = vec![1, 2];
        let mut rng = StdRng::seed_from_u64(41);
        let mut bag: Vec<u64> = pool.clone();
        let mut current = None;
        for _ in 0..50 {
            let id = pick_hierarchical(
                &mut bag,
                &nodes,
                &pool,
                FolderStrategy::AnyFolder,
                Some(1),
                current,
                &mut rng,
            )
            .unwrap();
            assert_eq!(id, 1, "only depth-1 folder images may be chosen");
            current = Some(id);
        }
    }

    #[test]
    fn hierarchical_cycles_restart_without_repeating_last() {
        let nodes = vec![node("A", vec![1, 2, 3], true)];
        let pool = vec![1, 2, 3];
        let mut rng = StdRng::seed_from_u64(51);
        let mut bag: Vec<u64> = pool.clone();
        let mut current = None;
        let mut drawn = Vec::new();
        for _ in 0..4 {
            let id = pick_hierarchical(
                &mut bag,
                &nodes,
                &pool,
                FolderStrategy::AnyFolder,
                None,
                current,
                &mut rng,
            )
            .unwrap();
            drawn.push(id);
            current = Some(id);
        }
        assert_ne!(drawn[3], drawn[2], "new cycle must not repeat the last image");
    }
}
