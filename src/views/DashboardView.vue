<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  ChevronLeft,
  ChevronRight,
  Pause,
  Play,
  RefreshCw,
  FolderOpen,
  Zap,
} from "lucide-vue-next";
import { useAppState } from "../lib/store";
import { formatCountdown, imageUrl } from "../lib/format";
import * as api from "../lib/api";

const { state, refreshStatus, updateSettings, actions } = useAppState();

const now = ref(Math.floor(Date.now() / 1000));
const previewFailed = ref(false);
const busy = ref(false);
const error = ref("");

let timer: number | undefined;

function tick() {
  if (document.visibilityState !== "visible") return;
  now.value = Math.floor(Date.now() / 1000);
}

onMounted(() => {
  tick();
  timer = window.setInterval(tick, 1000);
  refreshStatus().catch(() => {});
});

onUnmounted(() => {
  if (timer) window.clearInterval(timer);
});

watch(
  () => state.status?.current?.image_id,
  () => {
    previewFailed.value = false;
  },
);

const current = computed(() => state.status?.current ?? null);
const summary = computed(() => state.summary);
const settings = computed(() => state.settings);
const rotation = computed(() => state.status?.rotation_state ?? "NoImages");
const isPaused = computed(() => rotation.value === "Paused");

const countdown = computed(() => {
  const next = state.status?.next_change_at;
  if (!next || rotation.value !== "Active") return null;
  return formatCountdown(next - now.value);
});

const modeSummary = computed(() => {
  const s = settings.value;
  if (!s) return "";
  if (s.mode === "Sequential") return "Sequential";
  if (s.random_mode === "Global") return "Random · Global";
  const strategy =
    s.folder_strategy === "AnyFolder"
      ? "Any folder"
      : s.folder_strategy === "LeafOnly"
        ? "Leaf folders only"
        : "Top-level category first";
  const depth = s.max_folder_depth ? ` · depth ${s.max_folder_depth}` : "";
  return `Random · Hierarchical · ${strategy}${depth}`;
});

const rotationLabel = computed(() => {
  switch (rotation.value) {
    case "Active":
      return "Active";
    case "Paused":
      return "Paused";
    case "PausedFullscreen":
      return "Paused (fullscreen)";
    case "PausedBattery":
      return "Paused (battery)";
    case "Disabled":
      return "Rotation off";
    case "NoImages":
      return "No wallpapers";
    default:
      return "";
  }
});

const rotationClass = computed(() => {
  if (rotation.value === "Active") return "bg-success/15 text-success";
  if (rotation.value.startsWith("Paused")) return "bg-warning/15 text-warning";
  return "bg-raised text-muted";
});

async function run(action: () => Promise<unknown>) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    await action();
    await refreshStatus();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

function chooseFolder() {
  return run(async () => {
    const folder = await api.selectFolder();
    if (folder) {
      await updateSettings({ folder_path: folder });
    }
  });
}

const hasFolder = computed(() => Boolean(settings.value?.folder_path));
const isEmpty = computed(() => !summary.value || summary.value.image_count === 0);
</script>

