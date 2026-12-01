<script setup lang="ts">
withDefaults(
  defineProps<{
    kind?: "default" | "danger" | "warning" | "success";
  }>(),
  { kind: "default" },
);
</script>

<template>
  <span
    class="inline-flex h-5 shrink-0 items-center border px-1.5 text-xs leading-none"
    :class="{
      'border-border text-fg-muted': kind === 'default',
      'border-strong hatch-danger text-fg font-semibold': kind === 'danger',
      'outline-warning text-fg': kind === 'warning',
      'border-border text-fg font-semibold': kind === 'success',
    }"
  >
    <slot />
  </span>
</template>
