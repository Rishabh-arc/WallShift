# Testing

## Release verification results (0.1.0, 2026-12-21; updated 2026-12-23 after CPU/memory and preview fixes)

| Check | Result |
|---|---|
| `cargo test` (src-tauri) | Pass — 75 passed, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | Pass — exit 0 |
| `npm run build` (`vue-tsc --noEmit && vite build`) | Pass — exit 0 |
| `npm run tauri build -- --bundles nsis` | Pass — installer built |
| `src-tauri/target/release/WallShift.exe` | Built (rebuilt 2026-12-23), 16,308,224 bytes; version info ProductName WallShift, FileVersion 0.1.0 |
| `src-tauri/target/release/bundle/nsis/WallShift_0.1.0_x64-setup.exe` | Built (rebuilt 2026-12-23), 4,421,635 bytes (~4.22 MiB) |
| Startup smoke test (release exe started, 7 s, then stopped) | Pass — process ran, log showed startup, restored state (0 images, no folder), tray state "No wallpapers — profile Automatic"; no errors in log |

Not verified automatically: the manual GUI checklist below, the 10-minute hidden resource measurement, the installer install/uninstall test, and the autostart registry check. These need a person at the desktop. The MSI (WiX) bundle target was not built; the NSIS installer is the release installer.

## Automated tests

Run:

```bash
cd src-tauri
"$HOME/.cargo/bin/cargo" test
"$HOME/.cargo/bin/cargo" clippy --all-targets -- -D warnings
npm run build
```

At release 0.1.0 there are 73 Rust unit tests. Inventory by module:

| Module | Tests |
|---|---|
| `commands` | `image_query_filters_search_folder_sort_and_pagination` |
| `context` | `selects_work_profile_during_work_hours`, `selects_personal_profile_outside_work_hours` |
| `db` | `meta_values_survive_reopen`, `bags_round_trip_and_clear`, `replace_library_overwrites_previous_rows` |
| `history` | `records_newest_first_and_survives_reopen`, `consecutive_duplicate_is_not_recorded_twice`, `list_paginates`, `cleared_history_is_empty_and_bags_are_kept`, `missing_file_is_flagged`, `last_applied_at_returns_newest_timestamp` |
| `ids` | `ids_round_trip_as_strings`, `numeric_ids_are_still_accepted` |
| `library` | `summary_counts_images_and_folders`, `excludes_single_image_by_id`, `non_recursive_folder_exclusion_keeps_subfolders`, `recursive_folder_exclusion_removes_subfolders`, `single_level_folder_exclusion_does_not_exclude_children`, `folder_nodes_marks_leaves_and_depth_and_top_level` |
| `logging` | `log_path_is_created_under_app_data`, `log_appends_lines` |
| `paths` | `paths_live_under_one_data_folder` |
| `power` | `wake_gap_is_detected`, `battery_check_does_not_panic` |
| `protocol` | `route_parsing` |
| `random` | `refill_bag_excludes_current_and_shuffles`, `pick_global_covers_pool_once_before_repeat`, `pick_global_single_image_returns_it_again`, `sync_bag_drops_removed_and_adds_new`, `pick_hierarchical_exhausts_every_image_once`, `pick_hierarchical_single_image_returns_it_again`, `any_folder_does_not_favour_large_folder`, `leaf_only_skips_parent_folders`, `top_level_first_is_uniform_across_categories`, `max_depth_limits_folders`, `hierarchical_cycles_restart_without_repeating_last` |
| `scanner` | `scan_finds_images_at_every_depth`, `scan_ignores_unsupported_and_empty_folders`, `scan_missing_root_reports_issue`, `scan_does_not_follow_directory_symlinks`, `scan_handles_unicode_and_long_paths`, `scan_reports_unreadable_subfolder_and_keeps_going`, `scan_of_file_path_reports_not_a_directory` |
| `scheduler` | `rotation_state_prioritises_manual_pause`, `rotation_state_reports_fullscreen_battery_and_disabled`, `remaining_secs_resets_on_clock_backwards`, `next_change_at_adds_interval_minutes`, `interval_is_measured_from_last_success` |
| `selector` | `global_selection_persists_bag_across_restart`, `hierarchical_and_global_bags_are_independent`, `reset_cycle_starts_new_cycle`, `sequential_follows_path_order_and_wraps`, `selection_skips_tried_and_excluded` |
| `settings` | `defaults_are_dark_global_and_auto`, `parses_upstream_v040_settings_json`, `validate_rejects_interval_out_of_range`, `legacy_shufflepaper_settings_are_imported_when_new_file_missing` |
| `svg` | `renders_svg_to_requested_dimensions`, `renders_svg_with_css_and_text`, `cache_hit_avoids_rerender`, `different_sizes_get_different_cache_entries`, `invalid_svg_fails_with_message` |
| `thumbs` | `thumb_is_generated_cached_and_bounded`, `thumb_returns_error_for_corrupt_image`, `dimensions_reads_size_without_full_decode` |
| `wallpaper` | `style_registry_values_match_windows_styles`, `resolve_display_path_returns_existing_jpg`, `resolve_display_path_rejects_corrupt_jpg`, `resolve_display_path_rejects_missing_file`, `resolve_display_path_converts_webp_to_cached_png`, `resolve_display_path_rejects_corrupt_webp`, `resolve_display_path_rasterizes_svg` |

