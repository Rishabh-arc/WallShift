<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { FolderOpen, RefreshCw, FileText, RotateCcw } from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import { formatDateTime } from "../lib/format";
import type { FolderStrategy, RandomMode, RotationMode, WallpaperStyle } from "../lib/types";
import ConfirmDialog from "../components/ConfirmDialog.vue";

const { state, loadSettings, refreshStatus, updateSettings, actions } = useAppState();

const INTERVAL_PRESETS = [1, 5, 10, 15, 30, 45, 60, 120, 180, 360, 720, 1440];
const STYLES: { value: WallpaperStyle; label: string; hint: string }[] = [
  { value: "Fill", label: "Fill", hint: "Crop to fill the screen and keep proportions." },
  { value: "Fit", label: "Fit", hint: "Show the whole image with empty bars if needed." },
  { value: "Stretch", label: "Stretch", hint: "Force the image to the screen size." },
  { value: "Center", label: "Center", hint: "Show at original size in the middle of the screen." },
  { value: "Tile", label: "Tile", hint: "Repeat the image across the screen." },
  { value: "Span", label: "Span", hint: "Spread one image across all monitors." },
];

const customInterval = ref(false);
const customValue = ref(15);
const intervalError = ref("");
const saving = ref(false);
const saved = ref(false);
const error = ref("");
const logPath = ref("");
const confirmReset = ref(false);
let savedTimer: number | undefined;

const settings = computed(() => state.settings);
const summary = computed(() => state.summary);
const styleHint = computed(
  () => STYLES.find((s) => s.value === settings.value?.wallpaper_style)?.hint ?? "",
);

onMounted(async () => {
  if (!state.settings) await loadSettings().catch(() => {});
  if (!state.status) await refreshStatus().catch(() => {});
  if (settings.value) {
    customInterval.value = !INTERVAL_PRESETS.includes(settings.value.interval_minutes);
    customValue.value = settings.value.interval_minutes;
  }
});

onUnmounted(() => {
  if (savedTimer) window.clearTimeout(savedTimer);
});

watch(
  () => settings.value?.interval_minutes,
  (value) => {
    if (value === undefined) return;
    customValue.value = value;
  },
);

async function save(patch: Parameters<typeof updateSettings>[0] = {}) {
  saving.value = true;
  error.value = "";
  intervalError.value = "";
  try {
    await updateSettings(patch);
    saved.value = true;
    if (savedTimer) window.clearTimeout(savedTimer);
    savedTimer = window.setTimeout(() => (saved.value = false), 1500);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    saving.value = false;
  }
}

