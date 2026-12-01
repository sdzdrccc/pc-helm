<script setup lang="ts">
defineProps<{ id: string }>();

const names: Record<string, string> = {
  "disk-overview": "磁盘概览",
  "disk-plan": "磁盘规划",
  "disk-usage": "磁盘占用",
  "default-apps": "默认应用",
  "app-management": "应用管理",
  "context-menu": "右键菜单",
};
</script>

<template>
  <section class="flex flex-1 items-center justify-center">
    <div class="border border-dashed border-border px-8 py-6 text-center">
      <p class="text-base font-semibold">{{ names[id] ?? id }}</p>
      <p class="mt-2 text-xs text-fg-muted">阶段 2 · 尚未实现</p>
    </div>
  </section>
</template>
