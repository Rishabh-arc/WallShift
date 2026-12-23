import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  FolderSummary,
  HistoryEntry,
  ImagePage,
  ImageQuery,
  LibrarySummary,
  Profile,
  StatusSnapshot,
} from "./types";

/** Run a backend command and turn its error text into a real Error. */
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (error instanceof Error) throw error;
    throw new Error(typeof error === "string" ? error : JSON.stringify(error));
  }
}

export function getSettings(): Promise<AppSettings> {
  return call("get_settings");
}

export function saveSettings(newSettings: AppSettings): Promise<LibrarySummary> {
  return call("save_settings", { newSettings });
}

export function getStatus(): Promise<StatusSnapshot> {
  return call("get_status");
}

export function nextWallpaper(): Promise<boolean> {
  return call("next_wallpaper");
}

export function previousWallpaper(): Promise<boolean> {
  return call("previous_wallpaper");
}

export function changeNow(): Promise<boolean> {
  return call("change_now");
}

export function setPaused(paused: boolean): Promise<boolean> {
  return call("set_paused", { paused });
}

export function resetShuffleCycle(): Promise<void> {
  return call("reset_shuffle_cycle");
}

export function rescanLibrary(): Promise<LibrarySummary> {
  return call("rescan_library");
}

export function getLibrarySummary(): Promise<LibrarySummary> {
  return call("get_library_summary");
}

export function listImages(query: ImageQuery): Promise<ImagePage> {
  return call("list_images", { query });
}

export function getFolders(): Promise<FolderSummary[]> {
  return call("get_folders");
}

export function setImageExcluded(imageId: string, excluded: boolean): Promise<LibrarySummary> {
  return call("set_image_excluded", { imageId, excluded });
}

export function setFolderExcluded(
  folder: string,
  recursive: boolean,
  excluded: boolean,
): Promise<LibrarySummary> {
  return call("set_folder_excluded", { folder, recursive, excluded });
}

export function listHistory(limit: number, offset: number): Promise<HistoryEntry[]> {
  return call("list_history", { limit, offset });
}

export function clearHistory(): Promise<void> {
  return call("clear_history");
}

export function applyHistory(id: number): Promise<boolean> {
  return call("apply_history", { id });
}

export function applyImage(imageId: string): Promise<boolean> {
  return call("apply_image", { imageId });
}

export function openInViewer(imageId: string): Promise<void> {
  return call("open_in_viewer", { imageId });
}

export function revealInExplorer(imageId: string): Promise<void> {
  return call("reveal_in_explorer", { imageId });
}

export function copyImagePath(imageId: string): Promise<void> {
  return call("copy_image_path", { imageId });
}

export function selectFolder(): Promise<string | null> {
  return call("select_folder");
}

export function setForceMode(mode: Profile | null): Promise<void> {
  return call("set_force_mode", { mode });
}

export function openLogFile(): Promise<string> {
  return call("open_log_file");
}

export function logError(msg: string): Promise<void> {
  return call("log_error", { msg });
}
