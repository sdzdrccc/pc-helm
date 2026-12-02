<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Check,
  FolderOpen,
  RotateCcw,
  Settings2,
  Trash2,
} from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";
import UiTag from "../components/ui/UiTag.vue";

interface AppSettings {
  version: number;
  scanDepth: number;
  minorThresholdMb: number;
  ignoredPaths: string[];
}

const DEPTH_MIN = 3;
const DEPTH_MAX = 24;
const THRESHOLD_MAX = 10240;

const settings = ref<AppSettings | null>(null);
const saved = ref<AppSettings | null>(null);
const error = ref("");
const notice = ref("");

/// 有未保存修改。
const dirty = computed(() => {
  if (!settings.value || !saved.value) return false;
  return JSON.stringify(settings.value) !== JSON.stringify(saved.value);
});

async function load() {
  error.value = "";
  try {
    const value = await invoke<AppSettings>("get_settings");
    settings.value = value;
    saved.value = JSON.parse(JSON.stringify(value));
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function save() {
  if (!settings.value) return;
  error.value = "";
  notice.value = "";
  try {
    const value = await invoke<AppSettings>("save_settings", {
      settings: settings.value,
    });
    settings.value = value;
    saved.value = JSON.parse(JSON.stringify(value));
    notice.value = "已保存。下次扫描生效。";
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function reset() {
  if (!settings.value) return;
  settings.value = {
    version: settings.value.version,
    scanDepth: 8,
    minorThresholdMb: 100,
    ignoredPaths: settings.value.ignoredPaths,
  };
}

async function unignore(path: string) {
  error.value = "";
  try {
    const value = await invoke<AppSettings>("unignore_path", { path });
    settings.value = value;
    saved.value = JSON.parse(JSON.stringify(value));
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

/// 目录名，用于列表显示。
function baseName(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

onMounted(load);
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">设置</h1>
        <p class="mt-1 text-xs text-fg-muted">
          扫描策略与忽略列表 · 改完对下次扫描生效
        </p>
      </div>
      <UiButton v-if="dirty" variant="primary" @click="save">
        <Check :size="14" />
        保存
      </UiButton>
    </header>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning mb-4 border p-3 text-sm">
        {{ error }}
      </div>
      <div v-if="notice" class="mb-4 border border-strong p-3 text-xs">
        {{ notice }}
      </div>

      <div v-if="!settings" class="text-sm text-fg-muted">读取设置中…</div>

      <template v-else>
        <!-- 扫描深度 -->
        <div class="mb-5 border border-border">
          <div
            class="flex h-9 items-center justify-between border-b border-border bg-surface px-3"
          >
            <span class="text-sm font-semibold">扫描深度</span>
            <span class="font-mono text-xs text-fg-muted">
              {{ settings.scanDepth }} 层
            </span>
          </div>
          <div class="p-3">
            <p class="mb-3 text-xs text-fg-muted">
              统计目录占用时向下递归的层数。越深越准，也越慢。
              实测 8 层覆盖约 93% 的数据量、全盘约 9 秒。
            </p>
            <input
              v-model.number="settings.scanDepth"
              type="range"
              :min="DEPTH_MIN"
              :max="DEPTH_MAX"
              step="1"
              class="range-hard w-full"
            />
            <div class="mt-1 flex justify-between font-mono text-[11px] text-fg-faint">
              <span>{{ DEPTH_MIN }}</span>
              <span>{{ DEPTH_MAX }}</span>
            </div>
          </div>
        </div>

        <!-- 小额阈值 -->
        <div class="mb-5 border border-border">
          <div
            class="flex h-9 items-center justify-between border-b border-border bg-surface px-3"
          >
            <span class="text-sm font-semibold">小额门槛</span>
            <span class="font-mono text-xs text-fg-muted">
              {{ settings.minorThresholdMb }} MB
            </span>
          </div>
          <div class="p-3">
            <p class="mb-3 text-xs text-fg-muted">
              不符合规范但小于此值的目录，归入「小额违规」，不计入需处理清单。
              设 0 表示全部都算违规。
            </p>
            <input
              v-model.number="settings.minorThresholdMb"
              type="range"
              :min="0"
              :max="THRESHOLD_MAX"
              step="10"
              class="range-hard w-full"
            />
            <div class="mt-1 flex justify-between font-mono text-[11px] text-fg-faint">
              <span>0</span>
              <span>{{ THRESHOLD_MAX }} MB</span>
            </div>
          </div>
        </div>

        <!-- 忽略列表 -->
        <div class="mb-5 border border-border">
          <div
            class="flex h-9 items-center justify-between border-b border-border bg-surface px-3"
          >
            <span class="text-sm font-semibold">忽略的目录</span>
            <UiTag>{{ settings.ignoredPaths.length }}</UiTag>
          </div>
          <div class="p-3">
            <p class="mb-3 text-xs text-fg-muted">
              这些目录即使不符合规范也不再提示。占用的磁盘空间仍照常统计。
            </p>
            <div v-if="settings.ignoredPaths.length === 0" class="text-xs text-fg-faint">
              暂无。在「磁盘规划」的违规项上点击「忽略」即可添加。
            </div>
            <div
              v-for="path in settings.ignoredPaths"
              :key="path"
              class="flex items-center gap-2 border-b border-border py-2 last:border-b-0"
            >
              <FolderOpen :size="13" class="shrink-0 text-fg-muted" />
              <span class="min-w-0 flex-1 truncate text-xs" :title="path">
                {{ baseName(path) }}
              </span>
              <span class="max-w-[45%] truncate font-mono text-[11px] text-fg-faint" :title="path">
                {{ path }}
              </span>
              <button
                class="focus-hard flex h-5 w-5 shrink-0 items-center justify-center text-fg-muted transition-colors duration-100 hover:text-fg"
                :title="'不再忽略'"
                @click="unignore(path)"
              >
                <Trash2 :size="12" />
              </button>
            </div>
          </div>
        </div>

        <div class="flex items-center gap-3">
          <UiButton variant="ghost" @click="reset">
            <RotateCcw :size="14" />
            恢复默认值
          </UiButton>
          <span v-if="dirty" class="text-xs text-fg-muted">有未保存的修改</span>
        </div>
      </template>
    </div>

    <footer
      class="flex h-8 shrink-0 items-center gap-4 border-t border-border px-5 text-xs text-fg-faint"
    >
      <Settings2 :size="12" />
      <span>设置保存在 %LOCALAPPDATA%\PC Helm\settings.json</span>
      <span class="ml-auto font-mono">v{{ settings?.version ?? 1 }}</span>
    </footer>
  </section>
</template>
