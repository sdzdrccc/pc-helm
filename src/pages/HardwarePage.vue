<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";

interface HardwareInfo {
  cpu: string;
  cpuCores: number;
  memoryGb: number;
  motherboard: string;
  gpu: string;
  architecture: string;
}

const info = ref<HardwareInfo | null>(null);
const loading = ref(true);
const error = ref("");
const refreshing = ref(false);

async function load() {
  refreshing.value = true;
  error.value = "";
  try {
    info.value = await invoke<HardwareInfo>("get_hardware_info");
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
    info.value = null;
  } finally {
    loading.value = false;
    refreshing.value = false;
  }
}

onMounted(load);

const rows = [
  { label: "处理器", key: "cpu" },
  { label: "逻辑核心", key: "cpuCores" },
  { label: "物理内存", key: "memoryGb" },
  { label: "主板", key: "motherboard" },
  { label: "显卡", key: "gpu" },
  { label: "架构", key: "architecture" },
] as const;

function display(row: (typeof rows)[number]): string {
  const data = info.value;
  if (!data) return "—";
  switch (row.key) {
    case "cpuCores":
      return `${data.cpuCores} 核`;
    case "memoryGb":
      return `${data.memoryGb} GB`;
    default:
      return data[row.key] || "—";
  }
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">硬件检测</h1>
        <p class="mt-1 text-xs text-fg-muted">本机硬件信息 · 只读扫描</p>
      </div>
      <UiButton variant="ghost" :disabled="refreshing" @click="load">
        <RefreshCw :size="14" />
        {{ refreshing ? "读取中" : "刷新" }}
      </UiButton>
    </header>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning border p-4 text-sm">
        读取失败：{{ error }}
      </div>

      <div v-else-if="loading" class="text-sm text-fg-muted">读取中…</div>

      <template v-else-if="info">
        <div
          class="grid h-8 grid-cols-[140px_1fr] items-center border-b border-strong text-xs font-semibold text-fg-muted"
        >
          <span>项目</span>
          <span>信息</span>
        </div>
        <div
          v-for="row in rows"
          :key="row.key"
          class="grid h-10 grid-cols-[140px_1fr] items-center border-b border-border text-sm"
        >
          <span class="text-fg-muted">{{ row.label }}</span>
          <span class="truncate pr-3">{{ display(row) }}</span>
        </div>
      </template>
    </div>

    <footer
      class="flex h-8 shrink-0 items-center border-t border-border px-5 text-xs text-fg-faint"
    >
      <span>只读扫描 · 不上传</span>
      <span class="ml-auto font-mono">pc-helm 0.1.0</span>
    </footer>
  </section>
</template>
