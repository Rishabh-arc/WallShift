<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  Search,
  RefreshCw,
  ExternalLink,
  FolderSearch,
  Copy,
  EyeOff,
  Eye,
  X,
} from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import { formatBytes, imageUrl } from "../lib/format";
import type { FolderSummary, ImageItem, ImageSort } from "../lib/types";
import Thumb from "../components/Thumb.vue";
import ConfirmDialog from "../components/ConfirmDialog.vue";

const PAGE_SIZE = 120;

const { state, refreshStatus } = useAppState();

const searchInput = ref("");
const debouncedSearch = ref("");
const folderFilter = ref("");
const recursive = ref(false);
const sort = ref<ImageSort>("Name");
const showExcluded = ref(false);

const items = ref<ImageItem[]>([]);
const total = ref(0);
const loading = ref(false);
const loadingMore = ref(false);
const error = ref("");
const folders = ref<FolderSummary[]>([]);
const selected = ref<ImageItem | null>(null);
const folderRecursive = ref(true);
const notice = ref("");
let searchTimer: number | undefined;
let noticeTimer: number | undefined;

const confirmOpen = ref(false);
const confirmState = ref<{
  title: string;
  message: string;
  confirmLabel: string;
  danger: boolean;
  action: () => Promise<void>;
}>({
  title: "",
  message: "",
  confirmLabel: "Confirm",
  danger: false,
  action: async () => {},
});

const counts = computed(() => {
  const s = state.summary;
  return `${s?.image_count ?? 0} wallpapers · ${s?.folder_count ?? 0} folders · ${s?.excluded_image_count ?? 0} excluded`;
});

const selectedFolderSummary = computed(() =>
  selected.value ? folders.value.find((f) => f.folder === selected.value?.folder) : undefined,
);

const selectedFolderExcluded = computed(() => selectedFolderSummary.value?.excluded ?? false);

function flash(message: string) {
  notice.value = message;
  if (noticeTimer) window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = ""), 2000);
}

