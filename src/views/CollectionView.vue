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
  Image as ImageIcon,
} from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import { formatBytes, formatDateTime, previewUrl } from "../lib/format";
import type { FolderSummary, ImageItem, ImageSort } from "../lib/types";
import Thumb from "../components/Thumb.vue";
import ConfirmDialog from "../components/ConfirmDialog.vue";
import Button from "../components/ui/Button.vue";
import Segmented from "../components/ui/Segmented.vue";
import SelectField from "../components/ui/SelectField.vue";

const PAGE_SIZE = 60;

const { state, refreshStatus, setView } = useAppState();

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
const detailFailed = ref(false);
const settingId = ref<string | null>(null);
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
  const images = s?.image_count ?? 0;
  const folderCount = s?.folder_count ?? 0;
  const excluded = s?.excluded_image_count ?? 0;
  return `${images} ${images === 1 ? "wallpaper" : "wallpapers"} in ${folderCount} ${
    folderCount === 1 ? "folder" : "folders"
  }, ${excluded} excluded`;
});

const sortModel = computed({
  get: () => sort.value,
  set: (value: string) => {
    sort.value = value as ImageSort;
  },
});

const sortOptions = [
  { value: "Name", label: "Name" },
  { value: "Recent", label: "Recently used" },
];

const folderOptions = computed(() => [
  { value: "", label: "All folders" },
  ...folders.value.map((f) => ({
    value: f.folder,
    label: `${f.folder} (${f.total_count})`,
  })),
]);

const selectedFolderSummary = computed(() =>
  selected.value ? folders.value.find((f) => f.folder === selected.value?.folder) : undefined,
);

const selectedFolderExcluded = computed(() => selectedFolderSummary.value?.excluded ?? false);

const filteredFolderExcluded = computed(
  () => folders.value.find((f) => f.folder === folderFilter.value)?.excluded ?? false,
);

watch(
  () => selected.value?.image_id,
  () => {
    detailFailed.value = false;
  },
);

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

