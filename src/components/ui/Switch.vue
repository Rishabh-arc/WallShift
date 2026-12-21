<script setup lang="ts">
withDefaults(
  defineProps<{
    modelValue: boolean;
    disabled?: boolean;
    ariaLabel?: string;
  }>(),
  { disabled: false },
);

const emit = defineEmits<{ (e: "update:modelValue", value: boolean): void }>();
</script>

<template>
  <button
    type="button"
    role="switch"
    :aria-checked="modelValue"
    :aria-label="ariaLabel"
    :disabled="disabled"
    class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full p-[3px] transition-colors duration-200 kbd-focus disabled:opacity-45"
    :class="modelValue ? 'bg-accent' : 'bg-raised ring-1 ring-line'"
    @click="emit('update:modelValue', !modelValue)"
  >
    <span
      class="h-[18px] w-[18px] rounded-full shadow-sm transition-transform duration-200"
      :class="modelValue ? 'translate-x-[20px] bg-accent-fg' : 'translate-x-0 bg-muted/80'"
    />
  </button>
</template>
