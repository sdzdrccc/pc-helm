<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Channel } from "@tauri-apps/api/core";
import {
  ChevronRight,
  Folder,
  FileText,
  HardDrive,
  RefreshCw,
  X,
} from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";

interface UsageNode {
  name: string;
  path: string;
  isDir: boolean;
  bytes: number;
  logicalBytes: number;
  fileCount: number;
}

interface UsageProgress {
  path: string;
  bytes: number;
  logicalBytes: number;
  fileCount: number;
  isDir: boolean;
}

interface UsageScan {
  path: string;
  entries: UsageNode[];
  totalBytes: number;
  totalLogicalBytes: number;
  totalFiles: number;
  elapsedMs: number;
  skippedLinks: number;
  deniedDirs: number;
  hardlinkDupes: number;
}

interface DiskInfo {
  letter: string;
  label: string;
  totalGb: number;
  freeGb: number;
}

const disks = ref<DiskInfo[]>([]);
const current = ref("");
const entries = ref<UsageNode[]>([]);
const scanning = ref(false);
const error = ref("");
const elapsed = ref(0);
const totalBytes = ref(0);
const totalLogicalBytes = ref(0);
const totalFiles = ref(0);
const skippedLinks = ref(0);
const deniedDirs = ref(0);
const hardlinkDupes = ref(0);

/// 列表中最大的条目，占比条的基准。
const maxBytes = computed(() =>
  entries.value.reduce((max, node) => Math.max(max, node.bytes), 0),
);

