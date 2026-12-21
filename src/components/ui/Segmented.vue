<script setup lang="ts">
import type { Component } from "vue";
import { cn } from "../../lib/cn";

export interface SegmentOption {
  value: string;
  label: string;
  icon?: Component;
}

const props = withDefaults(
  defineProps<{
    modelValue: string;
    options: SegmentOption[];
    size?: "sm" | "md";
    ariaLabel?: string;
    stretch?: boolean;
    disabled?: boolean;
  }>(),
  { size: "md", stretch: false, disabled: false },
);

const emit = defineEmits<{ (e: "update:modelValue", value: string): void }>();

function select(value: string) {
  if (props.disabled || value === props.modelValue) return;
  emit("update:modelValue", value);
}
</script>

<template>
  <div
    role="group"
    :aria-label="ariaLabel"
    :class="
      cn(
        'inline-flex items-center gap-0.5 rounded-[12px] bg-raised/70 p-1 ring-1 ring-line',
        stretch && 'flex w-full',
      )
    "
  >
    <button
      v-for="option in options"
      :key="option.value"
      type="button"
      :aria-pressed="option.value === modelValue"
      :disabled="disabled"
      :class="
        cn(
          'inline-flex items-center justify-center gap-1.5 rounded-[9px] font-medium transition-colors duration-150 kbd-focus disabled:opacity-45',
          size === 'sm' ? 'h-8 px-3 text-[13px]' : 'h-9 px-3.5 text-[13px]',
          stretch && 'flex-1',
          option.value === modelValue
            ? 'bg-accent font-semibold text-accent-fg'
            : 'text-muted hover:text-text',
        )
      "
      @click="select(option.value)"
    >
      <component :is="option.icon" v-if="option.icon" class="h-3.5 w-3.5" />
      {{ option.label }}
    </button>
  </div>
</template>
