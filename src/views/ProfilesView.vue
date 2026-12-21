<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { FolderOpen, Save, Briefcase } from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import type { Profile } from "../lib/types";

const { state, loadSettings, refreshStatus, updateSettings } = useAppState();

const workFolder = ref<string | null>(null);
const personalFolder = ref<string | null>(null);
const workDays = ref<boolean[]>([true, true, true, true, true, false, false]);
const startHour = ref(9);
const endHour = ref(18);

const saving = ref(false);
const saved = ref(false);
const error = ref("");
let savedTimer: number | undefined;

const DAY_LABELS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

onMounted(async () => {
  if (!state.settings) await loadSettings().catch(() => {});
  if (!state.status) await refreshStatus().catch(() => {});
  syncFromSettings();
});

function syncFromSettings() {
  const s = state.settings;
  if (!s) return;
  workFolder.value = s.work_folder;
  personalFolder.value = s.personal_folder;
  workDays.value = [...s.work_days];
  startHour.value = s.work_start_hour;
  endHour.value = s.work_end_hour;
}

const enabled = computed({
  get: () => state.settings?.context_rules_enabled ?? false,
  set: (value: boolean) => {
    save({ context_rules_enabled: value });
  },
});

const forceMode = computed(() => state.settings?.force_mode ?? null);