/// 面包屑：从盘符到当前目录。
const crumbs = computed(() => {  const path = current.value;
  if (!path) return [];
  const clean = path.replace(/[\\/]+$/, "");
  // 盘符根：路径形如 "C:"，其下没有子级。
  const parts = clean.split(/[\\/]/).filter(Boolean);
  const out: { label: string; path: string }[] = [];
  let acc = "";
  for (const part of parts) {
    acc = acc ? `${acc}\\${part}` : part;
    out.push({ label: part, path: acc });
  }
  return out;
});

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const index = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );
  const value = bytes / Math.pow(1024, index);
  return `${value.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}

/// 相对列表中最大项的占比条宽度。
/// 用最大值而非总量做基准，大目录之间的对比才看得出差别。
function ratio(node: UsageNode): number {
  const base = maxBytes.value || 1;
  return Math.min(100, Math.max(0, (node.bytes / base) * 100));
}

async function loadDisks() {
  try {
    disks.value = await invoke<DiskInfo[]>("list_disks");
  } catch {
    disks.value = [];
  }
}

async function scan(path: string) {
  if (!path) return;
  scanning.value = true;
  error.value = "";
  entries.value = [];
  current.value = path;
  const startedAt = Date.now();

  // 后端只在扫描结束时返回总耗时，这里自己计时，扫描中也能看到进度。
  const timer = window.setInterval(() => {
    elapsed.value = Date.now() - startedAt;
  }, 200);

  const progress = new Channel<UsageProgress>();
  progress.onmessage = (msg) => {
    // 逐个回填，让界面边扫边出结果。
    const found = entries.value.find((item) => item.path === msg.path);
    if (found) {
      found.bytes = msg.bytes;
      found.logicalBytes = msg.logicalBytes;
      found.fileCount = msg.fileCount;
    } else {
      entries.value.push({
        name: msg.path.split(/[\\/]/).pop() ?? msg.path,
        path: msg.path,
        isDir: msg.isDir,
        bytes: msg.bytes,
        logicalBytes: msg.logicalBytes,
        fileCount: msg.fileCount,
      });
      // 按占用降序，扫描过程中列表也保持有序。
      entries.value.sort((a, b) => b.bytes - a.bytes);
    }
  };

  try {
    const result = await invoke<UsageScan>("scan_usage", {
      path,
      progress,
    });
    entries.value = result.entries;
    totalBytes.value = result.totalBytes;
    totalLogicalBytes.value = result.totalLogicalBytes;
    totalFiles.value = result.totalFiles;
    elapsed.value = result.elapsedMs;
    skippedLinks.value = result.skippedLinks;
    deniedDirs.value = result.deniedDirs;
    hardlinkDupes.value = result.hardlinkDupes;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
    entries.value = [];
  } finally {
    window.clearInterval(timer);
    scanning.value = false;
  }
}

async function cancelScan() {
  try {
    await invoke("cancel_usage_scan");
  } catch {
    // 取消失败时忽略，扫描自然会结束。
  }
}

function openDisk(letter: string) {
  scan(`${letter}\\`);
}

function openDir(node: UsageNode) {
  if (!node.isDir) return;
  scan(node.path);
}

function goUp() {
  const path = current.value.replace(/[\\/]+$/, "");
  const index = path.lastIndexOf("\\");
  if (index <= 0) {
    scan(`${path.slice(0, 1)}\\`);
    return;
  }
  scan(path.slice(0, index));
}

onMounted(async () => {
  await loadDisks();
  const first = disks.value[0];
  if (first) openDisk(first.letter);
});
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">磁盘占用</h1>
        <p class="mt-1 text-xs text-fg-muted">
          实际磁盘占用 · 按簇分配后的真实字节
        </p>
      </div>
      <div class="flex items-center gap-3">
        <div v-if="scanning" class="text-right text-xs text-fg-muted">
          <div>扫描中<span class="font-mono"> {{ elapsed }}ms</span></div>
        </div>
        <div v-else-if="totalBytes > 0" class="text-right text-xs text-fg-muted">
          <div>
            实际
            <span class="font-mono text-fg">{{ formatBytes(totalBytes) }}</span>
          </div>
          <div>
            逻辑
            <span class="font-mono">{{ formatBytes(totalLogicalBytes) }}</span>
          </div>
        </div>
        <UiButton v-if="scanning" variant="ghost" @click="cancelScan">
          <X :size="14" />
          取消
        </UiButton>
        <UiButton
          v-else
          variant="ghost"
          :disabled="!current"
          @click="scan(current)"
        >
          <RefreshCw :size="14" />
          重新扫描
        </UiButton>
      </div>
    </header>

    <div class="flex h-9 shrink-0 items-center gap-1 border-b border-border px-5">
      <button
        class="focus-hard flex h-7 items-center gap-1.5 border border-border px-2 text-xs text-fg-muted transition-colors duration-100 hover:border-strong hover:text-fg"
        @click="goUp"
      >
        <ChevronRight :size="12" class="rotate-180" />
        上一级
      </button>
      <template v-for="(crumb, index) in crumbs" :key="crumb.path">
        <span class="text-fg-faint">/</span>
        <button
          class="focus-hard px-1 text-xs transition-colors duration-100"
          :class="
            index === crumbs.length - 1
              ? 'font-semibold text-fg'
              : 'text-fg-muted hover:text-fg'
          "
          @click="scan(crumb.path + (crumb.path.length <= 2 ? '\\' : ''))"
        >
          {{ crumb.label }}
        </button>
      </template>
    </div>

    <div class="flex h-9 shrink-0 items-center gap-2 border-b border-border px-5">
      <button
        v-for="disk in disks"
        :key="disk.letter"
        class="focus-hard flex h-7 items-center gap-1.5 border px-2 text-xs transition-colors duration-100"
        :class="
          current.startsWith(disk.letter)
            ? 'border-strong bg-accent font-semibold text-accent-fg'
            : 'border-border text-fg-muted hover:border-strong hover:text-fg'
        "
        @click="openDisk(disk.letter)"
      >
        <HardDrive :size="12" />
        {{ disk.letter }}
      </button>
    </div>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning border p-4 text-sm">
        扫描失败：{{ error }}
      </div>

      <template v-else>
        <div
          class="grid grid-cols-[minmax(200px,1fr)_120px_minmax(160px,1fr)_80px] items-center border-b border-strong text-xs font-semibold text-fg-muted"
        >
          <span>名称</span>
          <span class="text-right">实际占用</span>
          <span class="px-3">占比</span>
          <span class="text-right">文件数</span>
        </div>

        <div
          v-for="node in entries"
          :key="node.path"
          class="grid grid-cols-[minmax(200px,1fr)_120px_minmax(160px,1fr)_80px] items-center border-b border-border text-sm transition-colors duration-100"
          :class="node.isDir ? 'cursor-pointer hover:bg-surface' : ''"
          @click="openDir(node)"
        >
          <span class="flex min-w-0 items-center gap-2 py-2 pr-3">
            <component
              :is="node.isDir ? Folder : FileText"
              :size="13"
              :stroke-width="1.5"
              class="shrink-0 text-fg-muted"
            />
            <span class="truncate">{{ node.name }}</span>
          </span>
          <span class="text-right font-mono">
            {{ formatBytes(node.bytes) }}
          </span>
          <span class="px-3">
            <span class="block h-2 w-full border border-border">
              <span
                class="block h-full bg-fg"
                :style="{ width: `${ratio(node)}%` }"
              />
            </span>
          </span>
          <span class="text-right font-mono text-xs text-fg-muted">
            {{ node.fileCount }}
          </span>
        </div>

        <div
          v-if="!scanning && entries.length === 0"
          class="py-8 text-center text-sm text-fg-muted"
        >
          该目录为空或没有可读取的子项
        </div>

        <div v-if="scanning" class="py-8 text-center text-sm text-fg-muted">
          统计中…已列出 {{ entries.length }} 项
        </div>
      </template>
    </div>

    <footer
      class="flex h-8 shrink-0 items-center gap-4 border-t border-border px-5 text-xs text-fg-faint"
    >
      <span>只读扫描 · 不上传</span>
      <span v-if="skippedLinks > 0">
        跳过链接 <span class="font-mono">{{ skippedLinks }}</span>
      </span>
      <span v-if="deniedDirs > 0">
        无权限目录 <span class="font-mono">{{ deniedDirs }}</span>
      </span>
      <span v-if="hardlinkDupes > 0">
        硬链接去重 <span class="font-mono">{{ hardlinkDupes }}</span>
      </span>
      <span class="ml-auto font-mono">pc-helm 0.1.0</span>
    </footer>
  </section>
</template>
