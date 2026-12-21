<script setup lang="ts">
import { cva } from "class-variance-authority";
import { cn } from "../../lib/cn";

type Variant = "primary" | "secondary" | "outline" | "ghost" | "danger" | "destructive";
type Size = "sm" | "md" | "lg" | "icon" | "icon-sm";

const buttonVariants = cva(
  "inline-flex select-none items-center justify-center gap-2 whitespace-nowrap rounded-[10px] font-medium transition-[background,color,transform,filter,box-shadow] duration-150 kbd-focus active:scale-[0.98] disabled:pointer-events-none disabled:opacity-45",
  {
    variants: {
      variant: {
        primary:
          "bg-accent font-semibold text-accent-fg shadow-[inset_0_1px_0_0_rgb(255_255_255/0.22)] hover:brightness-105",
        secondary: "bg-raised text-text ring-1 ring-line hover:ring-line-strong",
        outline: "text-text ring-1 ring-line hover:bg-raised",
        ghost: "text-muted hover:bg-raised hover:text-text",
        danger: "text-danger ring-1 ring-danger/30 hover:bg-danger/10",
        destructive: "bg-danger font-semibold text-bg hover:brightness-110",
      },
      size: {
        sm: "h-8 px-3 text-[13px]",
        md: "h-10 px-4 text-sm",
        lg: "h-11 px-5 text-sm",
        icon: "h-10 w-10",
        "icon-sm": "h-8 w-8",
      },
    },
    defaultVariants: {
      variant: "secondary",
      size: "md",
    },
  },
);

withDefaults(
  defineProps<{
    variant?: Variant;
    size?: Size;
    type?: "button" | "submit";
    disabled?: boolean;
  }>(),
  { type: "button", variant: "secondary", size: "md" },
);
</script>

<template>
  <button :type="type" :disabled="disabled" :class="cn(buttonVariants({ variant, size }))">
    <slot />
  </button>
</template>
