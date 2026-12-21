<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  Briefcase,
  ChevronLeft,
  ChevronRight,
  FolderOpen,
  Image as ImageIcon,
  ImageOff,
  Pause,
  Play,
  RefreshCw,
  Zap,
} from "lucide-vue-next";
import { useAppState } from "../lib/store";
import { formatCountdown, imageUrl } from "../lib/format";
import * as api from "../lib/api";
import Button from "../components/ui/Button.vue";

const { state, refreshStatus, updateSettings, actions, setView } = useAppState();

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

const intervalProgress = computed(() => {
  const next = state.status?.next_change_at;
  if (!next || rotation.value !== "Active") return 0;
  const total = (settings.value?.interval_minutes ?? 15) * 60;
  if (total <= 0) return 0;
  return Math.min(1, Math.max(0, (next - now.value) / total));
});

const modeSummary = computed(() => {
  const s = settings.value;
  if (!s) return "";
  if (s.mode === "Sequential") return "Sequential";
  if (s.random_mode === "Global") return "Random, global";
  const strategy =
    s.folder_strategy === "AnyFolder"
      ? "Any folder"
      : s.folder_strategy === "LeafOnly"
        ? "Leaf folders"
        : "Top level first";
  const depth = s.max_folder_depth ? `, depth ${s.max_folder_depth}` : "";
  return `Random, hierarchical: ${strategy}${depth}`;
});