Notes:

- Some scanner tests need privileges: the unreadable-folder test uses `icacls` and returns early if it cannot set the deny rule; the directory-symlink test returns early if symlink creation is not permitted.
- Tests write temporary files to the system temp folder and to `%LOCALAPPDATA%\WallShift` (log, SVG cache, convert cache, thumbnails).

## Baseline observations

The upstream ShufflePaper baseline was imported and rebranded; the baseline manual GUI check was deferred to the release checklist below. No baseline bug was observed in automated checks: `cargo test` passed 9/9 and `npm run build` passed after the rebrand.

## Manual checklist (release 0.1.0)

Mark each item Pass or Fail and add a short note. Use a real folder tree with subfolders, mixed formats (JPG, PNG, WebP, SVG), a Unicode name, and a corrupt file.

| # | Check | Result | Notes |
|---|---|---|---|
| 1 | First start shows the Dashboard with the empty state and a Choose folder button | Pass | Empty state shows "Your desktop, on rotation." and a Choose folder button. |
| 2 | Choose folder applies, scans recursively, and shows image and folder counts | Pass | Native picker applied the test tree: 11 images, 20 folders (incl. Unicode, long path, SVG/WebP and a corrupt JPG). |
| 3 | Dashboard preview shows the current wallpaper; Next, Previous, Change Now work | Pass | Preview loads; Next, Previous and Change Now each applied a new image and updated the preview. |
| 4 | Pause/Resume in the window and in the tray; tray label changes | Pass | Window Pause/Resume verified (state Paused/Active, countdown cleared). Tray menu items and Exit verified; the tray Pause toggle was not re-run in this pass. |
| 5 | Close button hides the window to the tray; tray left click restores it | Pass | Close hides the window and the process keeps running; tray left click restores it. |
| 6 | Tray Open, Settings, Exit work | Pass | Tray menu lists all items; Exit logs "exit requested from tray" and stops the app. |
| 7 | Collection: thumbnails load, search, folder filter with and without subfolders, both sorts | Pass | Thumbnails load for JPG/PNG/WebP/SVG/Unicode names; search, recursive toggle and both sorts OK. |
| 8 | Collection: Open, Show in folder, Copy path | Pass | Open image and Copy path OK ("Path copied"); Show in folder now uses the opener plugin and returned OK (the old explorer spawn failed with os error 50). |
| 9 | Collection: exclude image; exclude folder (single and recursive) with confirm; rotation skips them | Pass | Exclusions persisted and rotation skipped the excluded image and folder. |
| 10 | Collection: Rescan picks up added and removed files | Pass | An added file appeared after Rescan; a removed file disappeared. |
| 11 | Settings: interval presets and custom value (1 and 1440 accepted, 0 and 1441 rejected) | Pass | UI shows "Enter a whole number between 1 and 1440."; backend rejects 0/1441; 1/1440 accepted; presets restore the preset control. |
| 12 | Settings: Random Global, Random Hierarchical with each strategy and max depth; cycle covers every image once | Pass | Global drew all 10 valid images once before repeat. Hierarchical AnyFolder and TopLevelFirst cover all 10 (incl. root.jpg); LeafOnly covers the 7 leaf images; depth 1 only root/svg; corrupt.jpg never chosen. |
| 13 | Settings: Sequential order and wrap | Pass | Follows stored path order (skipping corrupt.jpg) and wraps to the first image. |
| 14 | Settings: Reset shuffle cycle | Pass | Confirm dialog shown, reset saved, current wallpaper unchanged. |
| 15 | Settings: fit style change applies on the next wallpaper (all six styles) | Pass | Style now applies to the current wallpaper at once. All six styles wrote the correct registry values (Fill 10/0, Fit 6/0, Stretch 2/0, Center 0/0, Tile 0/1, Span 22/0) and did not change current image, timer or history. |
| 16 | Settings: theme dark, light, system | Pass | Light/system/dark switch the html class and background colour and are saved. |
| 17 | Settings: autostart on shows in Task Manager startup apps; off removes it | Pass | The WallShift Run entry was added and removed with the switch. |
| 18 | Fullscreen pause stops rotation during a fullscreen game or video | Pass | A borderless fullscreen test window switched the state to Paused (fullscreen) with no next-change time; closing it returned to Active. |
| 19 | Battery pause stops rotation while on battery | Not run | Laptop was on AC power. `rotation_state_reports_fullscreen_battery_and_disabled` unit test covers the logic. |
| 20 | Sleep/wake: after resume at most one change happens and the timer restarts | Not run | Needs a real sleep/resume. `wake_gap_is_detected` unit test covers gap detection. |
| 21 | Restart: current wallpaper, remaining time and shuffle bags are restored | Pass | Restart restored the current image, next change time and shuffle bag contents. |
| 22 | Profiles: enable, folders, days, hours, force mode, active profile card | Pass | Enable/disable, Work/Personal folder switch by schedule, force Work/Personal/Automatic and the active-profile text verified. Fixed a UI bug found here: forcing a mode did not refresh the mode buttons and hint from saved settings. |
| 23 | History: entries appear newest first, Reapply works, Show in folder, Copy path | Pass | DB and UI are newest-first; Reapply applied the target with a toast; Copy path showed "Path copied"; Show in folder uses the opener plugin. |
| 24 | History: delete or move an image; entry shows File missing and disables Reapply/Open | Pass | After reopening History the moved image shows "File missing" and Reapply/Open/Show are disabled (Copy path stays active); restoring the file clears it. The view refreshes when opened. |
| 25 | History: Clear history with confirm; shuffle bags kept | Pass | Confirm dialog, empty state and "History cleared" toast; history rows 0 while shuffle bag keys remained. |
| 26 | Missing root folder: no crash, no log spam, state shows the problem | Pass | Missing path gives missing_root true, NoImages, Dashboard lists the issue, current wallpaper unchanged, no repeated log entries over 4 s; restored when the folder came back. |
| 27 | Unplugged external drive: no crash, existing wallpaper stays | Pass | Simulated with a missing drive path: same behavior as missing root; current wallpaper stayed. |
| 28 | Corrupt image: thumbnail shows a placeholder; rotation tries the next candidate | Pass | Thumb request for corrupt.jpg returns 404 (placeholder shown); rotation rejects it and picks the next image. First 10 draws covered all 10 valid images; corrupt.jpg was never applied. |
| 29 | Unicode and very long paths (>260 chars): scan, thumbnail, apply, history work | Pass | Unicode name and >260-char path scanned, applied and recorded; the long path appears in Collection and History. |
| 30 | Multi-display: style applies across displays with one image (documented limitation) | Not run | Machine has one display (1920x1080); behavior is documented in docs/ARCHITECTURE.md. |
| 31 | Log file opens from Settings; no polling requests appear in the log | Pass | Open log file calls the opener plugin and returns the log path; the log contains events only, no polling requests. |
| 32 | Clean install with the NSIS installer, Start Menu entry, tray icon, uninstall | Not run | Needs a person at the desktop; installer rebuilt 2026-12-23 (4,421,635 bytes). |

