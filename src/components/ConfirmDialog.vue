<script setup lang="ts">
withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    message: string;
    confirmLabel?: string;
    danger?: boolean;
  }>(),
  { confirmLabel: "Confirm", danger: false },
);

defineEmits<{
  (e: "confirm"): void;
  (e: "cancel"): void;
}>();
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-6 fade-in"
      @click.self="$emit('cancel')"
    >
      <div
        class="w-full max-w-sm rounded-lg border border-border bg-surface p-5 shadow-2xl"
        role="dialog"
        aria-modal="true"
      >
        <h2 class="text-base font-semibold">{{ title }}</h2>
        <p class="mt-2 text-sm leading-relaxed text-muted">{{ message }}</p>
        <div class="mt-5 flex justify-end gap-2">
          <button
            type="button"
            class="rounded-sm border border-border px-3 py-1.5 text-sm font-medium text-muted hover:bg-raised hover:text-text"
            @click="$emit('cancel')"
          >
            Cancel
          </button>
          <button
            type="button"
            class="rounded-sm px-3 py-1.5 text-sm font-semibold text-white"
            :class="danger ? 'bg-danger hover:opacity-90' : 'bg-accent hover:opacity-90'"
            @click="$emit('confirm')"
          >
            {{ confirmLabel }}
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
