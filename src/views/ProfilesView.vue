<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { FolderOpen, Save } from "lucide-vue-next";
import * as api from "../lib/api";
import { useAppState } from "../lib/store";
import type { Profile } from "../lib/types";
import Button from "../components/ui/Button.vue";
import Switch from "../components/ui/Switch.vue";
import Segmented from "../components/ui/Segmented.vue";
import SelectField from "../components/ui/SelectField.vue";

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

const hourOptions = computed(() =>
  Array.from({ length: 24 }, (_, hour) => ({
    value: String(hour),
    label: `${String(hour).padStart(2, "0")}:00`,
  })),
);

const startModel = computed({
  get: () => String(startHour.value),
  set: (value: string) => {
    startHour.value = Number(value);
  },
});

const endModel = computed({
  get: () => String(endHour.value),
  set: (value: string) => {
    endHour.value = Number(value);
  },
});

onMounted(async () => {
  if (!state.settings) await loadSettings().catch(() => {});
  if (!state.status) await refreshStatus().catch(() => {});
  syncFromSettings();
});

onUnmounted(() => {
  if (savedTimer) window.clearTimeout(savedTimer);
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

const enabled = computed(() => state.settings?.context_rules_enabled ?? false);

const forceMode = computed(() => state.settings?.force_mode ?? null);

const forceModel = computed({
  get: () => forceMode.value ?? "Automatic",
  set: (value: string) => {
    changeForceMode(value);
  },
});

const modeOptions = [
  { value: "Automatic", label: "Automatic" },
  { value: "Work", label: "Work" },
  { value: "Personal", label: "Personal" },
];

const modeHint = computed(() => {
  if (forceMode.value === "Work") return "Work is forced until you switch back to Automatic.";
  if (forceMode.value === "Personal") {
    return "Personal is forced until you switch back to Automatic.";
  }
  if (!enabled.value) return "Profiles are off. Automatic uses your main wallpaper folder.";
  return `Follows the schedule. Active now: ${state.status?.active_profile || "Automatic"}.`;
});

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
    savedTimer = window.setTimeout(() => (saved.value = false), 1800);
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
    // Reload settings so the mode buttons and hint reflect the stored override.
    await loadSettings();
    await refreshStatus();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}
</script>

<template>
  <div class="h-full overflow-y-auto">
    <div class="mx-auto flex w-full max-w-[760px] flex-col gap-5 px-7 pb-10 pt-6">
      <header class="flex items-end justify-between gap-3">
        <div>
          <h1 class="font-display text-[28px] font-semibold leading-tight tracking-[-0.025em]">
            Profiles
          </h1>
          <p class="mt-1 max-w-[560px] text-[13px] leading-relaxed text-muted">
            Use one folder for work hours and another for personal time. Missing folders fall back
            to the main wallpaper folder.
          </p>
        </div>
      </header>

      <div v-if="error" class="alert-danger">{{ error }}</div>

      <section class="panel flex items-center justify-between gap-4 p-5">
        <div>
          <div class="text-sm font-semibold">Use profiles</div>
          <div class="mt-0.5 text-[13px] text-muted">
            Switch folders automatically by weekday and time of day.
          </div>
        </div>
        <Switch
          :model-value="enabled"
          :disabled="saving"
          aria-label="Use profiles"
          @update:model-value="(value) => save({ context_rules_enabled: value })"
        />
      </section>

      <section class="panel flex flex-col gap-5 p-6">
        <h2 class="font-display text-[17px] font-semibold tracking-[-0.015em]">Folders</h2>
        <div>
          <label class="field-label" for="work-folder">Work folder</label>
          <div class="flex gap-2">
            <input
              id="work-folder"
              type="text"
              readonly
              :value="workFolder || 'Not set'"
              class="field min-w-0 flex-1 text-muted"
            />
            <Button variant="secondary" @click="pickFolder('work')">
              <FolderOpen class="h-4 w-4" />
              Browse
            </Button>
          </div>
        </div>
        <div>
          <label class="field-label" for="personal-folder">Personal folder</label>
          <div class="flex gap-2">
            <input
              id="personal-folder"
              type="text"
              readonly
              :value="personalFolder || 'Not set'"
              class="field min-w-0 flex-1 text-muted"
            />
            <Button variant="secondary" @click="pickFolder('personal')">
              <FolderOpen class="h-4 w-4" />
              Browse
            </Button>
          </div>
        </div>
      </section>

      <section class="panel flex flex-col gap-5 p-6">
        <h2 class="font-display text-[17px] font-semibold tracking-[-0.015em]">Schedule</h2>
        <div>
          <div class="field-label">Work days</div>
          <div class="flex flex-wrap gap-1.5">
            <button
              v-for="(label, index) in DAY_LABELS"
              :key="label"
              type="button"
              :aria-pressed="workDays[index]"
              class="h-9 rounded-full px-3.5 text-[13px] font-medium transition-colors duration-150 kbd-focus"
              :class="
                workDays[index]
                  ? 'bg-accent font-semibold text-accent-fg'
                  : 'bg-raised text-muted ring-1 ring-line hover:text-text'
              "
              @click="workDays[index] = !workDays[index]"
            >
              {{ label }}
            </button>
          </div>
        </div>
        <div>
          <div class="field-label">Work hours</div>
          <div class="flex flex-wrap items-center gap-2.5">
            <div class="w-[112px]">
              <SelectField v-model="startModel" :options="hourOptions" aria-label="Work start hour" />
            </div>
            <span class="text-[13px] text-muted">to</span>
            <div class="w-[112px]">
              <SelectField v-model="endModel" :options="hourOptions" aria-label="Work end hour" />
            </div>
          </div>
          <p class="mt-2 text-xs leading-relaxed text-muted">
            If the end is earlier than the start, the window crosses midnight.
          </p>
        </div>
      </section>

      <section class="panel flex flex-col gap-4 p-6">
        <h2 class="font-display text-[17px] font-semibold tracking-[-0.015em]">Mode</h2>
        <Segmented v-model="forceModel" :options="modeOptions" stretch aria-label="Profile mode" />
        <p class="text-[13px] leading-relaxed text-muted">{{ modeHint }}</p>
      </section>

      <div class="flex flex-wrap items-center gap-3 pt-1">
        <Button variant="primary" :disabled="saving" @click="saveAll">
          <Save class="h-4 w-4" />
          Save changes
        </Button>
        <span v-if="saved" class="text-[13px] font-medium text-success">Saved</span>
        <span class="text-xs text-muted">Saves folders, work days and work hours.</span>
      </div>
    </div>
  </div>
</template>
