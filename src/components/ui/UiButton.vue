<script setup lang="ts">
withDefaults(
  defineProps<{
    variant?: "primary" | "ghost";
    disabled?: boolean;
  }>(),
  { variant: "primary", disabled: false },
);
</script>

<template>
  <button
    class="focus-hard cut-corner inline-flex h-8 items-center justify-center gap-2 border px-4 text-xs font-semibold transition-opacity duration-100"
    :class="
      variant === 'primary'
        ? 'border-strong bg-accent text-accent-fg hover:opacity-90'
        : 'border-border bg-bg text-fg hover:border-strong'
    "
    :disabled="disabled"
    :aria-disabled="disabled"
  >
    <slot />
  </button>
</template>

<style scoped>
button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
</style>
