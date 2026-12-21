<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  FolderOpen,
  RefreshCw,
  FileText,
  RotateCcw,
  Moon,
  Sun,
  Monitor,
} from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import { formatDateTime } from "../lib/format";
import type { FolderStrategy, RandomMode, RotationMode, WallpaperStyle } from "../lib/types";
import ConfirmDialog from "../components/ConfirmDialog.vue";
import Button from "../components/ui/Button.vue";
import Switch from "../components/ui/Switch.vue";
import Segmented from "../components/ui/Segmented.vue";
import SelectField from "../components/ui/SelectField.vue";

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

const intervalOptions = computed(() => [
  ...INTERVAL_PRESETS.map((preset) => ({
    value: String(preset),
    label:
      preset === 1
        ? "Every minute"
        : preset < 60
          ? `Every ${preset} minutes`
          : preset === 60
            ? "Every hour"
            : preset === 1440
              ? "Every 24 hours"
              : `Every ${preset / 60} hours`,
  })),
  { value: "custom", label: "Custom…" },
]);

const styleOptions = STYLES.map((style) => ({ value: style.value, label: style.label }));

const orderOptions = [
  { value: "Random", label: "Random" },
  { value: "Sequential", label: "Sequential" },
];

const randomModeOptions = [
  { value: "Global", label: "Global" },
  { value: "Hierarchical", label: "Hierarchical" },
];

const strategyOptions = [
  { value: "AnyFolder", label: "Any folder" },
  { value: "LeafOnly", label: "Leaf folders only" },
  { value: "TopLevelFirst", label: "Top level first" },
];

const depthOptions = [
  { value: "unlimited", label: "Unlimited" },
  ...Array.from({ length: 10 }, (_, index) => ({
    value: String(index + 1),
    label: `${index + 1} ${index === 0 ? "level" : "levels"}`,
  })),
];

const themeOptions = [
  { value: "dark", label: "Dark", icon: Moon },
  { value: "light", label: "Light", icon: Sun },
  { value: "system", label: "System", icon: Monitor },
];

const intervalModel = computed({
  get: () => (customInterval.value ? "custom" : String(settings.value?.interval_minutes ?? 15)),
  set: (value: string) => onPresetChange(value),
});
const orderModel = computed({
  get: () => settings.value?.mode ?? "Random",
  set: (value: string) => onModeChange(value as RotationMode),
});
const randomModeModel = computed({
  get: () => settings.value?.random_mode ?? "Global",
  set: (value: string) => onRandomModeChange(value as RandomMode),
});
const strategyModel = computed({
  get: () => settings.value?.folder_strategy ?? "AnyFolder",
  set: (value: string) => onStrategyChange(value as FolderStrategy),
});
const depthModel = computed({
  get: () =>
    settings.value?.max_folder_depth == null ? "unlimited" : String(settings.value.max_folder_depth),
  set: (value: string) => onDepthChange(value),
});
const styleModel = computed({
  get: () => settings.value?.wallpaper_style ?? "Fill",
  set: (value: string) => save({ wallpaper_style: value as WallpaperStyle }),
});
const themeModel = computed({
  get: () => settings.value?.theme ?? "dark",
  set: (value: string) => setTheme(value),
});

const orderHint = computed(() =>
  settings.value?.mode === "Sequential"
    ? "Applies images in sorted file order, then starts over."
    : "Picks images without repeats until the whole cycle is shown.",
);

const randomModeHint = computed(() =>
  settings.value?.random_mode === "Hierarchical"
    ? "Folders are chosen first, then an image inside. A folder with 1000 images has the same weight as a folder with 1."
    : "Every image has the same chance, no matter which folder it is in.",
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
    if (!INTERVAL_PRESETS.includes(value)) customInterval.value = true;
  },
);

function markSaved() {
  saved.value = true;
  if (savedTimer) window.clearTimeout(savedTimer);
  savedTimer = window.setTimeout(() => (saved.value = false), 1800);
}

