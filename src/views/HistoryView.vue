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
} from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import { formatDateTime } from "../lib/format";
import type { FolderStrategy, HistoryEntry } from "../lib/types";
import Thumb from "../components/Thumb.vue";
import ConfirmDialog from "../components/ConfirmDialog.vue";

const PAGE_SIZE = 50;

const { refreshStatus, actions } = useAppState();

const entries = ref<HistoryEntry[]>([]);
const loading = ref(false);
const loadingMore = ref(false);
const busy = ref(false);
const error = ref("");
const notice = ref("");
let noticeTimer: number | undefined;
const confirmOpen = ref(false);

const hasEntries = computed(() => entries.value.length > 0);

function strategyLabel(strategy: FolderStrategy | null): string {
  switch (strategy) {
    case "AnyFolder":
      return "Any folder";
    case "LeafOnly":
      return "Leaf folders only";
    case "TopLevelFirst":
      return "Top-level category first";
    default:
      return "";
  }
}

function modeLabel(entry: HistoryEntry): string {
  if (entry.mode === "Sequential") return "Sequential";
  if (entry.strategy) return `Hierarchical random · ${strategyLabel(entry.strategy)}`;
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
  <div class="mx-auto flex h-full w-full max-w-5xl flex-col gap-4 overflow-hidden p-6 fade-in">
    <header class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-xl font-semibold tracking-tight">History</h1>
        <p class="mt-0.5 text-sm text-muted">Every wallpaper WallShift has applied, newest first.</p>
      </div>
      <div class="flex items-center gap-2">
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-sm border border-border px-3 py-1.5 text-sm font-medium hover:bg-raised disabled:opacity-50"
          :disabled="busy"
          @click="run(() => actions.previous())"
        >
          <ChevronLeft class="h-4 w-4" />
          Previous
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-sm border border-border px-3 py-1.5 text-sm font-medium hover:bg-raised disabled:opacity-50"
          :disabled="busy"
          @click="run(() => actions.next())"
        >
          Next
          <ChevronRight class="h-4 w-4" />
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-sm border border-danger/50 px-3 py-1.5 text-sm font-medium text-danger hover:bg-raised disabled:opacity-40"
          :disabled="!hasEntries || busy"
          @click="confirmOpen = true"
        >
          <Trash2 class="h-4 w-4" />
          Clear history
        </button>
      </div>
    </header>

    <div v-if="error" class="rounded-sm border border-danger/40 bg-danger/10 px-3 py-2 text-sm text-danger">
      {{ error }}
    </div>
    <div v-if="notice" class="rounded-sm border border-success/40 bg-success/10 px-3 py-2 text-sm text-success">
      {{ notice }}
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto pr-1">
      <div v-if="loading" class="py-16 text-center text-sm text-muted">Loading…</div>
      <div
        v-else-if="!hasEntries"
        class="flex flex-col items-center gap-1 rounded-lg border border-dashed border-border py-16 text-center text-sm text-muted"
      >
        <span>No wallpapers in history yet.</span>
        <span class="text-xs">Applied wallpapers will show up here.</span>
      </div>
      <template v-else>
        <ul class="flex flex-col gap-2">
          <li
            v-for="entry in entries"
            :key="entry.id"
            class="flex items-center gap-3 rounded-sm border border-border bg-surface p-2.5"
          >
            <div class="w-20 shrink-0">
              <Thumb :image-id="entry.image_id" :alt="entry.file_name" />
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2">
                <span class="truncate text-sm font-semibold" :title="entry.path">{{ entry.file_name }}</span>
                <span
                  v-if="entry.missing"
                  class="shrink-0 rounded bg-danger/15 px-1.5 py-0.5 text-[10px] font-semibold text-danger"
                >
                  File missing
                </span>
              </div>
              <div class="mt-0.5 truncate text-xs text-muted" :title="entry.folder">
                {{ entry.folder || "Root folder" }}
              </div>
              <div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11px] text-muted">
                <span>{{ formatDateTime(entry.applied_at) }}</span>
                <span>{{ modeLabel(entry) }}</span>
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded-sm bg-accent px-2.5 py-1.5 text-xs font-semibold text-white hover:opacity-90 disabled:opacity-40"
                :disabled="entry.missing || busy"
                @click="reapply(entry)"
              >
                <RotateCcw class="h-3.5 w-3.5" />
                Reapply
              </button>
              <button
                type="button"
                class="rounded-sm border border-border p-1.5 text-muted hover:bg-raised hover:text-text disabled:opacity-40"
                title="Open"
                :disabled="entry.missing"
                @click="run(() => api.openInViewer(entry.image_id))"
              >
                <ExternalLink class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded-sm border border-border p-1.5 text-muted hover:bg-raised hover:text-text disabled:opacity-40"
                title="Show in folder"
                :disabled="entry.missing"
                @click="run(() => api.revealInExplorer(entry.image_id))"
              >
                <FolderSearch class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded-sm border border-border p-1.5 text-muted hover:bg-raised hover:text-text"
                title="Copy path"
                @click="run(() => api.copyImagePath(entry.image_id), 'Path copied')"
              >
                <Copy class="h-3.5 w-3.5" />
              </button>
            </div>
          </li>
        </ul>
        <div class="mt-4 flex justify-center">
          <button
            type="button"
            class="rounded-sm border border-border px-4 py-2 text-sm font-medium hover:bg-raised disabled:opacity-50"
            :disabled="loadingMore"
            @click="loadPage(entries.length, true)"
          >
            {{ loadingMore ? "Loading…" : "Load more" }}
          </button>
        </div>
      </template>
    </div>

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
</template>
