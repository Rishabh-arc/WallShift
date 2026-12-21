<script setup lang="ts">
import { ref, watch } from "vue";
import { ImageOff } from "lucide-vue-next";
import { thumbUrl } from "../lib/format";

const props = withDefaults(
  defineProps<{
    imageId: number;
    alt: string;
    large?: boolean;
  }>(),
  { large: false },
);

const failed = ref(false);
watch(
  () => props.imageId,
  () => {
    failed.value = false;
  },
);
</script>

<template>
  <div
    class="relative flex items-center justify-center overflow-hidden rounded-sm bg-raised"
    :class="large ? 'aspect-[16/9] w-full' : 'aspect-[4/3] w-full'"
  >
    <img
      v-if="!failed"
      :src="thumbUrl(imageId)"
      :alt="alt"
      loading="lazy"
      draggable="false"
      class="h-full w-full object-cover"
      @error="failed = true"
    />
    <div v-else class="flex flex-col items-center gap-1 text-muted">
      <ImageOff class="h-6 w-6" />
      <span class="text-[11px]">No preview</span>
    </div>
  </div>
</template>
