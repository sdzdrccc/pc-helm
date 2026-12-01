<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, Search } from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";
import UiTag from "../components/ui/UiTag.vue";

interface PreinstalledApp {
  name: string;
  package: string;
  category: string;
  note: string;
}

const apps = ref<PreinstalledApp[]>([]);
const loading = ref(true);
const error = ref("");
const refreshing = ref(false);
const keyword = ref("");

async function load() {
  refreshing.value = true;
  error.value = "";
  try {
    apps.value = await invoke<PreinstalledApp[]>("list_preinstalled_apps");
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
    apps.value = [];
  } finally {
    loading.value = false;
    refreshing.value = false;
  }
}

onMounted(load);

function filtered() {
  const k = keyword.value.trim().toLowerCase();
  if (!k) return apps.value;
  return apps.value.filter(
    (a) =>
      a.name.toLowerCase().includes(k) ||
      a.package.toLowerCase().includes(k) ||
      a.category.toLowerCase().includes(k),
  );
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">应用管理</h1>
        <p class="mt-1 text-xs text-fg-muted">
          LTSC 精简版不含的预装应用 · 只读扫描
        </p>
      </div>
      <div class="flex items-center gap-3">
        <span class="text-xs text-fg-muted">
          命中 <span class="font-mono text-fg">{{ apps.length }}</span> 项
        </span>
        <UiButton variant="ghost" :disabled="refreshing" @click="load">
          <RefreshCw :size="14" />
          {{ refreshing ? "读取中" : "刷新" }}
        </UiButton>
      </div>
    </header>

    <div class="flex h-12 shrink-0 items-center gap-3 border-b border-border px-5">
      <div
        class="relative flex h-8 w-64 items-center border border-border focus-within:border-strong"
      >
        <Search :size="14" class="ml-2 shrink-0 text-fg-faint" />
        <input
          v-model="keyword"
          class="h-full w-full bg-transparent px-2 text-xs outline-none placeholder:text-fg-faint"
          placeholder="筛选名称或包名"
          aria-label="筛选预装应用"
        />
      </div>
      <span class="text-xs text-fg-faint">
        仅显示普通版预装、LTSC 精简版不含的应用
      </span>
    </div>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning border p-4 text-sm">
        读取失败：{{ error }}
      </div>

      <div v-else-if="loading" class="text-sm text-fg-muted">读取中…</div>

      <template v-else>
        <div
          class="grid h-8 grid-cols-[minmax(120px,1fr)_minmax(200px,1.6fr)_88px_minmax(120px,1fr)] items-center border-b border-strong text-xs font-semibold text-fg-muted"
        >
          <span>应用</span>
          <span>包名</span>
          <span>类别</span>
          <span>说明</span>
        </div>

        <div
          v-for="app in filtered()"
          :key="app.package"
          class="grid h-10 grid-cols-[minmax(120px,1fr)_minmax(200px,1.6fr)_88px_minmax(120px,1fr)] items-center border-b border-border text-sm"
        >
          <span class="truncate pr-3">{{ app.name }}</span>
          <span class="truncate pr-3 font-mono text-xs text-fg-muted">
            {{ app.package }}
          </span>
          <span>
            <UiTag>{{ app.category }}</UiTag>
          </span>
          <span class="truncate pr-3 text-xs text-fg-muted">{{ app.note }}</span>
        </div>

        <div
          v-if="filtered().length === 0"
          class="py-8 text-center text-sm text-fg-muted"
        >
          {{ apps.length === 0 ? "本机没有命中 LTSC 差异清单的应用" : "无匹配项" }}
        </div>
      </template>
    </div>

    <footer
      class="flex h-8 shrink-0 items-center border-t border-border px-5 text-xs text-fg-faint"
    >
      <span>静态清单匹配 · 只读 · 不提供卸载</span>
      <span class="ml-auto font-mono">pc-helm 0.1.0</span>
    </footer>
  </section>
</template>