const rotationHint = computed(() => {
  switch (rotation.value) {
    case "Paused":
      return "Rotation is paused. Resume it to keep the schedule.";
    case "PausedFullscreen":
      return "Rotation pauses while a fullscreen app is open.";
    case "PausedBattery":
      return "Rotation pauses while this PC runs on battery.";
    case "Disabled":
      return "Automatic rotation is off in Settings.";
    case "NoImages":
      return "Add images to your folder to start rotation.";
    default:
      return "";
  }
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
  <div v-if="state.settings" class="h-full w-full overflow-y-auto">
    <!-- No folder chosen yet -->
    <div v-if="!hasFolder" class="flex min-h-full items-center justify-center px-7 py-8">
      <div class="grid w-full max-w-[980px] items-center gap-10 lg:grid-cols-[1.05fr_0.95fr]">
        <div class="rise">
          <h1
            class="font-display text-[46px] font-semibold leading-[1.03] tracking-[-0.035em] text-text"
          >
            Your desktop,<br />on rotation.
          </h1>
          <p class="mt-5 max-w-[430px] text-[15px] leading-relaxed text-muted">
            Choose a folder of wallpapers. WallShift rotates them on your schedule and leaves every
            file exactly as it is.
          </p>
          <div class="mt-7">
            <Button variant="primary" size="lg" :disabled="busy" @click="chooseFolder">
              <FolderOpen class="h-4 w-4" />
              Choose folder
            </Button>
          </div>
          <p class="mt-4 text-xs text-muted">
            JPG, PNG, BMP, WebP and SVG · works fully offline
          </p>
          <p v-if="error" class="mt-4 text-[13px] text-danger">{{ error }}</p>
        </div>

        <!-- Decorative stack of framed prints -->
        <div class="relative hidden h-[330px] lg:block" aria-hidden="true">
          <div
            class="absolute left-[4%] top-[3%] h-[190px] w-[286px] -rotate-[8deg] overflow-hidden rounded-[18px] shadow-float ring-1 ring-white/10"
            style="background: linear-gradient(150deg, #3e5f92 0%, #1d2b42 55%, #121924 100%)"
          >
            <div class="absolute right-8 top-7 h-10 w-10 rounded-full bg-[#ffd58a]/85" />
            <div
              class="absolute inset-x-0 bottom-0 h-[52%]"
              style="background: linear-gradient(165deg, #2a3d5a 0%, #182338 70%)"
            />
          </div>
          <div
            class="absolute left-[30%] top-[17%] h-[196px] w-[292px] rotate-[4deg] overflow-hidden rounded-[18px] shadow-float ring-1 ring-white/10"
            style="background: linear-gradient(145deg, #6b3a55 0%, #3a2238 50%, #1f1626 100%)"
          >
            <div class="absolute left-8 top-8 h-14 w-14 rounded-full bg-[#ffc27a]/70 blur-[1px]" />
            <div
              class="absolute inset-x-0 bottom-0 h-[46%]"
              style="background: linear-gradient(170deg, #4a2a44 0%, #241726 75%)"
            />
          </div>
          <div
            class="absolute left-[12%] top-[42%] h-[200px] w-[300px] -rotate-[2deg] overflow-hidden rounded-[18px] shadow-float ring-1 ring-white/10"
            style="background: linear-gradient(140deg, #ffb23f 0%, #d9772a 48%, #7c3f24 100%)"
          >
            <div class="absolute left-7 top-6 h-11 w-11 rounded-full bg-[#fff2cf]/90" />
            <div
              class="absolute inset-x-0 bottom-0 h-[50%]"
              style="background: linear-gradient(160deg, #7a4326 0%, #2c1a15 85%)"
            />
          </div>
        </div>
      </div>
    </div>

    <!-- Folder chosen but no images -->
    <div
      v-else-if="isEmpty"
      class="flex min-h-full items-center justify-center px-7 py-8"
    >
      <div class="panel rise flex w-full max-w-[560px] flex-col items-center gap-4 px-8 py-10 text-center">
        <div
          class="flex h-14 w-14 items-center justify-center rounded-2xl bg-raised text-muted ring-1 ring-line"
        >
          <FolderOpen class="h-6 w-6" />
        </div>
        <h1 class="font-display text-[26px] font-semibold tracking-[-0.02em]">No images found</h1>
        <p class="max-w-[400px] text-sm leading-relaxed text-muted">
          This folder has no supported images yet. Add some, or choose a different folder.
        </p>
        <p class="max-w-full break-all text-xs text-muted">{{ settings?.folder_path }}</p>
        <ul v-if="summary?.issues.length" class="space-y-1 text-xs text-warning">
          <li v-for="(issue, index) in summary.issues" :key="index">{{ issue }}</li>
        </ul>
        <div class="mt-2 flex items-center gap-2">
          <Button variant="primary" :disabled="busy" @click="chooseFolder">
            <FolderOpen class="h-4 w-4" />
            Choose another folder
          </Button>
          <Button variant="secondary" :disabled="busy" @click="run(() => actions.rescan())">
            <RefreshCw class="h-4 w-4" :class="busy ? 'animate-spin' : ''" />
            Rescan
          </Button>
        </div>
        <p v-if="error" class="text-[13px] text-danger">{{ error }}</p>
      </div>
    </div>

    <!-- Main dashboard -->
    <div v-else class="mx-auto flex min-h-full w-full max-w-[1180px] flex-col gap-5 px-7 py-6">
      <header class="flex flex-wrap items-end justify-between gap-3">
        <div class="min-w-0">
          <h1 class="font-display text-[28px] font-semibold leading-tight tracking-[-0.025em]">
            On your desktop
          </h1>
          <p class="mt-1 truncate text-[13px] text-muted" :title="summary?.root || settings?.folder_path">
            {{ summary?.root || settings?.folder_path }}
          </p>
        </div>
        <div class="flex items-center gap-1.5">
          <Button variant="ghost" size="sm" :disabled="busy" @click="run(() => actions.rescan())">
            <RefreshCw class="h-3.5 w-3.5" :class="busy ? 'animate-spin' : ''" />
            Rescan
          </Button>
          <Button variant="secondary" size="sm" @click="setView('collection')">
            <ImageIcon class="h-3.5 w-3.5" />
            Browse collection
          </Button>
        </div>
      </header>

      <div v-if="state.status?.last_error || error" class="alert-danger break-all">
        <span class="font-semibold">Last error: </span>
        <span>{{ error || state.status?.last_error }}</span>
      </div>

      <section class="grid min-h-0 flex-1 items-center gap-6 md:grid-cols-[minmax(0,1.55fr)_minmax(300px,0.9fr)]">
        <!-- Stage -->
        <div
          class="relative overflow-hidden rounded-xl bg-surface shadow-stage ring-1 ring-line"
        >
          <div v-if="current && !previewFailed" class="relative">
            <img
              :src="imageUrl(current.image_id)"
              :alt="current.file_name"
              class="aspect-[16/9] w-full object-cover"
              draggable="false"
              @error="previewFailed = true"
            />
            <div
              class="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/80 via-black/35 to-transparent p-5 pt-20"
            >
              <div
                class="truncate font-display text-[18px] font-semibold text-white"
                :title="current.path"
              >
                {{ current.file_name }}
              </div>
              <div class="mt-0.5 truncate text-xs text-white/65" :title="current.folder">
                {{ current.folder || "Root folder" }}
              </div>
            </div>
          </div>
          <div
            v-else
            class="flex aspect-[16/9] w-full flex-col items-center justify-center gap-3 px-8 text-center"
          >
            <div
              class="flex h-14 w-14 items-center justify-center rounded-2xl bg-raised text-muted ring-1 ring-line"
            >
              <ImageOff v-if="current" class="h-6 w-6" />
              <ImageIcon v-else class="h-6 w-6" />
            </div>
            <div>
              <p class="font-display text-[18px] font-semibold">
                {{ current ? "Preview not available" : "Nothing on the desktop yet" }}
              </p>
              <p class="mt-1 text-[13px] text-muted">
                {{
                  current
                    ? "The file could not be loaded. It may have moved or been deleted."
                    : "Press Change now to apply your first wallpaper."
                }}
              </p>
            </div>
          </div>
        </div>

        <!-- Console -->
        <div class="flex flex-col gap-4">
          <div class="panel flex flex-col gap-5 p-6">
            <div>
              <div class="text-[13px] font-medium text-muted">Next change</div>
              <div
                class="mt-1.5 font-display text-[52px] font-semibold leading-none tracking-[-0.03em] tabular-nums"
              >
                {{ countdown ?? "—" }}
              </div>
              <div class="mt-3 h-1 w-full overflow-hidden rounded-full bg-raised">
                <div
                  class="h-full rounded-full bg-accent transition-[width] duration-1000 ease-linear"
                  :style="{ width: `${Math.round(intervalProgress * 100)}%` }"
                />
              </div>
              <div class="mt-2.5 flex items-center justify-between gap-3 text-xs text-muted">
                <span class="shrink-0">Every {{ settings?.interval_minutes ?? 15 }} min</span>
                <span class="truncate text-right">{{ modeSummary }}</span>
              </div>
              <p v-if="rotationHint" class="mt-2 text-xs leading-relaxed text-muted">
                {{ rotationHint }}
              </p>
            </div>

            <div class="flex flex-col gap-2.5">
              <div class="grid grid-cols-3 gap-2">
                <button
                  type="button"
                  class="flex flex-col items-center gap-1 rounded-[12px] bg-raised py-2.5 text-[11px] font-medium text-muted ring-1 ring-line transition-colors duration-150 hover:text-text hover:ring-line-strong disabled:pointer-events-none disabled:opacity-45 kbd-focus"
                  :disabled="busy"
                  title="Apply the previous wallpaper"
                  @click="run(() => actions.previous())"
                >
                  <ChevronLeft class="h-4 w-4" />
                  Previous
                </button>
                <button
                  type="button"
                  class="flex flex-col items-center gap-1 rounded-[12px] py-2.5 text-[11px] font-medium ring-1 transition-colors duration-150 disabled:pointer-events-none disabled:opacity-45 kbd-focus"
                  :class="
                    isPaused
                      ? 'bg-accent/15 text-accent ring-accent/40 hover:bg-accent/20'
                      : 'bg-raised text-muted ring-line hover:text-text hover:ring-line-strong'
                  "
                  :disabled="busy"
                  :title="isPaused ? 'Resume rotation' : 'Pause rotation'"
                  @click="run(() => actions.setPaused(!isPaused))"
                >
                  <component :is="isPaused ? Play : Pause" class="h-4 w-4" />
                  {{ isPaused ? "Resume" : "Pause" }}
                </button>
                <button
                  type="button"
                  class="flex flex-col items-center gap-1 rounded-[12px] bg-raised py-2.5 text-[11px] font-medium text-muted ring-1 ring-line transition-colors duration-150 hover:text-text hover:ring-line-strong disabled:pointer-events-none disabled:opacity-45 kbd-focus"
                  :disabled="busy"
                  title="Apply the next wallpaper"
                  @click="run(() => actions.next())"
                >
                  <ChevronRight class="h-4 w-4" />
                  Next
                </button>
              </div>
              <Button
                variant="primary"
                size="lg"
                class="w-full"
                :disabled="busy"
                @click="run(() => actions.changeNow())"
              >
                <Zap class="h-4 w-4" />
                Change now
              </Button>
            </div>
          </div>

          <div class="panel grid grid-cols-3 divide-x divide-line/70 px-1 py-4">
            <div class="px-4">
              <div class="font-display text-[24px] font-semibold leading-none tabular-nums">
                {{ summary?.image_count ?? 0 }}
              </div>
              <div class="mt-1.5 text-xs text-muted">Images</div>
            </div>
            <div class="px-4">
              <div class="font-display text-[24px] font-semibold leading-none tabular-nums">
                {{ summary?.folder_count ?? 0 }}
              </div>
              <div class="mt-1.5 text-xs text-muted">Folders</div>
            </div>
            <div class="px-4">
              <div class="font-display text-[24px] font-semibold leading-none tabular-nums">
                {{ summary?.excluded_image_count ?? 0 }}
              </div>
              <div class="mt-1.5 text-xs text-muted">Excluded</div>
            </div>
          </div>

          <div class="panel flex items-center justify-between gap-3 px-5 py-3.5 text-[13px]">
            <span class="flex items-center gap-2 text-muted">
              <Briefcase class="h-4 w-4" />
              Profile
            </span>
            <span class="font-medium">
              {{ state.status?.active_profile || (settings?.context_rules_enabled ? "Automatic" : "Off") }}
            </span>
          </div>

          <p v-if="summary?.issues.length" class="px-1 text-xs leading-relaxed text-warning">
            {{ summary.issues.join(" · ") }}
          </p>
        </div>
      </section>
    </div>
  </div>
</template>
