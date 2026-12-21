export type RotationMode = "Random" | "Sequential";
export type RandomMode = "Global" | "Hierarchical";
export type FolderStrategy = "AnyFolder" | "LeafOnly" | "TopLevelFirst";
export type WallpaperStyle = "Fill" | "Fit" | "Stretch" | "Center" | "Tile" | "Span";
export type Profile = "Work" | "Personal";
export type RotationState =
  | "Active"
  | "Paused"
  | "PausedFullscreen"
  | "PausedBattery"
  | "Disabled"
  | "NoImages";

export interface FolderExclusion {
  folder: string;
  recursive: boolean;
}

export interface AppSettings {
  folder_path: string;
  interval_minutes: number;
  auto_rotate: boolean;
  mode: RotationMode;
  random_mode: RandomMode;
  folder_strategy: FolderStrategy;
  max_folder_depth: number | null;
  wallpaper_style: WallpaperStyle;
  autostart: boolean;
  theme: string;
  pause_on_fullscreen: boolean;
  pause_on_battery: boolean;
  context_rules_enabled: boolean;
  work_folder: string | null;
  personal_folder: string | null;
  work_days: boolean[];
  work_start_hour: number;
  work_end_hour: number;
  force_mode: Profile | null;
  /** Image IDs are 64-bit values sent as decimal strings. */
  excluded_images: string[];
  excluded_folders: FolderExclusion[];
}

export interface CurrentInfo {
  /** 64-bit image ID; kept as a string so JavaScript never rounds it. */
  image_id: string;
  path: string;
  file_name: string;
  folder: string;
  applied_at: number;
  mode: RotationMode;
  strategy: FolderStrategy | null;
}

export interface LibrarySummary {
  root: string;
  image_count: number;
  folder_count: number;
  excluded_image_count: number;
  issues: string[];
  scanned_at: number;
  missing_root: boolean;
  is_empty: boolean;
}

export interface StatusSnapshot {
  current: CurrentInfo | null;
  rotation_state: RotationState;
  next_change_at: number | null;
  active_profile: string | null;
  last_error: string | null;
  library: LibrarySummary;
}

export type ImageSort = "Name" | "Recent";

export interface ImageQuery {
  search?: string | null;
  folder?: string | null;
  recursive?: boolean;
  sort?: ImageSort;
  only_excluded?: boolean;
  limit?: number;
  offset?: number;
}

export interface ImageItem {
  image_id: string;
  file_name: string;
  folder: string;
  path: string;
  format: string;
  size: number;
  width: number | null;
  height: number | null;
  excluded: boolean;
  last_used_at: number | null;
  missing: boolean;
}

export interface ImagePage {
  total: number;
  items: ImageItem[];
}

export interface FolderSummary {
  folder: string;
  depth: number;
  image_count: number;
  total_count: number;
  excluded: boolean;
}

export interface HistoryEntry {
  id: number;
  image_id: string;
  path: string;
  file_name: string;
  folder: string;
  mode: RotationMode;
  strategy: FolderStrategy | null;
  applied_at: number;
  missing: boolean;
}
