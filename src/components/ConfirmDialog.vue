<script setup lang="ts">
import { nextTick, onUnmounted, ref, watch } from "vue";
import Button from "./ui/Button.vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    message: string;
    confirmLabel?: string;
    danger?: boolean;
  }>(),
  { confirmLabel: "Confirm", danger: false },
);

const emit = defineEmits<{
  (e: "confirm"): void;
  (e: "cancel"): void;
}>();

const confirmButton = ref<InstanceType<typeof Button> | null>(null);

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") emit("cancel");
}

watch(
  () => props.open,
  async (open) => {
    if (open) {
      window.addEventListener("keydown", onKeydown);
      await nextTick();
      (confirmButton.value?.$el as HTMLElement | undefined)?.focus();
    } else {
      window.removeEventListener("keydown", onKeydown);
    }
  },
);

onUnmounted(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6 backdrop-blur-[3px]"
      @click.self="$emit('cancel')"
    >
      <div
        class="w-full max-w-[400px] rounded-xl bg-surface p-6 shadow-dialog ring-1 ring-line"
        role="dialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
      >
        <h2 id="confirm-title" class="font-display text-[19px] font-semibold tracking-[-0.01em]">
          {{ title }}
        </h2>
        <p class="mt-2 text-sm leading-relaxed text-muted">{{ message }}</p>
        <div class="mt-6 flex justify-end gap-2">
          <Button variant="ghost" size="md" @click="$emit('cancel')">Cancel</Button>
          <Button
            ref="confirmButton"
            :variant="danger ? 'destructive' : 'primary'"
            size="md"
            @click="$emit('confirm')"
          >
            {{ confirmLabel }}
          </Button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
