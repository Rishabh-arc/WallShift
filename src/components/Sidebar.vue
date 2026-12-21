<script setup lang="ts">
import { computed } from "vue";
import {
  LayoutDashboard,
  Image as ImageIcon,
  History,
  Briefcase,
  Settings,
} from "lucide-vue-next";
import { useAppState, type ViewName } from "../lib/store";
import logoUrl from "../assets/logo.svg";

const { state, setView } = useAppState();

const items: { id: ViewName; label: string; icon: unknown }[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
  { id: "collection", label: "Collection", icon: ImageIcon },
  { id: "history", label: "History", icon: History },
  { id: "profiles", label: "Profiles", icon: Briefcase },
  { id: "settings", label: "Settings", icon: Settings },
];

const stateLabel = computed(() => {
  switch (state.status?.rotation_state) {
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
      return "Starting…";
  }
});

const dotClass = computed(() => {
  switch (state.status?.rotation_state) {
    case "Active":
      return "bg-success";
    case "Paused":
    case "PausedFullscreen":
    case "PausedBattery":
      return "bg-warning";
    case "Disabled":
    case "NoImages":
      return "bg-muted";
    default:
      return "bg-muted";
  }
});
</script>

<template>
  <aside class="flex h-full w-56 shrink-0 flex-col border-r border-border bg-surface px-3 py-4">
    <div class="mb-6 flex items-center gap-2.5 px-2">
      <img :src="logoUrl" alt="WallShift" class="h-8 w-8" />
      <div class="leading-tight">
        <div class="text-[15px] font-semibold tracking-tight">WallShift</div>
        <div class="text-[11px] text-muted">Wallpaper manager</div>
      </div>
    </div>

    <nav class="flex flex-1 flex-col gap-1">
      <button
        v-for="item in items"
        :key="item.id"
        type="button"
        class="flex items-center gap-2.5 rounded-sm px-3 py-2 text-left text-sm font-medium transition-colors"
        :class="
          state.activeView === item.id
            ? 'bg-accent/15 text-accent'
            : 'text-muted hover:bg-raised hover:text-text'
        "
        @click="setView(item.id)"
      >
        <component :is="item.icon" class="h-4 w-4 shrink-0" />
        <span>{{ item.label }}</span>
      </button>
    </nav>

    <div class="mt-4 flex items-center gap-2 rounded-sm border border-border bg-bg px-3 py-2 text-xs">
      <span class="h-2 w-2 shrink-0 rounded-full" :class="dotClass" />
      <span class="truncate text-muted">{{ stateLabel }}</span>
    </div>
  </aside>
</template>