async function loadFolders() {
  try {
    folders.value = await api.getFolders();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function loadPage(offset: number, append: boolean) {
  if (append) loadingMore.value = true;
  else loading.value = true;
  error.value = "";
  try {
    const page = await api.listImages({
      search: debouncedSearch.value || null,
      folder: folderFilter.value || null,
      recursive: recursive.value,
      sort: sort.value,
      only_excluded: showExcluded.value,
      limit: PAGE_SIZE,
      offset,
    });
    total.value = page.total;
    if (append) items.value = [...items.value, ...page.items];
    else items.value = page.items;
    if (selected.value) {
      const refreshed = items.value.find((i) => i.image_id === selected.value?.image_id);
      selected.value = refreshed ?? null;
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
    loadingMore.value = false;
  }
}

function reload() {
  return loadPage(0, false);
}

async function refreshAfterChange() {
  await refreshStatus().catch(() => {});
  await Promise.all([loadFolders(), reload()]);
}

watch(searchInput, (value) => {
  if (searchTimer) window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => {
    debouncedSearch.value = value;
  }, 200);
});

watch([debouncedSearch, folderFilter, recursive, sort, showExcluded], () => {
  reload();
});

onMounted(async () => {
  await Promise.all([loadFolders(), reload()]);
});

onUnmounted(() => {
  if (searchTimer) window.clearTimeout(searchTimer);
  if (noticeTimer) window.clearTimeout(noticeTimer);
});

async function rescan() {
  try {
    await api.rescanLibrary();
    await refreshAfterChange();
    flash("Library rescanned");
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function run(action: () => Promise<unknown>, doneMessage?: string) {
  error.value = "";
  try {
    await action();
    if (doneMessage) flash(doneMessage);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

function toggleImageExcluded() {
  const item = selected.value;
  if (!item) return;
  return run(async () => {
    await api.setImageExcluded(item.image_id, !item.excluded);
    await refreshAfterChange();
  }, item.excluded ? "Image included again" : "Image excluded from rotation");
}

function excludeFolder() {
  const item = selected.value;
  if (!item || !item.folder) return;
  const apply = async () => {
    await api.setFolderExcluded(item.folder, folderRecursive.value, true);
    await refreshAfterChange();
    flash("Folder excluded from rotation");
  };
  if (folderRecursive.value) {
    confirmState.value = {
      title: "Exclude folder and subfolders?",
      message: `All wallpapers in "${item.folder}" and every folder below it will be skipped. The files stay on disk.`,
      confirmLabel: "Exclude folder",
      danger: true,
      action: apply,
    };
    confirmOpen.value = true;
  } else {
    run(apply).catch(() => {});
  }
}

function includeFolder() {
  const item = selected.value;
  if (!item || !item.folder) return;
  return run(async () => {
    await api.setFolderExcluded(item.folder, false, false);
    await refreshAfterChange();
  }, "Folder included again");
}

async function confirmAction() {
  const action = confirmState.value.action;
  confirmOpen.value = false;
  error.value = "";
  try {
    await action();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

function folderDepthLabel(folder: FolderSummary): string {
  return `${"\u00A0\u00A0".repeat(Math.max(0, folder.depth - 1))}${folder.folder.split("/").pop()}`;
}
</script>

<template>
  <div class="flex h-full min-w-0 fade-in">
    <div class="flex min-w-0 flex-1 flex-col">
      <header class="border-b border-border bg-surface px-6 py-4">
        <div class="flex items-center justify-between gap-3">
          <div>
            <h1 class="text-xl font-semibold tracking-tight">Collection</h1>
            <p class="mt-0.5 text-xs text-muted">{{ counts }}</p>
          </div>
          <button
            type="button"
            class="inline-flex items-center gap-2 rounded-sm border border-border px-3 py-1.5 text-sm font-medium hover:bg-raised"
            @click="rescan"
          >
            <RefreshCw class="h-4 w-4" />
            Rescan
          </button>
        </div>

        <div class="mt-4 flex flex-wrap items-center gap-2">
          <div class="relative min-w-[200px] flex-1">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
            <input
              v-model="searchInput"
              type="text"
              placeholder="Search file name or folder…"
              class="w-full rounded-sm border border-border bg-bg py-1.5 pl-8 pr-3 text-sm outline-none placeholder:text-muted focus:border-accent"
            />
          </div>

          <select
            v-model="folderFilter"
            class="max-w-[220px] rounded-sm border border-border bg-bg px-2 py-1.5 text-sm outline-none focus:border-accent"
            aria-label="Folder filter"
          >
            <option value="">All folders</option>
            <option
              v-for="folder in folders"
              :key="folder.folder"
              :value="folder.folder"
            >
              {{ folderDepthLabel(folder) }} ({{ folder.total_count }})
            </option>
          </select>

          <label class="inline-flex items-center gap-1.5 text-xs text-muted">
            <input v-model="recursive" type="checkbox" class="accent-accent" />
            Include subfolders
          </label>

          <select
            v-model="sort"
            class="rounded-sm border border-border bg-bg px-2 py-1.5 text-sm outline-none focus:border-accent"
            aria-label="Sort"
          >
            <option value="Name">Name</option>
            <option value="Recent">Recently used</option>
          </select>

          <label class="inline-flex items-center gap-1.5 text-xs text-muted">
            <input v-model="showExcluded" type="checkbox" class="accent-accent" />
            Show excluded
          </label>
        </div>

        <div
          v-if="folderFilter && folders.find((f) => f.folder === folderFilter)?.excluded"
          class="mt-2 text-xs text-warning"
        >
          This folder is excluded from rotation.
        </div>
      </header>

      <div v-if="error" class="mx-6 mt-4 rounded-sm border border-danger/40 bg-danger/10 px-3 py-2 text-sm text-danger">
        {{ error }}
      </div>
      <div v-if="notice" class="mx-6 mt-4 rounded-sm border border-success/40 bg-success/10 px-3 py-2 text-sm text-success">
        {{ notice }}
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto px-6 py-4">
        <div v-if="loading" class="py-16 text-center text-sm text-muted">Loading…</div>
        <div
          v-else-if="items.length === 0"
          class="flex flex-col items-center gap-2 rounded-lg border border-dashed border-border py-16 text-center text-sm text-muted"
        >
          <span>No wallpapers match these filters.</span>
        </div>
        <template v-else>
          <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-3">
            <button
              v-for="item in items"
              :key="item.image_id"
              type="button"
              class="group overflow-hidden rounded-sm border bg-surface p-2 text-left transition-colors"
              :class="
                selected?.image_id === item.image_id
                  ? 'border-accent'
                  : 'border-border hover:border-muted'
              "
              @click="selected = item"
            >
              <div class="relative">
                <Thumb :image-id="item.image_id" :alt="item.file_name" />
                <span
                  v-if="item.excluded"
                  class="absolute left-1.5 top-1.5 rounded bg-bg/90 px-1.5 py-0.5 text-[10px] font-semibold text-warning"
                >
                  Excluded
                </span>
                <span
                  v-if="item.missing"
                  class="absolute right-1.5 top-1.5 rounded bg-danger px-1.5 py-0.5 text-[10px] font-semibold text-white"
                >
                  Missing
                </span>
              </div>
              <div class="mt-2 truncate text-xs font-medium" :title="item.file_name">
                {{ item.file_name }}
              </div>
              <div class="truncate text-[11px] text-muted" :title="item.folder">
                {{ item.folder || "Root" }}
              </div>
            </button>
          </div>
          <div v-if="items.length < total" class="mt-5 flex justify-center">
            <button
              type="button"
              class="rounded-sm border border-border px-4 py-2 text-sm font-medium hover:bg-raised disabled:opacity-50"
              :disabled="loadingMore"
              @click="loadPage(items.length, true)"
            >
              {{ loadingMore ? "Loading…" : `Load more (${items.length} of ${total})` }}
            </button>
          </div>
        </template>
      </div>
    </div>

    <!-- Detail panel -->
    <aside
      v-if="selected"
      class="flex w-80 shrink-0 flex-col overflow-y-auto border-l border-border bg-surface p-4"
    >
      <div class="flex items-start justify-between gap-2">
        <h2 class="min-w-0 break-words text-sm font-semibold" :title="selected.path">
          {{ selected.file_name }}
        </h2>
        <button
          type="button"
          class="rounded p-1 text-muted hover:bg-raised hover:text-text"
          aria-label="Close details"
          @click="selected = null"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <div class="mt-3 overflow-hidden rounded-sm border border-border bg-raised">
        <img
          v-if="!selected.missing"
          :src="imageUrl(selected.image_id)"
          :alt="selected.file_name"
          class="aspect-[4/3] w-full object-contain"
          draggable="false"
        />
        <div v-else class="flex aspect-[4/3] items-center justify-center text-xs text-danger">
          File is missing
        </div>
      </div>

      <dl class="mt-3 space-y-1.5 text-xs">
        <div class="flex justify-between gap-3">
          <dt class="text-muted">Dimensions</dt>
          <dd class="tabular-nums">
            {{ selected.width && selected.height ? `${selected.width} × ${selected.height}` : "Unknown" }}
          </dd>
        </div>
        <div class="flex justify-between gap-3">
          <dt class="text-muted">Size</dt>
          <dd class="tabular-nums">{{ formatBytes(selected.size) }}</dd>
        </div>
        <div class="flex justify-between gap-3">
          <dt class="text-muted">Format</dt>
          <dd class="uppercase">{{ selected.format }}</dd>
        </div>
        <div class="flex justify-between gap-3">
          <dt class="text-muted">Folder</dt>
          <dd class="min-w-0 break-all text-right">{{ selected.folder || "Root" }}</dd>
        </div>
      </dl>

      <div class="mt-4 flex flex-col gap-2">
        <button
          type="button"
          class="inline-flex items-center gap-2 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised disabled:opacity-50"
          :disabled="selected.missing"
          @click="run(() => api.openInViewer(selected!.image_id))"
        >
          <ExternalLink class="h-4 w-4" />
          Open
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-2 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised disabled:opacity-50"
          :disabled="selected.missing"
          @click="run(() => api.revealInExplorer(selected!.image_id))"
        >
          <FolderSearch class="h-4 w-4" />
          Show in folder
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-2 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised"
          @click="run(() => api.copyImagePath(selected!.image_id), 'Path copied')"
        >
          <Copy class="h-4 w-4" />
          Copy path
        </button>
        <button
          type="button"
          class="inline-flex items-center gap-2 rounded-sm border px-3 py-2 text-sm hover:bg-raised"
          :class="selected.excluded ? 'border-success/50 text-success' : 'border-border'"
          @click="toggleImageExcluded"
        >
          <component :is="selected.excluded ? Eye : EyeOff" class="h-4 w-4" />
          {{ selected.excluded ? "Include image" : "Exclude image" }}
        </button>
      </div>

      <div v-if="selected.folder" class="mt-5 border-t border-border pt-4">
        <div class="text-[11px] font-semibold uppercase tracking-wider text-muted">
          Folder actions
        </div>
        <p class="mt-1 break-all text-xs text-muted">{{ selected.folder }}</p>
        <template v-if="selectedFolderExcluded">
          <button
            type="button"
            class="mt-3 inline-flex w-full items-center justify-center gap-2 rounded-sm border border-success/50 px-3 py-2 text-sm text-success hover:bg-raised"
            @click="includeFolder"
          >
            <Eye class="h-4 w-4" />
            Include folder
          </button>
        </template>
        <template v-else>
          <label class="mt-3 flex items-center gap-2 text-xs text-muted">
            <input v-model="folderRecursive" type="checkbox" class="accent-accent" />
            Include subfolders
          </label>
          <button
            type="button"
            class="mt-2 inline-flex w-full items-center justify-center gap-2 rounded-sm border border-danger/50 px-3 py-2 text-sm text-danger hover:bg-raised"
            @click="excludeFolder"
          >
            <EyeOff class="h-4 w-4" />
            Exclude folder
          </button>
        </template>
      </div>
    </aside>

    <ConfirmDialog
      :open="confirmOpen"
      :title="confirmState.title"
      :message="confirmState.message"
      :confirm-label="confirmState.confirmLabel"
      :danger="confirmState.danger"
      @confirm="confirmAction"
      @cancel="confirmOpen = false"
    />
  </div>
</template>