async function save(patch: Parameters<typeof updateSettings>[0] = {}) {
  saving.value = true;
  error.value = "";
  intervalError.value = "";
  try {
    await updateSettings(patch);
    markSaved();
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
    markSaved();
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

async function confirmResetCycle() {
  confirmReset.value = false;
  error.value = "";
  try {
    await api.resetShuffleCycle();
    markSaved();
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
  <div v-if="settings" class="h-full overflow-y-auto">
    <div class="mx-auto flex w-full max-w-[760px] flex-col gap-5 px-7 pb-10 pt-6">
      <header class="flex items-end justify-between gap-3">
        <div>
          <h1 class="font-display text-[28px] font-semibold leading-tight tracking-[-0.025em]">
            Settings
          </h1>
          <p class="mt-1 text-[13px] text-muted">Changes are saved automatically.</p>
        </div>
        <Transition
          enter-active-class="transition-opacity duration-150"
          enter-from-class="opacity-0"
          leave-active-class="transition-opacity duration-300"
          leave-to-class="opacity-0"
        >
          <span v-if="saved" class="pb-1 text-[13px] font-medium text-success">Saved</span>
        </Transition>
      </header>

      <div v-if="error" class="alert-danger break-all">{{ error }}</div>

      <!-- Wallpaper folder -->
      <section class="panel flex flex-col gap-5 p-6">
        <h2 class="font-display text-[17px] font-semibold tracking-[-0.015em]">
          Wallpaper folder
        </h2>
        <div class="flex flex-wrap gap-2">
          <input
            type="text"
            readonly
            :value="settings.folder_path || 'No folder selected'"
            :title="settings.folder_path"
            aria-label="Wallpaper folder"
            class="field min-w-[220px] flex-1 text-muted"
          />
          <Button variant="primary" @click="chooseFolder">
            <FolderOpen class="h-4 w-4" />
            Choose folder
          </Button>
          <Button variant="secondary" @click="rescan">
            <RefreshCw class="h-4 w-4" />
            Rescan
          </Button>
        </div>

        <div class="grid grid-cols-3 divide-x divide-line/70 rounded-[14px] bg-bg px-1 py-3.5 ring-1 ring-line/70">
          <div class="px-4">
            <div class="font-display text-[22px] font-semibold leading-none tabular-nums">
              {{ summary?.image_count ?? 0 }}
            </div>
            <div class="mt-1.5 text-xs text-muted">Images</div>
          </div>
          <div class="px-4">
            <div class="font-display text-[22px] font-semibold leading-none tabular-nums">
              {{ summary?.folder_count ?? 0 }}
            </div>
            <div class="mt-1.5 text-xs text-muted">Folders</div>
          </div>
          <div class="min-w-0 px-4">
            <div class="truncate text-[13px] font-medium leading-[22px]">
              {{ summary?.scanned_at ? formatDateTime(summary.scanned_at) : "—" }}
            </div>
            <div class="mt-1.5 text-xs text-muted">Last scanned</div>
          </div>
        </div>

        <ul v-if="summary?.issues.length" class="space-y-1 text-xs text-warning">
          <li v-for="(issue, index) in summary.issues" :key="index">{{ issue }}</li>
        </ul>
      </section>

      <!-- Rotation -->
      <section class="panel flex flex-col gap-5 p-6">
        <h2 class="font-display text-[17px] font-semibold tracking-[-0.015em]">Rotation</h2>

        <div class="flex items-center justify-between gap-4">
          <div>
            <div class="text-sm font-medium">Automatic rotation</div>
            <div class="mt-0.5 text-[13px] text-muted">
              Turn off to keep the current wallpaper.
            </div>
          </div>
          <Switch
            :model-value="settings.auto_rotate"
            aria-label="Automatic rotation"
            @update:model-value="(value) => save({ auto_rotate: value })"
          />
        </div>

        <div class="border-t border-line/70 pt-5">
          <div class="field-label">Change interval</div>
          <div class="flex flex-wrap items-center gap-2">
            <div class="w-[190px]">
              <SelectField
                v-model="intervalModel"
                :options="intervalOptions"
                aria-label="Change interval"
              />
            </div>
            <template v-if="customInterval">
              <input
                v-model.number="customValue"
                type="number"
                min="1"
                max="1440"
                aria-label="Custom interval in minutes"
                class="field w-24 text-center tabular-nums"
                @keyup.enter="applyCustomInterval"
              />
              <span class="text-xs text-muted">minutes (1–1440)</span>
              <Button variant="secondary" size="sm" @click="applyCustomInterval">Apply</Button>
            </template>
          </div>
          <p v-if="intervalError" class="mt-1.5 text-xs text-danger">{{ intervalError }}</p>
        </div>

        <div class="border-t border-line/70 pt-5">
          <div class="field-label">Rotation order</div>
          <Segmented v-model="orderModel" :options="orderOptions" aria-label="Rotation order" />
          <p class="mt-2 text-xs leading-relaxed text-muted">{{ orderHint }}</p>
        </div>

        <template v-if="settings.mode === 'Random'">
          <div class="border-t border-line/70 pt-5">
            <div class="field-label">Random mode</div>
            <Segmented
              v-model="randomModeModel"
              :options="randomModeOptions"
              aria-label="Random mode"
            />
            <p class="mt-2 text-xs leading-relaxed text-muted">{{ randomModeHint }}</p>
          </div>
        </template>

        <div
          v-if="settings.mode === 'Random' && settings.random_mode === 'Hierarchical'"
          class="grid grid-cols-2 gap-4 border-t border-line/70 pt-5"
        >
          <div>
            <div class="field-label">Folder strategy</div>
            <SelectField
              v-model="strategyModel"
              :options="strategyOptions"
              aria-label="Folder strategy"
            />
          </div>
          <div>
            <div class="field-label">Maximum folder depth</div>
            <SelectField
              v-model="depthModel"
              :options="depthOptions"
              aria-label="Maximum folder depth"
            />
          </div>
        </div>
      </section>

      <!-- Appearance -->
      <section class="panel flex flex-col gap-5 p-6">
        <h2 class="font-display text-[17px] font-semibold tracking-[-0.015em]">Appearance</h2>
        <div>
          <div class="field-label">Wallpaper fit style</div>
          <SelectField
            v-model="styleModel"
            :options="styleOptions"
            aria-label="Wallpaper fit style"
          />
          <p class="mt-2 text-xs leading-relaxed text-muted">{{ styleHint }}</p>
        </div>
        <div class="border-t border-line/70 pt-5">
          <div class="field-label">Theme</div>
          <Segmented v-model="themeModel" :options="themeOptions" aria-label="Theme" />
        </div>
      </section>

      <!-- Windows -->
      <section class="panel flex flex-col p-6">
        <h2 class="font-display text-[17px] font-semibold tracking-[-0.015em]">Windows</h2>
        <div class="mt-2 divide-y divide-line/70">
          <div class="flex items-center justify-between gap-4 py-4">
            <div>
              <div class="text-sm font-medium">Start with Windows</div>
              <div class="mt-0.5 text-[13px] text-muted">
                Start WallShift hidden in the tray when you sign in.
              </div>
            </div>
            <Switch
              :model-value="settings.autostart"
              aria-label="Start with Windows"
              @update:model-value="(value) => save({ autostart: value })"
            />
          </div>
          <div class="flex items-center justify-between gap-4 py-4">
            <div>
              <div class="text-sm font-medium">Pause on fullscreen apps</div>
              <div class="mt-0.5 text-[13px] text-muted">
                Skip changes while a game or video plays in fullscreen.
              </div>
            </div>
            <Switch
              :model-value="settings.pause_on_fullscreen"
              aria-label="Pause on fullscreen apps"
              @update:model-value="(value) => save({ pause_on_fullscreen: value })"
            />
          </div>
          <div class="flex items-center justify-between gap-4 py-4">
            <div>
              <div class="text-sm font-medium">Pause on battery</div>
              <div class="mt-0.5 text-[13px] text-muted">
                Skip changes while this PC runs on battery.
              </div>
            </div>
            <Switch
              :model-value="settings.pause_on_battery"
              aria-label="Pause on battery"
              @update:model-value="(value) => save({ pause_on_battery: value })"
            />
          </div>
        </div>
      </section>

      <!-- Shuffle cycle + maintenance -->
      <section class="panel flex flex-col p-6">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="min-w-0 flex-1">
            <div class="text-sm font-medium">Shuffle cycle</div>
            <div class="mt-0.5 text-[13px] text-muted">
              Reset both random modes so their no-repeat cycle starts again.
            </div>
          </div>
          <Button variant="secondary" @click="confirmReset = true">
            <RotateCcw class="h-4 w-4" />
            Reset shuffle cycle
          </Button>
        </div>
        <div class="mt-5 flex flex-wrap items-center justify-between gap-4 border-t border-line/70 pt-5">
          <div class="min-w-0 flex-1">
            <div class="text-sm font-medium">Log file</div>
            <div class="mt-0.5 truncate text-[13px] text-muted" :title="logPath">
              {{ logPath ? `Log file: ${logPath}` : "Errors and events are written to a log file." }}
            </div>
          </div>
          <Button variant="secondary" @click="openLog">
            <FileText class="h-4 w-4" />
            Open log file
          </Button>
        </div>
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
  </div>
  <div v-else class="flex h-full items-center justify-center text-sm text-muted">
    Loading settings…
  </div>
</template>
