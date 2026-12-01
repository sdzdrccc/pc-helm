<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";
import UiTag from "../components/ui/UiTag.vue";

interface DiskInfo {
  letter: string;
  label: string;
  fileSystem: string;
  kind: string;
  totalGb: number;
  freeGb: number;
  usedPercent: number;
}

const disks = ref<DiskInfo[]>([]);
const loading = ref(true);
const error = ref("");
const refreshing = ref(false);

async function load() {
  refreshing.value = true;
  error.value = "";
  try {
    disks.value = await invoke<DiskInfo[]>("list_disks");
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
    disks.value = [];
  } finally {
    loading.value = false;
    refreshing.value = false;
  }
}

onMounted(load);

const totalGb = () =>
  disks.value.reduce((sum, disk) => sum + disk.totalGb, 0).toFixed(1);
const freeGb = () =>
  disks.value.reduce((sum, disk) => sum + disk.freeGb, 0).toFixed(1);
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">磁盘概览</h1>
        <p class="mt-1 text-xs text-fg-muted">卷列表与容量 · 只读扫描</p>
      </div>
      <div class="flex items-center gap-3">
        <div class="text-right text-xs text-fg-muted">
          <div>总量 <span class="font-mono text-fg">{{ totalGb() }}</span> GB</div>
          <div>可用 <span class="font-mono text-fg">{{ freeGb() }}</span> GB</div>
        </div>
        <UiButton variant="ghost" :disabled="refreshing" @click="load">
          <RefreshCw :size="14" />
          {{ refreshing ? "读取中" : "刷新" }}
        </UiButton>
      </div>
    </header>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning border p-4 text-sm">
        读取失败：{{ error }}
      </div>

      <div v-else-if="loading" class="text-sm text-fg-muted">读取中…</div>

      <template v-else>
        <div
          class="grid h-8 grid-cols-[64px_minmax(100px,1fr)_72px_88px_minmax(180px,1.2fr)] items-center border-b border-strong text-xs font-semibold text-fg-muted"
        >
          <span>盘符</span>
          <span>卷标</span>
          <span>文件系统</span>
          <span>类型</span>
          <span>容量</span>
        </div>

        <div
          v-for="disk in disks"
          :key="disk.letter"
          class="grid h-[52px] grid-cols-[64px_minmax(100px,1fr)_72px_88px_minmax(180px,1.2fr)] items-center border-b border-border text-sm"
        >
          <span class="font-mono font-semibold">{{ disk.letter }}</span>
          <span class="truncate pr-3">{{ disk.label || "—" }}</span>
          <span class="text-fg-muted">{{ disk.fileSystem || "—" }}</span>
          <span>
            <UiTag>{{ disk.kind }}</UiTag>
          </span>
          <div class="pr-4">
            <div class="mb-1 flex items-baseline justify-between text-xs">
              <span class="font-mono">
                {{ disk.freeGb.toFixed(1) }} / {{ disk.totalGb.toFixed(0) }} GB
              </span>
              <span class="text-fg-muted">已用 {{ disk.usedPercent }}%</span>
            </div>
            <div class="h-1.5 w-full border border-border">
              <div
                class="h-full bg-fg"
                :style="{ width: `${disk.usedPercent}%` }"
              />
            </div>
          </div>
        </div>

        <div v-if="disks.length === 0" class="py-8 text-center text-sm text-fg-muted">
          未读取到磁盘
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
