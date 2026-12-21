<script setup lang="ts">
import { onMounted, onUnmounted, onErrorCaptured, watchEffect } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Sidebar from "./components/Sidebar.vue";
import DashboardView from "./views/DashboardView.vue";
import CollectionView from "./views/CollectionView.vue";
import HistoryView from "./views/HistoryView.vue";
import ProfilesView from "./views/ProfilesView.vue";
import SettingsView from "./views/SettingsView.vue";
import { useAppState } from "./lib/store";
import { logError } from "./lib/api";
import type { StatusSnapshot } from "./lib/types";

const { state, loadSettings, applyStatus } = useAppState();

let unlisten: UnlistenFn | undefined;
let mediaQuery: MediaQueryList | undefined;

function applyTheme(theme: string | undefined) {
  const systemDark =
    mediaQuery?.matches ?? window.matchMedia("(prefers-color-scheme: dark)").matches;
  const dark = theme === "dark" || ((!theme || theme === "system") && systemDark);
  document.documentElement.classList.toggle("light", !dark);
  document.documentElement.classList.toggle("dark", dark);
}

function onSystemThemeChange() {
  applyTheme(state.settings?.theme);
}

watchEffect(() => applyTheme(state.settings?.theme));

onErrorCaptured((err) => {
  console.error("Vue Error Captured:", err);
  logError(String(err)).catch(() => {});
  return false;
});

function onWindowError(event: ErrorEvent) {
  logError(String(event.error ?? event.message)).catch(() => {});
}
function onUnhandledRejection(event: PromiseRejectionEvent) {
  logError(String(event.reason)).catch(() => {});
}

window.addEventListener("error", onWindowError);
window.addEventListener("unhandledrejection", onUnhandledRejection);

onMounted(async () => {
  mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
  mediaQuery.addEventListener?.("change", onSystemThemeChange);
  try {
    await loadSettings();
  } catch (err) {
    logError(`could not load settings: ${err}`).catch(() => {});
  }
  try {
    unlisten = await listen<StatusSnapshot>("state-changed", (event) => {
      applyStatus(event.payload);
    });
  } catch (err) {
    console.error("could not listen for state changes", err);
  }
});

onUnmounted(() => {
  unlisten?.();
  mediaQuery?.removeEventListener?.("change", onSystemThemeChange);
  window.removeEventListener("error", onWindowError);
  window.removeEventListener("unhandledrejection", onUnhandledRejection);
});
</script>

<template>
  <div class="flex h-screen w-screen overflow-hidden bg-bg text-text">
    <Sidebar />
    <main class="relative min-w-0 flex-1 overflow-hidden">
      <div
        v-if="state.status?.last_error && state.activeView !== 'dashboard'"
        class="absolute inset-x-0 top-0 z-20 border-b border-danger/40 bg-danger/10 px-4 py-2 text-xs text-danger"
      >
        {{ state.status.last_error }}
      </div>
      <DashboardView v-if="state.activeView === 'dashboard'" />
      <CollectionView v-else-if="state.activeView === 'collection'" />
      <HistoryView v-else-if="state.activeView === 'history'" />
      <ProfilesView v-else-if="state.activeView === 'profiles'" />
      <SettingsView v-else-if="state.activeView === 'settings'" />
    </main>
  </div>
</template>
