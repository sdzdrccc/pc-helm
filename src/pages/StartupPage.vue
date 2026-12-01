<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, ChevronRight, RefreshCw, Search } from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";
import UiTag from "../components/ui/UiTag.vue";

interface StartupEntry {
  name: string;
  command: string;
  scope: string;
  location: string;
}

const entries = ref<StartupEntry[]>([]);
const loading = ref(true);
const refreshing = ref(false);
const error = ref("");
const keyword = ref("");
const expanded = ref<string | null>(null);

async function load() {
  refreshing.value = true;
  error.value = "";
  try {
    entries.value = await invoke<StartupEntry[]>("list_startup_entries");
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
    entries.value = [];
  } finally {
    loading.value = false;
    refreshing.value = false;
  }
}

onMounted(load);

const filtered = computed(() => {
  const k = keyword.value.trim().toLowerCase();
  if (!k) return entries.value;
  return entries.value.filter(
    (e) =>
      e.name.toLowerCase().includes(k) || e.command.toLowerCase().includes(k),
  );
});

const counts = computed(() => ({
  total: entries.value.length,
  user: entries.value.filter((e) => e.scope === "HKCU").length,
  machine: entries.value.filter((e) => e.scope === "HKLM").length,
}));

function key(e: StartupEntry) {
  return `${e.scope}::${e.name}`;
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">启动项</h1>
        <p class="mt-1 text-xs text-fg-muted">注册表 Run 键 · 只读扫描</p>
      </div>
      <div class="flex items-center gap-3 text-xs text-fg-muted">
        <span class="font-mono">{{ counts.total }} 项</span>
        <span class="h-4 w-px bg-border" />
        <span>用户 {{ counts.user }} · 本机 {{ counts.machine }}</span>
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
          placeholder="筛选名称或命令"
          aria-label="筛选启动项"
        />
      </div>
      <UiButton variant="ghost" :disabled="refreshing" @click="load">
        <RefreshCw :size="14" />
        {{ refreshing ? "读取中" : "刷新" }}
      </UiButton>
    </div>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning border p-4 text-sm">
        读取失败：{{ error }}
      </div>

      <div v-else-if="loading" class="text-sm text-fg-muted">读取中…</div>

      <template v-else>
        <div
          class="grid h-8 grid-cols-[minmax(160px,1fr)_80px_minmax(240px,2fr)_24px] items-center border-b border-strong text-xs font-semibold text-fg-muted"
        >
          <span>名称</span>
          <span>作用域</span>
          <span>命令</span>
          <span />
        </div>

        <template v-for="entry in filtered" :key="key(entry)">
          <button
            class="grid h-10 w-full grid-cols-[minmax(160px,1fr)_80px_minmax(240px,2fr)_24px] items-center border-b border-border text-left text-sm transition-colors duration-100 hover:bg-surface"
            @click="expanded = expanded === key(entry) ? null : key(entry)"
          >
            <span class="truncate pr-3">{{ entry.name }}</span>
            <span>
              <UiTag>{{ entry.scope === "HKCU" ? "用户" : "本机" }}</UiTag>
            </span>
            <span class="truncate pr-3 font-mono text-xs text-fg-muted">
              {{ entry.command }}
            </span>
            <component
              :is="expanded === key(entry) ? ChevronDown : ChevronRight"
              :size="14"
            />
          </button>
          <div
            v-if="expanded === key(entry)"
            class="border-b border-border bg-surface px-4 py-3 text-xs"
          >
            <div class="grid grid-cols-[80px_1fr] gap-y-2">
              <span class="text-fg-faint">完整命令</span>
              <span class="break-all font-mono">{{ entry.command }}</span>
              <span class="text-fg-faint">注册表位置</span>
              <span class="break-all font-mono">{{ entry.location }}</span>
              <span class="text-fg-faint">安全说明</span>
              <span class="text-fg-muted">
                本页只读。启用 / 禁用属于系统写入，将在阶段 3 以变更集方式提供。
              </span>
            </div>
          </div>
        </template>

        <div
          v-if="filtered.length === 0"
          class="py-8 text-center text-sm text-fg-muted"
        >
          {{ entries.length === 0 ? "未读取到启动项" : "无匹配项" }}
        </div>
      </template>
    </div>

    <footer
      class="flex h-8 shrink-0 items-center border-t border-border px-5 text-xs text-fg-faint"
    >
      <span>阶段 1 · 链路验证</span>
      <span class="ml-auto font-mono">pc-helm 0.1.0</span>
    </footer>
  </section>
</template>