async function chooseFolder() {
  error.value = "";
  try {
    const folder = await actions.selectFolder();
    if (folder) await save({ folder_path: folder });
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function rescan() {
  error.value = "";
  try {
    await actions.rescan();
    saved.value = true;
    if (savedTimer) window.clearTimeout(savedTimer);
    savedTimer = window.setTimeout(() => (saved.value = false), 1500);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

function onPresetChange(raw: string) {
  if (raw === "custom") {
    customInterval.value = true;
    return;
  }
  customInterval.value = false;
  save({ interval_minutes: Number(raw) });
}

function applyCustomInterval() {
  const value = Math.round(Number(customValue.value));
  if (!Number.isFinite(value) || value < 1 || value > 1440) {
    intervalError.value = "Enter a whole number between 1 and 1440.";
    return;
  }
  save({ interval_minutes: value });
}

function onModeChange(value: RotationMode) {
  save({ mode: value });
}

function onRandomModeChange(value: RandomMode) {
  save({ random_mode: value });
}

function onStrategyChange(value: FolderStrategy) {
  save({ folder_strategy: value });
}

function onDepthChange(raw: string) {
  save({ max_folder_depth: raw === "unlimited" ? null : Number(raw) });
}

function setTheme(theme: string) {
  save({ theme });
}

async function rescanNow() {
  await rescan();
}

async function confirmResetCycle() {
  confirmReset.value = false;
  error.value = "";
  try {
    await api.resetShuffleCycle();
    saved.value = true;
    if (savedTimer) window.clearTimeout(savedTimer);
    savedTimer = window.setTimeout(() => (saved.value = false), 1500);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function openLog() {
  error.value = "";
  try {
    logPath.value = await api.openLogFile();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}
</script>

<template>
  <div v-if="settings" class="mx-auto flex h-full w-full max-w-3xl flex-col gap-4 overflow-y-auto p-6 fade-in">
    <header class="flex items-center justify-between gap-3">
      <div>
        <h1 class="text-xl font-semibold tracking-tight">Settings</h1>
        <p class="mt-0.5 text-sm text-muted">Changes are saved automatically.</p>
      </div>
      <span v-if="saved" class="text-sm font-medium text-success">Saved</span>
    </header>

    <div v-if="error" class="rounded-sm border border-danger/40 bg-danger/10 px-3 py-2 text-sm text-danger">
      {{ error }}
    </div>

    <!-- Folder -->
    <section class="space-y-3 rounded-lg border border-border bg-surface p-4">
      <h2 class="text-sm font-semibold">Folder</h2>
      <div class="flex gap-2">
        <input
          type="text"
          readonly
          :value="settings.folder_path || 'No folder selected'"
          class="min-w-0 flex-1 rounded-sm border border-border bg-bg px-3 py-2 text-sm"
        />
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-sm bg-accent px-3 py-2 text-sm font-semibold text-white hover:opacity-90"
          @click="chooseFolder"
        >
          <FolderOpen class="h-4 w-4" />
          Choose folder
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised"
          @click="rescanNow"
        >
          <RefreshCw class="h-4 w-4" />
          Rescan
        </button>
      </div>
      <div class="grid grid-cols-3 gap-2 text-xs">
        <div class="rounded-sm bg-bg px-3 py-2">
          <div class="text-muted">Images</div>
          <div class="mt-0.5 text-sm font-semibold tabular-nums">{{ summary?.image_count ?? 0 }}</div>
        </div>
        <div class="rounded-sm bg-bg px-3 py-2">
          <div class="text-muted">Folders</div>
          <div class="mt-0.5 text-sm font-semibold tabular-nums">{{ summary?.folder_count ?? 0 }}</div>
        </div>
        <div class="rounded-sm bg-bg px-3 py-2">
          <div class="text-muted">Last scanned</div>
          <div class="mt-0.5 text-sm font-semibold">
            {{ summary?.scanned_at ? formatDateTime(summary.scanned_at) : "—" }}
          </div>
        </div>
      </div>
      <ul v-if="summary?.issues.length" class="space-y-1 text-xs text-warning">
        <li v-for="(issue, index) in summary.issues" :key="index">• {{ issue }}</li>
      </ul>
    </section>

    <!-- Rotation -->
    <section class="space-y-4 rounded-lg border border-border bg-surface p-4">
      <h2 class="text-sm font-semibold">Rotation</h2>

      <div class="flex items-center justify-between">
        <div>
          <div class="text-sm">Automatic rotation</div>
          <div class="text-xs text-muted">Turn off to keep the current wallpaper.</div>
        </div>
        <button
          type="button"
          role="switch"
          :aria-checked="settings.auto_rotate"
          class="relative h-6 w-11 shrink-0 rounded-full transition-colors"
          :class="settings.auto_rotate ? 'bg-accent' : 'bg-raised'"
          @click="save({ auto_rotate: !settings.auto_rotate })"
        >
          <span
            class="absolute top-0.5 h-5 w-5 rounded-full bg-white transition-all"
            :class="settings.auto_rotate ? 'left-[22px]' : 'left-0.5'"
          />
        </button>
      </div>

      <div>
        <label class="mb-1 block text-xs font-medium text-muted">Change interval</label>
        <div class="flex flex-wrap items-center gap-2">
          <select
            :value="customInterval ? 'custom' : String(settings.interval_minutes)"
            class="rounded-sm border border-border bg-bg px-2 py-1.5 text-sm"
            @change="onPresetChange(($event.target as HTMLSelectElement).value)"
          >
            <option v-for="preset in INTERVAL_PRESETS" :key="preset" :value="String(preset)">
              {{ preset === 1 ? "Every minute" : preset < 60 ? `Every ${preset} minutes` : preset === 60 ? "Every hour" : preset === 1440 ? "Every 24 hours" : `Every ${preset / 60} hours` }}
            </option>
            <option value="custom">Custom…</option>
          </select>
          <template v-if="customInterval">
            <input
              v-model.number="customValue"
              type="number"
              min="1"
              max="1440"
              class="w-24 rounded-sm border border-border bg-bg px-2 py-1.5 text-sm"
              @keyup.enter="applyCustomInterval"
            />
            <span class="text-xs text-muted">minutes (1–1440)</span>
            <button
              type="button"
              class="rounded-sm border border-border px-3 py-1.5 text-sm hover:bg-raised"
              @click="applyCustomInterval"
            >
              Apply
            </button>
          </template>
        </div>
        <p v-if="intervalError" class="mt-1 text-xs text-danger">{{ intervalError }}</p>
      </div>

      <div>
        <label class="mb-1 block text-xs font-medium text-muted">Rotation order</label>
        <div class="flex gap-2">
          <button
            v-for="mode in (['Random', 'Sequential'] as RotationMode[])"
            :key="mode"
            type="button"
            class="rounded-sm border px-3 py-1.5 text-sm"
            :class="settings.mode === mode ? 'border-accent bg-accent/15 text-accent' : 'border-border text-muted hover:bg-raised'"
            @click="onModeChange(mode)"
          >
            {{ mode }}
          </button>
        </div>
      </div>

      <template v-if="settings.mode === 'Random'">
        <div>
          <label class="mb-1 block text-xs font-medium text-muted">Random mode</label>
          <div class="flex gap-2">
            <button
              type="button"
              class="rounded-sm border px-3 py-1.5 text-sm"
              :class="settings.random_mode === 'Global' ? 'border-accent bg-accent/15 text-accent' : 'border-border text-muted hover:bg-raised'"
              @click="onRandomModeChange('Global')"
            >
              Global
            </button>
            <button
              type="button"
              class="rounded-sm border px-3 py-1.5 text-sm"
              :class="settings.random_mode === 'Hierarchical' ? 'border-accent bg-accent/15 text-accent' : 'border-border text-muted hover:bg-raised'"
              @click="onRandomModeChange('Hierarchical')"
            >
              Hierarchical
            </button>
          </div>
          <p class="mt-1 text-xs text-muted">
            {{
              settings.random_mode === "Global"
                ? "Every image has the same chance. No image repeats until all are shown."
                : "Folders are chosen first, then an image inside. A folder with 1000 images has the same weight as a folder with 1."
            }}
          </p>
        </div>

        <template v-if="settings.random_mode === 'Hierarchical'">
          <div>
            <label class="mb-1 block text-xs font-medium text-muted">Folder strategy</label>
            <select
              :value="settings.folder_strategy"
              class="w-full rounded-sm border border-border bg-bg px-2 py-1.5 text-sm"
              @change="onStrategyChange(($event.target as HTMLSelectElement).value as FolderStrategy)"
            >
              <option value="AnyFolder">Any folder</option>
              <option value="LeafOnly">Leaf folders only</option>
              <option value="TopLevelFirst">Top-level category first</option>
            </select>
          </div>
          <div>
            <label class="mb-1 block text-xs font-medium text-muted">Maximum folder depth</label>
            <select
              :value="settings.max_folder_depth === null ? 'unlimited' : String(settings.max_folder_depth)"
              class="w-full rounded-sm border border-border bg-bg px-2 py-1.5 text-sm"
              @change="onDepthChange(($event.target as HTMLSelectElement).value)"
            >
              <option value="unlimited">Unlimited</option>
              <option v-for="depth in 10" :key="depth" :value="String(depth)">
                {{ depth }} {{ depth === 1 ? "level" : "levels" }}
              </option>
            </select>
          </div>
        </template>
      </template>
    </section>

    <!-- Appearance -->
    <section class="space-y-4 rounded-lg border border-border bg-surface p-4">
      <h2 class="text-sm font-semibold">Appearance</h2>
      <div>
        <label class="mb-1 block text-xs font-medium text-muted">Wallpaper fit style</label>
        <select
          :value="settings.wallpaper_style"
          class="w-full rounded-sm border border-border bg-bg px-2 py-1.5 text-sm"
          @change="save({ wallpaper_style: ($event.target as HTMLSelectElement).value as WallpaperStyle })"
        >
          <option v-for="style in STYLES" :key="style.value" :value="style.value">
            {{ style.label }}
          </option>
        </select>
        <p class="mt-1 text-xs text-muted">{{ styleHint }}</p>
      </div>
      <div>
        <label class="mb-1 block text-xs font-medium text-muted">Theme</label>
        <div class="flex gap-2">
          <button
            v-for="theme in ['dark', 'light', 'system']"
            :key="theme"
            type="button"
            class="rounded-sm border px-3 py-1.5 text-sm capitalize"
            :class="settings.theme === theme ? 'border-accent bg-accent/15 text-accent' : 'border-border text-muted hover:bg-raised'"
            @click="setTheme(theme)"
          >
            {{ theme }}
          </button>
        </div>
      </div>
    </section>

    <!-- Windows -->
    <section class="flex items-center justify-between rounded-lg border border-border bg-surface p-4">
      <div>
        <div class="text-sm">Start with Windows</div>
        <div class="text-xs text-muted">Start WallShift hidden in the tray when you sign in.</div>
      </div>
      <button
        type="button"
        role="switch"
        :aria-checked="settings.autostart"
        class="relative h-6 w-11 shrink-0 rounded-full transition-colors"
        :class="settings.autostart ? 'bg-accent' : 'bg-raised'"
        @click="save({ autostart: !settings.autostart })"
      >
        <span
          class="absolute top-0.5 h-5 w-5 rounded-full bg-white transition-all"
          :class="settings.autostart ? 'left-[22px]' : 'left-0.5'"
        />
      </button>
    </section>

    <!-- Pausing -->
    <section class="space-y-3 rounded-lg border border-border bg-surface p-4">
      <h2 class="text-sm font-semibold">Pausing</h2>
      <label class="flex items-center justify-between gap-3 text-sm">
        <span>Pause on fullscreen apps</span>
        <input
          type="checkbox"
          :checked="settings.pause_on_fullscreen"
          class="h-4 w-4 accent-accent"
          @change="save({ pause_on_fullscreen: ($event.target as HTMLInputElement).checked })"
        />
      </label>
      <label class="flex items-center justify-between gap-3 text-sm">
        <span>Pause while on battery</span>
        <input
          type="checkbox"
          :checked="settings.pause_on_battery"
          class="h-4 w-4 accent-accent"
          @change="save({ pause_on_battery: ($event.target as HTMLInputElement).checked })"
        />
      </label>
    </section>

    <!-- Shuffle cycle -->
    <section class="flex items-center justify-between gap-3 rounded-lg border border-border bg-surface p-4">
      <div>
        <div class="text-sm font-semibold">Shuffle cycle</div>
        <div class="mt-0.5 text-xs text-muted">
          Reset both random modes so their no-repeat cycle starts again.
        </div>
      </div>
      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised"
        @click="confirmReset = true"
      >
        <RotateCcw class="h-4 w-4" />
        Reset shuffle cycle
      </button>
    </section>

    <!-- Maintenance -->
    <section class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-surface p-4">
      <div class="min-w-0">
        <div class="text-sm font-semibold">Maintenance</div>
        <div class="mt-0.5 truncate text-xs text-muted">
          {{ logPath ? `Log file: ${logPath}` : "Errors and events are written to a log file." }}
        </div>
      </div>
      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised"
        @click="openLog"
      >
        <FileText class="h-4 w-4" />
        Open log file
      </button>
    </section>

    <ConfirmDialog
      :open="confirmReset"
      title="Reset shuffle cycle?"
      message="Both random modes forget which images were already shown and start a new cycle. The current wallpaper stays on the desktop."
      confirm-label="Reset cycle"
      danger
      @confirm="confirmResetCycle"
      @cancel="confirmReset = false"
    />
  </div>
  <div v-else class="flex h-full items-center justify-center text-sm text-muted">Loading settings…</div>
</template>
