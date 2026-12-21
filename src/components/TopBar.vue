<script setup lang="ts">
import { computed } from "vue";
import {
  LayoutDashboard,
  Image as ImageIcon,
  History as HistoryIcon,
  Briefcase,
  Settings as SettingsIcon,
} from "lucide-vue-next";
import { useAppState, type ViewName } from "../lib/store";
import logoUrl from "../assets/logo.svg";

const { state, setView } = useAppState();

const items: { id: ViewName; label: string; icon: unknown }[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
  { id: "collection", label: "Collection", icon: ImageIcon },
  { id: "history", label: "History", icon: HistoryIcon },
  { id: "profiles", label: "Profiles", icon: Briefcase },
  { id: "settings", label: "Settings", icon: SettingsIcon },
];

const stateLabel = computed(() => {
  switch (state.status?.rotation_state) {
    case "Active":
      return "Active";
    case "Paused":
      return "Paused";
    case "PausedFullscreen":
      return "Paused: fullscreen";
    case "PausedBattery":
      return "Paused: battery";
    case "Disabled":
      return "Rotation off";
    case "NoImages":
      return "No wallpapers";
    default:
      return "Starting…";
  }
});

const toneClass = computed(() => {
  switch (state.status?.rotation_state) {
    case "Active":
      return "bg-success";
    case "Paused":
    case "PausedFullscreen":
    case "PausedBattery":
      return "bg-accent";
    default:
      return "bg-muted/60";
  }
});
</script>

<template>
  <header class="flex h-16 shrink-0 items-center gap-2 border-b border-line/70 px-7">
    <button
      type="button"
      class="flex items-center gap-2.5 rounded-[10px] py-1 pr-2 kbd-focus"
      title="Go to Dashboard"
      @click="setView('dashboard')"
    >
      <img :src="logoUrl" alt="" class="h-8 w-8" draggable="false" />
      <span class="font-display text-[20px] font-semibold tracking-[-0.025em]">WallShift</span>
    </button>

    <nav class="ml-5 flex items-center gap-0.5" aria-label="Main">
      <button
        v-for="item in items"
        :key="item.id"
        type="button"
        class="inline-flex h-9 items-center gap-1.5 rounded-full px-3.5 text-[13.5px] transition-colors duration-150 kbd-focus"
        :class="
          state.activeView === item.id
            ? 'bg-accent font-semibold text-accent-fg'
            : 'font-medium text-muted hover:bg-raised hover:text-text'
        "
        :aria-current="state.activeView === item.id ? 'page' : undefined"
        @click="setView(item.id)"
      >
        <component :is="item.icon" class="h-4 w-4 shrink-0" />
        <span>{{ item.label }}</span>
      </button>
    </nav>

    <button
      type="button"
      class="ml-auto inline-flex h-8 shrink-0 items-center gap-2 rounded-full bg-surface px-3.5 text-xs font-medium text-muted ring-1 ring-line transition-colors hover:text-text kbd-focus"
      title="Rotation status"
      @click="setView('dashboard')"
    >
      <span class="relative flex h-2 w-2">
        <span
          v-if="state.status?.rotation_state === 'Active'"
          class="absolute inline-flex h-full w-full animate-ping rounded-full bg-success opacity-50"
        />
        <span class="relative inline-flex h-2 w-2 rounded-full" :class="toneClass" />
      </span>
      {{ stateLabel }}
    </button>
  </header>
</template>
