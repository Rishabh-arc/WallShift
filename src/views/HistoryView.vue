<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import {
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  FolderSearch,
  Copy,
  RotateCcw,
  Trash2,
  History as HistoryIcon,
} from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import { dayLabel, formatTime } from "../lib/format";
import type { FolderStrategy, HistoryEntry } from "../lib/types";
import Thumb from "../components/Thumb.vue";
import ConfirmDialog from "../components/ConfirmDialog.vue";
import Button from "../components/ui/Button.vue";

const PAGE_SIZE = 50;

const { refreshStatus, actions, setView } = useAppState();

const entries = ref<HistoryEntry[]>([]);
const loading = ref(false);
const loadingMore = ref(false);
const busy = ref(false);
const error = ref("");
const notice = ref("");
let noticeTimer: number | undefined;
const confirmOpen = ref(false);

const hasEntries = computed(() => entries.value.length > 0);

interface HistoryGroup {
  key: string;
  label: string;
  entries: HistoryEntry[];
}

const groups = computed<HistoryGroup[]>(() => {
  const out: HistoryGroup[] = [];
  for (const entry of entries.value) {
    const date = new Date(entry.applied_at * 1000);
    const key = `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
    const last = out[out.length - 1];
    if (last && last.key === key) last.entries.push(entry);
    else out.push({ key, label: dayLabel(entry.applied_at), entries: [entry] });
  }
  return out;
});

function strategyLabel(strategy: FolderStrategy | null): string {
  switch (strategy) {
    case "AnyFolder":
      return "any folder";
    case "LeafOnly":
      return "leaf folders";
    case "TopLevelFirst":
      return "top level first";
    default:
      return "";
  }
}

function modeLabel(entry: HistoryEntry): string {
  if (entry.mode === "Sequential") return "Sequential";
  if (entry.strategy) return `Hierarchical random, ${strategyLabel(entry.strategy)}`;
  return "Global random";
}

function flash(message: string) {
  notice.value = message;
  if (noticeTimer) window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = ""), 2000);
}

async function loadPage(offset: number, append: boolean) {
  if (append) loadingMore.value = true;
  else loading.value = true;
  error.value = "";
  try {
    const page = await api.listHistory(PAGE_SIZE, offset);
    entries.value = append ? [...entries.value, ...page] : page;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
    loadingMore.value = false;
  }
}

onMounted(() => loadPage(0, false));
onUnmounted(() => {
  if (noticeTimer) window.clearTimeout(noticeTimer);
});

async function run(action: () => Promise<unknown>, doneMessage?: string) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    await action();
    await refreshStatus().catch(() => {});
    if (doneMessage) flash(doneMessage);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

async function reapply(entry: HistoryEntry) {
  await run(async () => {
    const ok = await api.applyHistory(entry.id);
    if (!ok) throw new Error(`Could not apply ${entry.file_name}`);
    await loadPage(0, false);
  }, "Wallpaper applied");
}

async function clearAll() {
  confirmOpen.value = false;
  await run(async () => {
    await api.clearHistory();
    entries.value = [];
  }, "History cleared");
}
</script>

<template>
  <div class="h-full overflow-y-auto">
    <div class="mx-auto flex w-full max-w-[980px] flex-col px-7 pb-9 pt-6">
      <header class="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 class="font-display text-[28px] font-semibold leading-tight tracking-[-0.025em]">
            History
          </h1>
          <p class="mt-1 text-[13px] text-muted">
            Every wallpaper WallShift has applied, newest first.
          </p>
        </div>
        <div class="flex items-center gap-1.5">
          <Button variant="ghost" size="sm" :disabled="busy" @click="run(() => actions.previous())">
            <ChevronLeft class="h-3.5 w-3.5" />
            Previous
          </Button>
          <Button variant="ghost" size="sm" :disabled="busy" @click="run(() => actions.next())">
            Next
            <ChevronRight class="h-3.5 w-3.5" />
          </Button>
          <Button
            variant="danger"
            size="sm"
            :disabled="!hasEntries || busy"
            @click="confirmOpen = true"
          >
            <Trash2 class="h-3.5 w-3.5" />
            Clear history
          </Button>
        </div>
      </header>

      <div v-if="error" class="alert-danger mt-4">{{ error }}</div>
      <div
        v-if="notice"
        class="mt-4 rounded-[12px] bg-success/10 px-4 py-2.5 text-[13px] font-medium text-success ring-1 ring-success/25"
      >
        {{ notice }}
      </div>

      <!-- Loading -->
      <div v-if="loading" class="mt-7 space-y-2.5">
        <div v-for="n in 4" :key="n" class="panel flex items-center gap-4 p-3">
          <div class="h-[58px] w-[92px] shrink-0 rounded-[10px] skeleton" />
          <div class="flex-1">
            <div class="h-3 w-1/3 rounded-full skeleton" />
            <div class="mt-2 h-2.5 w-1/4 rounded-full skeleton" />
          </div>
        </div>
      </div>

      <!-- Empty -->
      <div
        v-else-if="!hasEntries"
        class="panel mt-7 flex flex-col items-center gap-3 px-8 py-16 text-center"
      >
        <div
          class="flex h-14 w-14 items-center justify-center rounded-2xl bg-raised text-muted ring-1 ring-line"
        >
          <HistoryIcon class="h-6 w-6" />
        </div>
        <p class="font-display text-[18px] font-semibold">Nothing here yet</p>
        <p class="max-w-[340px] text-[13px] leading-relaxed text-muted">
          Wallpapers you apply will show up here, so you can apply them again later.
        </p>
        <div class="mt-2">
          <Button variant="secondary" @click="setView('dashboard')">Go to Dashboard</Button>
        </div>
      </div>

      <template v-else>
        <section v-for="group in groups" :key="group.key" class="mt-7 first-of-type:mt-6">
          <h2 class="mb-2.5 px-1 font-display text-[15px] font-semibold tracking-[-0.01em]">
            {{ group.label }}
          </h2>
          <ul class="panel divide-y divide-line/70 overflow-hidden">
            <li
              v-for="entry in group.entries"
              :key="entry.id"
              class="flex items-center gap-4 px-4 py-3"
            >
              <div class="w-[92px] shrink-0 overflow-hidden rounded-[10px] ring-1 ring-line">
                <Thumb :image-id="entry.image_id" :alt="entry.file_name" />
              </div>

              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                  <span class="truncate text-sm font-semibold" :title="entry.path">
                    {{ entry.file_name }}
                  </span>
                  <span v-if="entry.missing" class="badge shrink-0 bg-danger/15 text-danger">
                    File missing
                  </span>
                </div>
                <div class="mt-0.5 truncate text-xs text-muted" :title="entry.folder">
                  {{ entry.folder || "Root folder" }}
                </div>
                <div class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-muted">
                  <span class="tabular-nums">{{ formatTime(entry.applied_at) }}</span>
                  <span>{{ modeLabel(entry) }}</span>
                </div>
              </div>

              <div class="flex shrink-0 items-center gap-1">
                <Button
                  variant="secondary"
                  size="sm"
                  :disabled="entry.missing || busy"
                  @click="reapply(entry)"
                >
                  <RotateCcw class="h-3.5 w-3.5" />
                  Reapply
                </Button>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  title="Open image"
                  aria-label="Open image"
                  :disabled="entry.missing"
                  @click="run(() => api.openInViewer(entry.image_id))"
                >
                  <ExternalLink class="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  title="Show in folder"
                  aria-label="Show in folder"
                  :disabled="entry.missing"
                  @click="run(() => api.revealInExplorer(entry.image_id))"
                >
                  <FolderSearch class="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  title="Copy path"
                  aria-label="Copy path"
                  @click="run(() => api.copyImagePath(entry.image_id), 'Path copied')"
                >
                  <Copy class="h-3.5 w-3.5" />
                </Button>
              </div>
            </li>
          </ul>
        </section>

        <div class="mt-7 flex justify-center">
          <Button variant="secondary" :disabled="loadingMore" @click="loadPage(entries.length, true)">
            {{ loadingMore ? "Loading…" : "Load more" }}
          </Button>
        </div>
      </template>

      <ConfirmDialog
        :open="confirmOpen"
        title="Clear history?"
        message="This removes every entry from the history list. Your wallpaper files and shuffle bags are not changed."
        confirm-label="Clear history"
        danger
        @confirm="clearAll"
        @cancel="confirmOpen = false"
      />
    </div>
  </div>
</template>
