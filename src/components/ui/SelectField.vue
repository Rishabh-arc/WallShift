<script setup lang="ts">
import { ChevronDown } from "lucide-vue-next";

export interface SelectOption {
  value: string;
  label: string;
}

withDefaults(
  defineProps<{
    modelValue: string;
    options: SelectOption[];
    ariaLabel?: string;
    disabled?: boolean;
  }>(),
  { disabled: false },
);

const emit = defineEmits<{ (e: "update:modelValue", value: string): void }>();
</script>

<template>
  <div class="relative">
    <select
      :value="modelValue"
      :aria-label="ariaLabel"
      :disabled="disabled"
      class="field cursor-pointer appearance-none pr-9 disabled:opacity-45"
      @change="emit('update:modelValue', ($event.target as HTMLSelectElement).value)"
    >
      <option v-for="option in options" :key="option.value" :value="option.value">
        {{ option.label }}
      </option>
    </select>
    <ChevronDown
      class="pointer-events-none absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted"
    />
  </div>
</template>
