# Attribution and Upstream Record

WallShift is an independent product, built starting from the open-source
ShufflePaper project. This file is the internal record of what was reused and
what was changed. It is not shown in the product interface.

## Upstream

- Project: ShufflePaper v0.4.0
- Source: https://github.com/jcsm/ShufflePaper
- Commit used as the starting point: `3bbd1f6f207a9dc8685dc0dda90eb67532a6cf8e` (2026-09-24)
- License declared by upstream: MIT (stated in the upstream `README.md` and
  `initproposal.md`; the upstream tree at that commit had no `LICENSE` file and
  the GitHub API reported no license). WallShift adds `LICENSE` with the MIT
  text and the upstream copyright notice. If upstream publishes its own
  `LICENSE` file, that text replaces the upstream notice used here.

## Reused upstream files and code

The following files began as upstream code and were modified for WallShift:

| File | Reuse | Main modifications |
|---|---|---|
| `src-tauri/src/logging.rs` | Rotating log file, panic hook | WallShift data folder and log file name; path now comes from `paths.rs` |
| `src-tauri/src/svg.rs` | SVG rasterizer and disk cache (resvg) | Cache directory moved to the WallShift data folder; helper functions made `pub(crate)` where needed |
| `src-tauri/src/fullscreen.rs` | `SHQueryUserNotificationState` check | Moved out of `scheduler.rs` into its own module; logic kept |
| `src-tauri/src/context.rs` | Work/Personal profile and schedule logic | Kept with small type updates |
| `src-tauri/src/wallpaper.rs` | `SystemParametersInfoW` call, non-blocking notify, screen size | Added display styles, WebP conversion, PNG resolve step |
| `src-tauri/src/settings.rs` | JSON settings file and defaults | New fields, validation, legacy import from the old settings path |
| `src-tauri/src/state.rs` | Poison-tolerant `lock` helper | New fields for the library, database, and rotation state |
| `src-tauri/src/scanner.rs` | Folder check and extension list | Rewritten as a recursive walkdir scanner with stable IDs and issues |
| `src-tauri/src/scheduler.rs` | Worker-thread loop, retry/backoff, redo/previous behavior | Rewritten around the selector, history, events, battery and wake handling |
| `src-tauri/src/tray.rs` | Tray icon, menu wiring, worker-thread actions | Rebranded, new menu items, state label tooltip |
| `src-tauri/src/commands.rs` | Worker-thread command pattern, reveal helper | New command set, removed resize/drag/hide commands |
| `src-tauri/src/lib.rs` | Tauri setup, close-to-tray, `--autostart` handling | New modules, protocol, state setup, events |
| `src-tauri/src/main.rs` | Entry point | Calls `wallshift::run()` |
| `src/App.vue` | Error logging to backend, theme switch behavior, settings form approach | Replaced by a new shell and view components |
| `src-tauri/src/svg.rs` tests, `context.rs` tests, `logging.rs` tests | Test cases | Kept and adapted to the new paths |

New code written for WallShift: `paths.rs`, `db.rs`, `library.rs`, `random.rs`,
`selector.rs`, `history.rs`, `power.rs`, `thumbs.rs`, `protocol.rs`, all view
and component files under `src/`, and the new tests.

Removed upstream files: `website/`, `screenshot*.png`, `initproposal.md`,
`.github/`, and the old single-window UI.

## Branding

All WallShift names, the icon, the logo, the interface, and the user
documentation are original to WallShift. No ShufflePaper icon, screenshot, or
promotional material is reused.
