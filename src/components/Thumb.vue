<script setup lang="ts">
import { ref, watch } from "vue";
import { ImageOff } from "lucide-vue-next";
import { thumbUrl } from "../lib/format";
import { cn } from "../lib/cn";

const props = withDefaults(
  defineProps<{
    imageId: string;
    alt: string;
    aspect?: string;
  }>(),
  { aspect: "aspect-[16/10]" },
);

const loaded = ref(false);
const failed = ref(false);

watch(
  () => props.imageId,
  () => {
    loaded.value = false;
    failed.value = false;
  },
);
</script>

<template>
  <div :class="cn('relative w-full overflow-hidden bg-raised', aspect)">
    <div v-if="!loaded && !failed" class="absolute inset-0 skeleton" aria-hidden="true" />
    <img
      v-if="!failed"
      :key="imageId"
      :src="thumbUrl(imageId)"
      :alt="alt"
      loading="lazy"
      draggable="false"
      class="h-full w-full object-cover transition-opacity duration-300"
      :class="loaded ? 'opacity-100' : 'opacity-0'"
      @load="loaded = true"
      @error="failed = true"
    />
    <div
      v-else
      class="absolute inset-0 flex flex-col items-center justify-center gap-1 text-muted/80"
    >
      <ImageOff class="h-5 w-5" />
      <span class="text-[11px]">No preview</span>
    </div>
  </div>
</template>