function resetFilters() {
  searchInput.value = "";
  debouncedSearch.value = "";
  folderFilter.value = "";
  recursive.value = false;
  showExcluded.value = false;
  sort.value = "Name";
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

async function setItemWallpaper(item: ImageItem) {
  if (settingId.value) return;
  settingId.value = item.image_id;
  error.value = "";
  try {
    const ok = await api.applyImage(item.image_id);
    if (!ok) throw new Error("Could not set this image as wallpaper");
    await refreshStatus().catch(() => {});
    flash("Wallpaper set");
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    settingId.value = null;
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
</script>

<template>
  <div class="flex h-full min-w-0">
    <div class="flex min-w-0 flex-1 flex-col">
      <header class="px-7 pb-4 pt-6">
        <div class="flex items-center justify-between gap-3">
          <div class="min-w-0">
            <h1 class="font-display text-[28px] font-semibold leading-tight tracking-[-0.025em]">
              Collection
            </h1>
            <p class="mt-1 text-[13px] text-muted">{{ counts }}</p>
          </div>
          <Button variant="secondary" size="sm" @click="rescan">
            <RefreshCw class="h-3.5 w-3.5" />
            Rescan
          </Button>
        </div>

        <div class="mt-5 flex flex-wrap items-center gap-2.5">
          <div class="relative min-w-[200px] max-w-[340px] flex-1">
            <Search
              class="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted"
            />
            <input
              v-model="searchInput"
              type="text"
              placeholder="Search file name or folder"
              class="h-10 w-full rounded-full bg-surface pl-10 pr-4 text-sm text-text ring-1 ring-line outline-none transition placeholder:text-muted/60 focus:ring-2 focus:ring-accent/70"
            />
          </div>

          <div class="w-[210px]">
            <SelectField
              v-model="folderFilter"
              :options="folderOptions"
              aria-label="Folder filter"
            />
          </div>

          <label
            class="inline-flex h-10 items-center gap-2 rounded-full bg-surface px-3.5 text-[13px] text-muted ring-1 ring-line transition-colors hover:text-text has-[:checked]:text-text"
          >
            <input v-model="recursive" type="checkbox" class="h-4 w-4 accent-accent" />
            Subfolders
          </label>

          <Segmented v-model="sortModel" :options="sortOptions" aria-label="Sort wallpapers" />

          <label
            class="inline-flex h-10 items-center gap-2 rounded-full bg-surface px-3.5 text-[13px] text-muted ring-1 ring-line transition-colors hover:text-text has-[:checked]:text-text"
          >
            <input v-model="showExcluded" type="checkbox" class="h-4 w-4 accent-accent" />
            Only excluded
          </label>
        </div>

        <p v-if="folderFilter && filteredFolderExcluded" class="mt-2.5 text-xs text-warning">
          This folder is excluded from rotation.
        </p>
      </header>

      <div class="min-h-0 flex-1 overflow-y-auto px-7 pb-7">
        <div v-if="error" class="alert-danger mb-4">{{ error }}</div>
        <div
          v-if="notice"
          class="mb-4 rounded-[12px] bg-success/10 px-4 py-2.5 text-[13px] font-medium text-success ring-1 ring-success/25"
        >
          {{ notice }}
        </div>

        <!-- Loading skeleton -->
        <div
          v-if="loading"
          class="grid grid-cols-[repeat(auto-fill,minmax(185px,1fr))] gap-x-4 gap-y-5"
        >
          <div v-for="n in 10" :key="n">
            <div class="aspect-[16/10] w-full rounded-[14px] skeleton" />
            <div class="mt-2.5 h-3 w-2/3 rounded-full skeleton" />
            <div class="mt-1.5 h-2.5 w-1/3 rounded-full skeleton" />
          </div>
        </div>

        <!-- Empty -->
        <div
          v-else-if="items.length === 0"
          class="flex flex-col items-center justify-center gap-3 rounded-xl px-8 py-20 text-center"
        >
          <div
            class="flex h-14 w-14 items-center justify-center rounded-2xl bg-surface text-muted ring-1 ring-line"
          >
            <ImageIcon class="h-6 w-6" />
          </div>
          <p class="font-display text-[18px] font-semibold">
            {{ state.summary?.image_count ? "Nothing matches these filters" : "Your collection is empty" }}
          </p>
          <p class="max-w-[360px] text-[13px] leading-relaxed text-muted">
            {{
              state.summary?.image_count
                ? "Try a different search or folder, or clear the filters."
                : "Choose a folder of wallpapers to fill the collection."
            }}
          </p>
          <div class="mt-2">
            <Button v-if="state.summary?.image_count" variant="secondary" @click="resetFilters">
              Clear filters
            </Button>
            <Button v-else variant="primary" @click="setView('dashboard')">
              Go to Dashboard
            </Button>
          </div>
        </div>

        <template v-else>
          <div class="grid grid-cols-[repeat(auto-fill,minmax(185px,1fr))] gap-x-4 gap-y-5">
            <div v-for="item in items" :key="item.image_id" class="group relative rounded-[14px]">
              <button
                type="button"
                class="block w-full rounded-[14px] text-left kbd-focus"
                @click="selected = item"
              >
                <div
                  class="relative overflow-hidden rounded-[14px] ring-1 transition-[box-shadow] duration-150"
                  :class="
                    selected?.image_id === item.image_id
                      ? 'ring-2 ring-accent'
                      : 'ring-line group-hover:ring-line-strong'
                  "
                >
                  <Thumb
                    :image-id="item.image_id"
                    :alt="item.file_name"
                    class="transition-transform duration-300 group-hover:scale-[1.035]"
                  />
                  <span
                    v-if="item.excluded"
                    class="badge absolute left-2 top-2 z-10 bg-bg/90 text-accent"
                  >
                    Excluded
                  </span>
                  <span
                    v-if="item.missing"
                    class="badge absolute right-2 top-2 z-10 bg-danger text-bg"
                  >
                    Missing
                  </span>
                </div>
                <div class="mt-2 px-0.5">
                  <div class="truncate text-[13px] font-medium" :title="item.file_name">
                    {{ item.file_name }}
                  </div>
                  <div class="truncate text-xs text-muted" :title="item.folder">
                    {{ item.folder || "Root folder" }}
                  </div>
                </div>
              </button>
              <button
                v-if="!item.missing"
                type="button"
                class="absolute right-2 top-2 z-10 inline-flex items-center gap-1 rounded-full bg-bg/90 px-2.5 py-1 text-[11px] font-semibold text-text opacity-0 shadow-float ring-1 ring-line-strong transition-opacity duration-150 hover:bg-accent hover:text-accent-fg focus-visible:opacity-100 group-hover:opacity-100 disabled:opacity-60"
                :disabled="settingId === item.image_id"
                title="Set as wallpaper"
                @click="setItemWallpaper(item)"
              >
                <ImageIcon class="h-3 w-3" />
                Set
              </button>
            </div>
          </div>

          <div v-if="items.length < total" class="mt-7 flex justify-center">
            <Button variant="secondary" :disabled="loadingMore" @click="loadPage(items.length, true)">
              {{ loadingMore ? "Loading…" : `Load more (${items.length} of ${total})` }}
            </Button>
          </div>
        </template>
      </div>
    </div>

    <!-- Detail panel -->
    <aside
      v-if="selected"
      class="flex w-[350px] shrink-0 flex-col gap-5 overflow-y-auto border-l border-line bg-surface p-6 [&>*]:shrink-0"
    >
      <div class="flex items-start justify-between gap-3">
        <h2
          class="min-w-0 break-words font-display text-[20px] font-semibold leading-snug tracking-[-0.015em]"
          :title="selected.path"
        >
          {{ selected.file_name }}
        </h2>
        <Button
          variant="ghost"
          size="icon-sm"
          class="-mr-2 -mt-1 shrink-0"
          aria-label="Close details"
          @click="selected = null"
        >
          <X class="h-4 w-4" />
        </Button>
      </div>

      <div
        v-if="selected.excluded || selected.missing"
        class="flex flex-wrap gap-1.5"
      >
        <span v-if="selected.excluded" class="badge bg-accent/15 text-accent">
          Excluded from rotation
        </span>
        <span v-if="selected.missing" class="badge bg-danger/15 text-danger">File is missing</span>
      </div>

      <div class="overflow-hidden rounded-[14px] bg-raised ring-1 ring-line">
        <img
          v-if="!selected.missing && !detailFailed"
          :src="previewUrl(selected.image_id)"
          :alt="selected.file_name"
          class="aspect-[4/3] w-full object-contain"
          draggable="false"
          @error="detailFailed = true"
        />
        <div
          v-else
          class="flex aspect-[4/3] flex-col items-center justify-center gap-1.5 text-xs text-muted"
        >
          <ImageIcon class="h-5 w-5" />
          {{ selected.missing ? "File is missing" : "Preview not available" }}
        </div>
      </div>

      <dl class="divide-y divide-line/60 text-[13px]">
        <div class="flex items-center justify-between gap-4 py-2.5">
          <dt class="text-muted">Dimensions</dt>
          <dd class="font-medium tabular-nums">
            {{ selected.width && selected.height ? `${selected.width} × ${selected.height}` : "Unknown" }}
          </dd>
        </div>
        <div class="flex items-center justify-between gap-4 py-2.5">
          <dt class="text-muted">Size</dt>
          <dd class="font-medium tabular-nums">{{ formatBytes(selected.size) }}</dd>
        </div>
        <div class="flex items-center justify-between gap-4 py-2.5">
          <dt class="text-muted">Format</dt>
          <dd class="font-medium">{{ selected.format.toUpperCase() }}</dd>
        </div>
        <div class="flex items-start justify-between gap-4 py-2.5">
          <dt class="shrink-0 text-muted">Folder</dt>
          <dd class="min-w-0 break-all text-right font-medium">{{ selected.folder || "Root folder" }}</dd>
        </div>
        <div class="flex items-center justify-between gap-4 py-2.5">
          <dt class="text-muted">Last used</dt>
          <dd class="text-right font-medium tabular-nums">
            {{ selected.last_used_at ? formatDateTime(selected.last_used_at) : "Never" }}
          </dd>
        </div>
      </dl>

      <div class="flex flex-col gap-2">
        <Button
          variant="primary"
          class="w-full"
          :disabled="selected.missing || settingId === selected.image_id"
          @click="setItemWallpaper(selected)"
        >
          <ImageIcon class="h-4 w-4" />
          {{ settingId === selected.image_id ? "Setting…" : "Set as wallpaper" }}
        </Button>
        <Button
          variant="secondary"
          class="w-full"
          :disabled="selected.missing"
          @click="run(() => api.openInViewer(selected!.image_id))"
        >
          <ExternalLink class="h-4 w-4" />
          Open image
        </Button>
        <div class="grid grid-cols-2 gap-2">
          <Button
            variant="secondary"
            :disabled="selected.missing"
            @click="run(() => api.revealInExplorer(selected!.image_id))"
          >
            <FolderSearch class="h-4 w-4" />
            Show in folder
          </Button>
          <Button
            variant="secondary"
            @click="run(() => api.copyImagePath(selected!.image_id), 'Path copied')"
          >
            <Copy class="h-4 w-4" />
            Copy path
          </Button>
        </div>
        <Button
          :variant="selected.excluded ? 'primary' : 'outline'"
          class="w-full"
          @click="toggleImageExcluded"
        >
          <component :is="selected.excluded ? Eye : EyeOff" class="h-4 w-4" />
          {{ selected.excluded ? "Include in rotation" : "Exclude from rotation" }}
        </Button>
      </div>

      <div v-if="selected.folder" class="border-t border-line pt-5">
        <div class="text-[13px] font-medium">Folder</div>
        <p class="mt-1 break-all text-xs text-muted">{{ selected.folder }}</p>
        <template v-if="selectedFolderExcluded">
          <Button variant="secondary" class="mt-3 w-full" @click="includeFolder">
            <Eye class="h-4 w-4 text-success" />
            Include folder
          </Button>
        </template>
        <template v-else>
          <label class="mt-3 flex items-center gap-2 text-[13px] text-muted">
            <input v-model="folderRecursive" type="checkbox" class="h-4 w-4 accent-accent" />
            Include subfolders
          </label>
          <Button variant="danger" class="mt-3 w-full" @click="excludeFolder">
            <EyeOff class="h-4 w-4" />
            Exclude folder
          </Button>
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