async function pickFolder(target: "work" | "personal") {
  error.value = "";
  try {
    const folder = await api.selectFolder();
    if (!folder) return;
    if (target === "work") workFolder.value = folder;
    else personalFolder.value = folder;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function save(patch: Parameters<typeof updateSettings>[0] = {}) {
  saving.value = true;
  error.value = "";
  try {
    await updateSettings(patch);
    syncFromSettings();
    saved.value = true;
    if (savedTimer) window.clearTimeout(savedTimer);
    savedTimer = window.setTimeout(() => (saved.value = false), 1500);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    saving.value = false;
  }
}

function saveAll() {
  return save({
    work_folder: workFolder.value,
    personal_folder: personalFolder.value,
    work_days: [...workDays.value],
    work_start_hour: startHour.value,
    work_end_hour: endHour.value,
  });
}

async function changeForceMode(value: string) {
  error.value = "";
  try {
    const mode = value === "Automatic" ? null : (value as Profile);
    await api.setForceMode(mode);
    await refreshStatus();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}
</script>

<template>
  <div class="mx-auto flex h-full w-full max-w-3xl flex-col gap-4 overflow-y-auto p-6 fade-in">
    <header>
      <h1 class="text-xl font-semibold tracking-tight">Profiles</h1>
      <p class="mt-0.5 text-sm text-muted">
        Use one folder for work hours and another for personal time. Missing folders fall back to
        the main wallpaper folder.
      </p>
    </header>

    <div v-if="error" class="rounded-sm border border-danger/40 bg-danger/10 px-3 py-2 text-sm text-danger">
      {{ error }}
    </div>

    <section class="flex items-center justify-between rounded-lg border border-border bg-surface p-4">
      <div>
        <div class="text-sm font-semibold">Enable Profiles</div>
        <div class="mt-0.5 text-xs text-muted">
          Switch folders automatically by weekday and time of day.
        </div>
      </div>
      <button
        type="button"
        role="switch"
        :aria-checked="enabled"
        class="relative h-6 w-11 shrink-0 rounded-full transition-colors"
        :class="enabled ? 'bg-accent' : 'bg-raised'"
        :disabled="saving"
        @click="enabled = !enabled"
      >
        <span
          class="absolute top-0.5 h-5 w-5 rounded-full bg-white transition-all"
          :class="enabled ? 'left-[22px]' : 'left-0.5'"
        />
      </button>
    </section>

    <section class="flex items-center gap-3 rounded-lg border border-border bg-surface p-4">
      <Briefcase class="h-5 w-5 text-accent" />
      <div>
        <div class="text-[11px] font-semibold uppercase tracking-wider text-muted">Active profile</div>
        <div class="mt-0.5 text-sm font-semibold">
          {{ state.status?.active_profile || (enabled ? "Automatic" : "Profiles off") }}
        </div>
      </div>
    </section>

    <section class="space-y-4 rounded-lg border border-border bg-surface p-4">
      <h2 class="text-sm font-semibold">Folders</h2>
      <div>
        <label class="mb-1 block text-xs font-medium text-muted">Work folder</label>
        <div class="flex gap-2">
          <input
            type="text"
            readonly
            :value="workFolder || 'Not configured'"
            class="min-w-0 flex-1 rounded-sm border border-border bg-bg px-3 py-2 text-sm"
          />
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised"
            @click="pickFolder('work')"
          >
            <FolderOpen class="h-4 w-4" />
            Browse
          </button>
        </div>
      </div>
      <div>
        <label class="mb-1 block text-xs font-medium text-muted">Personal folder</label>
        <div class="flex gap-2">
          <input
            type="text"
            readonly
            :value="personalFolder || 'Not configured'"
            class="min-w-0 flex-1 rounded-sm border border-border bg-bg px-3 py-2 text-sm"
          />
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-sm border border-border px-3 py-2 text-sm hover:bg-raised"
            @click="pickFolder('personal')"
          >
            <FolderOpen class="h-4 w-4" />
            Browse
          </button>
        </div>
      </div>
    </section>

    <section class="space-y-4 rounded-lg border border-border bg-surface p-4">
      <h2 class="text-sm font-semibold">Schedule</h2>
      <div>
        <label class="mb-2 block text-xs font-medium text-muted">Work days</label>
        <div class="flex flex-wrap gap-1.5">
          <button
            v-for="(label, index) in DAY_LABELS"
            :key="label"
            type="button"
            class="rounded-sm border px-2.5 py-1.5 text-xs font-medium transition-colors"
            :class="
              workDays[index]
                ? 'border-accent bg-accent/15 text-accent'
                : 'border-border text-muted hover:bg-raised'
            "
            @click="workDays[index] = !workDays[index]"
          >
            {{ label }}
          </button>
        </div>
      </div>
      <div class="flex flex-wrap items-center gap-2 text-sm">
        <label class="text-xs font-medium text-muted">Work hours</label>
        <select
          v-model.number="startHour"
          class="rounded-sm border border-border bg-bg px-2 py-1.5 text-sm"
        >
          <option v-for="hour in 24" :key="`s-${hour}`" :value="hour - 1">
            {{ String(hour - 1).padStart(2, "0") }}:00
          </option>
        </select>
        <span class="text-muted">to</span>
        <select
          v-model.number="endHour"
          class="rounded-sm border border-border bg-bg px-2 py-1.5 text-sm"
        >
          <option v-for="hour in 24" :key="`e-${hour}`" :value="hour - 1">
            {{ String(hour - 1).padStart(2, "0") }}:00
          </option>
        </select>
        <span class="text-xs text-muted">If the end is earlier than the start, the window crosses midnight.</span>
      </div>
    </section>

    <section class="space-y-2 rounded-lg border border-border bg-surface p-4">
      <h2 class="text-sm font-semibold">Mode</h2>
      <select
        :value="forceMode ?? 'Automatic'"
        class="w-full rounded-sm border border-border bg-bg px-3 py-2 text-sm"
        @change="changeForceMode(($event.target as HTMLSelectElement).value)"
      >
        <option value="Automatic">Automatic (follow schedule)</option>
        <option value="Work">Force Work</option>
        <option value="Personal">Force Personal</option>
      </select>
      <p class="text-xs text-muted">The override applies immediately and is saved.</p>
    </section>

    <div class="flex items-center gap-3">
      <button
        type="button"
        class="inline-flex items-center gap-2 rounded-sm bg-accent px-4 py-2 text-sm font-semibold text-white hover:opacity-90 disabled:opacity-50"
        :disabled="saving"
        @click="saveAll"
      >
        <Save class="h-4 w-4" />
        Save
      </button>
      <span v-if="saved" class="text-sm font-medium text-success">Saved</span>
    </div>
  </div>
</template>