<template>
  <div class="mx-auto flex h-full w-full max-w-5xl flex-col gap-5 overflow-y-auto p-6 fade-in">
    <header class="flex items-center justify-between gap-4">
      <div>
        <h1 class="text-xl font-semibold tracking-tight">Dashboard</h1>
        <p class="mt-0.5 text-sm text-muted">
          {{ hasFolder ? summary?.root || settings?.folder_path : "No wallpaper folder chosen yet" }}
        </p>
      </div>
      <span
        class="rounded-full px-3 py-1 text-xs font-semibold"
        :class="rotationClass"
      >
        {{ rotationLabel }}
      </span>
    </header>

    <div
      v-if="state.status?.last_error || error"
      class="rounded-sm border border-danger/40 bg-danger/10 px-3 py-2 text-sm text-danger"
    >
      <span class="font-semibold">Last error: </span>
      <span class="break-all">{{ error || state.status?.last_error }}</span>
    </div>

    <!-- Empty states -->
    <div
      v-if="!hasFolder || isEmpty"
      class="flex flex-1 flex-col items-center justify-center gap-4 rounded-lg border border-dashed border-border bg-surface p-10 text-center"
    >
      <FolderOpen class="h-10 w-10 text-muted" />
      <template v-if="!hasFolder">
        <h2 class="text-lg font-semibold">Choose a wallpaper folder</h2>
        <p class="max-w-md text-sm text-muted">
          WallShift scans the folder and all its subfolders for JPG, JPEG, PNG, BMP, WebP and SVG
          images. Your files are never changed.
        </p>
      </template>
      <template v-else>
        <h2 class="text-lg font-semibold">No images found</h2>
        <p class="max-w-md text-sm text-muted">
          This folder has no supported images yet. Add some, or choose a different folder.
        </p>
        <p v-if="summary?.issues.length" class="max-w-md text-xs text-warning">
          {{ summary.issues.join(" · ") }}
        </p>
      </template>
      <div class="flex gap-2">
        <button
          type="button"
          class="inline-flex items-center gap-2 rounded-sm bg-accent px-4 py-2 text-sm font-semibold text-white hover:opacity-90 disabled:opacity-50"
          :disabled="busy"
          @click="chooseFolder"
        >
          <FolderOpen class="h-4 w-4" />
          Choose folder
        </button>
        <button
          v-if="hasFolder"
          type="button"
          class="inline-flex items-center gap-2 rounded-sm border border-border px-4 py-2 text-sm font-medium hover:bg-raised disabled:opacity-50"
          :disabled="busy"
          @click="run(() => actions.rescan())"
        >
          <RefreshCw class="h-4 w-4" />
          Rescan
        </button>
      </div>
    </div>

    <!-- Main content -->
    <template v-else>
      <section class="grid grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)] gap-5">
        <div class="overflow-hidden rounded-lg border border-border bg-surface p-3">
          <div
            v-if="current && !previewFailed"
            class="relative overflow-hidden rounded-sm bg-raised"
          >
            <img
              :src="imageUrl(current.image_id)"
              :alt="current.file_name"
              class="aspect-[16/9] w-full object-cover"
              draggable="false"
              @error="previewFailed = true"
            />
          </div>
          <div
            v-else
            class="flex aspect-[16/9] w-full items-center justify-center rounded-sm bg-raised text-sm text-muted"
          >
            {{ current ? "Preview not available" : "No wallpaper applied yet" }}
          </div>
          <div class="mt-3 px-1 pb-1">
            <div class="truncate text-sm font-semibold" :title="current?.path">
              {{ current?.file_name || "—" }}
            </div>
            <div class="mt-0.5 truncate text-xs text-muted">
              {{ current?.folder ? current.folder : current ? "Root folder" : "Press Change Now to apply a wallpaper" }}
            </div>
          </div>
        </div>

        <div class="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4">
          <div>
            <div class="text-[11px] font-semibold uppercase tracking-wider text-muted">
              Next change
            </div>
            <div class="mt-1 text-3xl font-semibold tabular-nums">
              {{ countdown ?? "—" }}
            </div>
            <div class="mt-1 text-xs text-muted">
              Every {{ settings?.interval_minutes ?? 15 }} min · {{ modeSummary }}
            </div>
          </div>

          <div class="grid grid-cols-2 gap-2 text-sm">
            <div class="rounded-sm bg-bg px-3 py-2">
              <div class="text-[11px] uppercase tracking-wider text-muted">Images</div>
              <div class="mt-0.5 font-semibold tabular-nums">{{ summary?.image_count ?? 0 }}</div>
            </div>
            <div class="rounded-sm bg-bg px-3 py-2">
              <div class="text-[11px] uppercase tracking-wider text-muted">Folders</div>
              <div class="mt-0.5 font-semibold tabular-nums">{{ summary?.folder_count ?? 0 }}</div>
            </div>
            <div class="rounded-sm bg-bg px-3 py-2">
              <div class="text-[11px] uppercase tracking-wider text-muted">Excluded</div>
              <div class="mt-0.5 font-semibold tabular-nums">
                {{ summary?.excluded_image_count ?? 0 }}
              </div>
            </div>
            <div class="rounded-sm bg-bg px-3 py-2">
              <div class="text-[11px] uppercase tracking-wider text-muted">Profile</div>
              <div class="mt-0.5 truncate font-semibold">
                {{ state.status?.active_profile || "Automatic" }}
              </div>
            </div>
          </div>

          <div class="mt-auto flex flex-col gap-2">
            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                class="inline-flex items-center justify-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm font-medium hover:bg-raised disabled:opacity-50"
                :disabled="busy"
                @click="run(() => actions.previous())"
              >
                <ChevronLeft class="h-4 w-4" />
                Previous
              </button>
              <button
                type="button"
                class="inline-flex items-center justify-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm font-medium hover:bg-raised disabled:opacity-50"
                :disabled="busy"
                @click="run(() => actions.next())"
              >
                Next
                <ChevronRight class="h-4 w-4" />
              </button>
            </div>
            <button
              type="button"
              class="inline-flex items-center justify-center gap-2 rounded-sm bg-accent px-3 py-2 text-sm font-semibold text-white hover:opacity-90 disabled:opacity-50"
              :disabled="busy"
              @click="run(() => actions.changeNow())"
            >
              <Zap class="h-4 w-4" />
              Change Now
            </button>
            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                class="inline-flex items-center justify-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm font-medium hover:bg-raised disabled:opacity-50"
                :disabled="busy"
                @click="run(() => actions.setPaused(!isPaused))"
              >
                <component :is="isPaused ? Play : Pause" class="h-4 w-4" />
                {{ isPaused ? "Resume" : "Pause" }}
              </button>
              <button
                type="button"
                class="inline-flex items-center justify-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm font-medium hover:bg-raised disabled:opacity-50"
                :disabled="busy"
                @click="run(() => actions.rescan())"
              >
                <RefreshCw class="h-4 w-4" />
                Rescan
              </button>
            </div>
          </div>
        </div>
      </section>

      <p v-if="summary?.issues.length" class="text-xs text-warning">
        {{ summary.issues.join(" · ") }}
      </p>
    </template>
  </div>
</template>
