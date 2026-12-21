import { reactive } from "vue";
import * as api from "./api";
import type { AppSettings, LibrarySummary, StatusSnapshot } from "./types";

export type ViewName = "dashboard" | "collection" | "history" | "profiles" | "settings";

interface AppStore {
  settings: AppSettings | null;
  status: StatusSnapshot | null;
  summary: LibrarySummary | null;
  activeView: ViewName;
}

const state = reactive<AppStore>({
  settings: null,
  status: null,
  summary: null,
  activeView: "dashboard",
});

function setStatus(snapshot: StatusSnapshot) {
  state.status = snapshot;
  state.summary = snapshot.library;
}

/** One shared reactive store fed by commands and `state-changed` events. */
export function useAppState() {
  function setView(view: ViewName) {
    state.activeView = view;
  }

  async function loadSettings() {
    state.settings = await api.getSettings();
  }

  async function refreshStatus() {
    setStatus(await api.getStatus());
  }

  async function refreshSummary() {
    state.summary = await api.getLibrarySummary();
  }

  /** Called by the `state-changed` listener registered in App.vue. */
  function applyStatus(snapshot: StatusSnapshot) {
    setStatus(snapshot);
  }

  async function updateSettings(patch: Partial<AppSettings>, save = true): Promise<LibrarySummary | null> {
    if (!state.settings) return null;
    state.settings = { ...state.settings, ...patch };
    if (!save) return null;
    const summary = await api.saveSettings(state.settings);
    state.summary = summary;
    await refreshStatus();
    return summary;
  }

  async function rescan(): Promise<LibrarySummary> {
    const summary = await api.rescanLibrary();
    state.summary = summary;
    await refreshStatus();
    return summary;
  }

  const actions = {
    previous: api.previousWallpaper,
    next: api.nextWallpaper,
    changeNow: api.changeNow,
    setPaused: api.setPaused,
    rescan,
    selectFolder: api.selectFolder,
  };

  return {
    state,
    setView,
    loadSettings,
    refreshStatus,
    refreshSummary,
    applyStatus,
    updateSettings,
    actions,
  };
}
