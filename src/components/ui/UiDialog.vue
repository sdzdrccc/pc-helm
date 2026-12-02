<script setup lang="ts">
import { onBeforeUnmount, onMounted, watch } from "vue";
import { X } from "@lucide/vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    /// 标题。不叫 title 是为了避开「原生 title 属性」的样式守护。
    heading: string;
    width?: number;
  }>(),
  { width: 520 },
);

const emit = defineEmits<{ (e: "close"): void }>();

/// Esc 关闭。
function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && props.open) {
    emit("close");
  }
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));

// 打开时锁住背景滚动，关闭时还原。
watch(
  () => props.open,
  (open) => {
    document.body.style.overflow = open ? "hidden" : "";
  },
);
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center"
      role="dialog"
      aria-modal="true"
    >
      <!-- 遮罩：纯黑半透明，无模糊无渐变 -->
      <div
        class="absolute inset-0 bg-black/70"
        @click="emit('close')"
      />

      <div
        class="relative flex max-h-[80vh] flex-col border border-strong bg-bg"
        :style="{ width: `${width}px`, maxWidth: 'calc(100vw - 48px)' }"
      >
        <div
          class="flex h-10 shrink-0 items-center justify-between border-b border-border px-3"
        >
          <span class="text-sm font-semibold">{{ heading }}</span>
          <button
            class="focus-hard flex h-6 w-6 items-center justify-center text-fg-muted transition-colors duration-100 hover:text-fg"
            aria-label="关闭"
            @click="emit('close')"
          >
            <X :size="14" />
          </button>
        </div>

        <div class="min-h-0 flex-1 overflow-auto p-4">
          <slot />
        </div>

        <div
          v-if="$slots.footer"
          class="flex shrink-0 items-center justify-end gap-2 border-t border-border px-3 py-2"
        >
          <slot name="footer" />
        </div>
      </div>
    </div>
  </Teleport>
</template>