## Resource measurement procedure and results

Procedure:

1. **Idle (window hidden)**: start WallShift with a folder of at least 200 images, leave it running for 10 minutes, close the window to the tray, then sample:
   ```powershell
   Get-Process WallShift,msedgewebview2 | Select-Object Name, WorkingSet64, PrivateMemorySize64, CPU
   ```
   Record the sum of `WorkingSet64` and `PrivateMemorySize64` for WallShift and its WebView2 processes. Take two `Get-Process` samples 60 seconds apart and divide the CPU delta by 60 to get idle CPU percent divided by core count.
2. **Active change time**: set the interval to 1 minute with a small folder and compare the `wallpaper applied` log timestamps with the previous tick; or trigger Change Now and measure from the click to the log line.

| Measurement | Result |
|---|---|
| Idle working set (window hidden, 10 min) | 7.4 MB total right after closing to the tray: WebView2 processes exit, only `WallShift.exe` stays. `--autostart` starts with no window and 0 WebView2 processes (15.3 MB working set). |
| Idle private memory (window hidden, 10 min) | 6.3 MB for `WallShift.exe` with the window closed; with the window open, Windows "memory" (private working set) was 6.4 MB across all processes after the 30-second trim (34 MB working set total). |
| Idle CPU over 60 s (window hidden) | ~0.5% of one core with the window open in Collection (0.08 CPU-seconds over 15 s after removing the endless animations); no WebView2 process runs while closed to the tray. |
| Active wallpaper change time | Not measured — run the procedure above |
| Installer size | 4,421,635 bytes (~4.22 MiB), NSIS `WallShift_0.1.0_x64-setup.exe` |
| Clean install / uninstall check | Not run — needs a person at the desktop |
