<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, ChevronRight, RefreshCw } from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";

interface HardwareItem {
  label: string;
  value: string;
  group?: string;
}

interface HardwareSection {
  title: string;
  summary: string;
  items: HardwareItem[];
}

const sections = ref<HardwareSection[]>([]);
const loading = ref(true);
const error = ref("");
const refreshing = ref(false);
const expanded = ref<string | null>("处理器");

async function load() {
  refreshing.value = true;
  error.value = "";
  try {
    // 后端异常时可能返回 null，不能直接当数组用。
    const result = await invoke<HardwareSection[] | null>("get_hardware_info");
    sections.value = result ?? [];
    if (sections.value.length > 0 && expanded.value === null) {
      expanded.value = sections.value[0].title;
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
    sections.value = [];
  } finally {
    loading.value = false;
    refreshing.value = false;
  }
}

onMounted(load);

function toggle(title: string) {
  expanded.value = expanded.value === title ? null : title;
}

/// 多设备条目：同一设备的连续条目只在首条前渲染分组标题。
function showGroup(items: HardwareItem[], index: number): boolean {
  const current = items[index]?.group;
  if (!current) return false;
  if (index === 0) return true;
  return items[index - 1].group !== current;
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">硬件信息</h1>
        <p class="mt-1 text-xs text-fg-muted">
          本机硬件详情 · 点击分类展开
        </p>
      </div>
      <UiButton variant="ghost" :disabled="refreshing" @click="load">
        <RefreshCw :size="14" />
        {{ refreshing ? "读取中" : "重新检测" }}
      </UiButton>
    </header>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning border p-4 text-sm">
        读取失败：{{ error }}
      </div>

      <div v-else-if="loading" class="text-sm text-fg-muted">读取中…</div>

      <template v-else>
        <div
          v-for="section in sections"
          :key="section.title"
          class="border-b border-border"
        >
          <button
            class="focus-hard flex h-12 w-full items-center gap-3 pr-3 text-left transition-colors duration-100 hover:bg-surface"
            :aria-expanded="expanded === section.title"
            @click="toggle(section.title)"
          >
            <component
              :is="expanded === section.title ? ChevronDown : ChevronRight"
              :size="14"
              class="shrink-0 text-fg-muted"
            />
            <span class="w-20 shrink-0 text-sm font-semibold">
              {{ section.title }}
            </span>
            <span class="min-w-0 flex-1 truncate text-sm text-fg-muted">
              {{ section.summary }}
            </span>
          </button>

          <div
            v-if="expanded === section.title"
            class="grid grid-cols-[120px_1fr] gap-y-2 pb-4 pl-9 pr-3 text-sm"
          >
            <template v-for="(entry, index) in section.items" :key="index">
              <div
                v-if="showGroup(section.items, index)"
                class="col-span-2 mt-3 border-t border-border pt-2 text-xs font-semibold text-fg-muted"
                :class="index === 0 ? 'mt-0' : ''"
              >
                {{ entry.group }}
              </div>
              <span class="text-fg-muted">{{ entry.label }}</span>
              <span class="break-all">{{ entry.value || "—" }}</span>
            </template>
          </div>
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
