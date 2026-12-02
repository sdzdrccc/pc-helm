<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Channel } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronRight,
  CircleHelp,
  ExternalLink,
  EyeOff,
  RefreshCw,
  RotateCcw,
  Settings2,
} from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";
import UiTag from "../components/ui/UiTag.vue";

interface VolumePolicy {
  volumeId: string;
  drive: string;
  allowedTypes: string[];
}

interface PathOverride {
  path: string;
  contentType: string;
  note: string;
}

interface DiskSpec {
  version: number;
  updatedAt: string;
  volumes: VolumePolicy[];
  overrides: PathOverride[];
}

interface Finding {
  path: string;
  name: string;
  volume: string;
  contentType: string;
  confidence: string;
  evidence: string;
  bytes: number;
  fileCount: number;
  status: "violation" | "minor" | "unknown" | "stale" | "compliant";
  reason: string;
  suggestedVolume: string;
  lastWrite: number | null;
}

interface PlanScan {
  volumeCount: number;
  checked: number;
  violations: number;
  stale: number;
  unknown: number;
  minor: number;
  findings: Finding[];
  elapsedMs: number;
}

interface PlanProgress {
  checked: number;
  path: string;
}

const TYPES = [
  { key: "system", label: "系统" },
  { key: "application", label: "应用" },
  { key: "game", label: "游戏" },
  { key: "project", label: "项目" },
  { key: "cache", label: "缓存" },
  { key: "userData", label: "用户数据" },
  { key: "media", label: "媒体" },
  { key: "archive", label: "归档" },
] as const;

const tab = ref<"spec" | "result">("spec");
const spec = ref<DiskSpec | null>(null);
const scan = ref<PlanScan | null>(null);
const scanning = ref(false);
const progress = ref(0);
const elapsed = ref(0);
const error = ref("");
const dirty = ref(false);

/// 折叠的盘：键为 "分组名:盘符"，默认全部展开。
const collapsed = ref<Set<string>>(new Set());

function toggleCollapse(key: string) {
  const next = new Set(collapsed.value);
  if (next.has(key)) next.delete(key);
  else next.add(key);
  collapsed.value = next;
}

function isCollapsed(key: string): boolean {
  return collapsed.value.has(key);
}

/// 忽略某目录：加入忽略列表，之后不再提示。
async function ignoreItem(item: Finding) {
  error.value = "";
  try {
    await invoke("ignore_path", { path: item.path });
    // 本地先移出列表，避免重扫才能看到效果。
    if (scan.value) {
      scan.value.findings = scan.value.findings.filter(
        (f) => f.path !== item.path,
      );
      scan.value.violations = Math.max(0, scan.value.violations - 1);
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

/// 在系统资源管理器中打开目录。
async function openDir(path: string) {
  try {
    await invoke("open_directory", { path });
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

/// 按状态分组。
const violations = computed(() =>
  (scan.value?.findings ?? []).filter((f) => f.status === "violation"),
);
const stale = computed(() =>
  (scan.value?.findings ?? []).filter((f) => f.status === "stale"),
);
const unknowns = computed(() =>
  (scan.value?.findings ?? []).filter((f) => f.status === "unknown"),
);
const minors = computed(() =>
  (scan.value?.findings ?? []).filter((f) => f.status === "minor"),
);

/// 按盘分组，键为盘符，组内保持占用降序（后端已排好）。
function groupByVolume(items: Finding[]): [string, Finding[]][] {
  const groups = new Map<string, Finding[]>();
  for (const item of items) {
    const list = groups.get(item.volume) ?? [];
    list.push(item);
    groups.set(item.volume, list);
  }
  return Array.from(groups.entries()).sort((a, b) => a[0].localeCompare(b[0]));
}

/// 按盘分组违规项。
const violationsByVolume = computed(() => groupByVolume(violations.value));
const staleByVolume = computed(() => groupByVolume(stale.value));
const unknownByVolume = computed(() => groupByVolume(unknowns.value));

function typeLabel(key: string): string {
  return TYPES.find((t) => t.key === key)?.label ?? key;
}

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

async function loadSpec() {
  error.value = "";
  try {
    spec.value = await invoke<DiskSpec>("get_spec");
    dirty.value = false;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

/// 切换某个盘的允许类型。C 盘强制仅系统，不可改。
function toggleType(volume: VolumePolicy, key: string) {
  if (volume.drive.toUpperCase() === "C") return;
  const index = volume.allowedTypes.indexOf(key);
  if (index >= 0) {
    volume.allowedTypes.splice(index, 1);
  } else {
    volume.allowedTypes.push(key);
  }
  dirty.value = true;
}

async function save() {
  if (!spec.value) return;
  error.value = "";
  try {
    // 后端 save_spec 只返回 ()，不要拿它的返回值覆盖本地 spec。
    await invoke("save_spec", { spec: spec.value });
    dirty.value = false;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function reset() {
  error.value = "";
  try {
    spec.value = await invoke<DiskSpec>("reset_spec");
    dirty.value = false;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function runScan() {
  if (dirty.value) await save();
  scanning.value = true;
  error.value = "";
  progress.value = 0;
  elapsed.value = 0;

  // 后端只在扫描完成时给总耗时；这里自己计时，扫描中也能看到秒数。
  const startedAt = Date.now();
  const timer = window.setInterval(() => {
    elapsed.value = Math.floor((Date.now() - startedAt) / 1000);
  }, 200);

  const channel = new Channel<PlanProgress>();
  channel.onmessage = (msg) => {
    progress.value = msg.checked;
  };

  try {
    scan.value = await invoke<PlanScan>("scan_plan", { progress: channel });
    tab.value = "result";
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    window.clearInterval(timer);
    scanning.value = false;
  }
}

/// 给未知目录指定类型。
async function assignType(finding: Finding, key: string) {
  error.value = "";
  try {
    const next = await invoke<DiskSpec>("set_override", {
      spec: spec.value,
      path: finding.path,
      contentType: key,
      note: "用户手动指定",
    });
    spec.value = next;
    finding.status = "compliant";
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

onMounted(loadSpec);
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">磁盘规划</h1>
        <p class="mt-1 text-xs text-fg-muted">
          设定各盘规范 · 列出不符合的目录 · 只读不迁移
        </p>
      </div>
      <div class="flex items-center gap-3">
        <UiButton v-if="dirty" variant="primary" @click="save">
          <Check :size="14" />
          保存规范
        </UiButton>
        <UiButton variant="ghost" :disabled="scanning" @click="runScan">
          <RefreshCw :size="14" />
          {{
            scanning
              ? `扫描中 ${elapsed}s · ${progress} 个目录`
              : "开始扫描"
          }}
        </UiButton>
      </div>
    </header>

    <div
      class="flex h-9 shrink-0 items-center gap-1 border-b border-border px-5"
      role="tablist"
    >
      <button
        v-for="item in [
          { id: 'spec', label: '规范设定' },
          { id: 'result', label: '扫描结果' },
        ]"
        :key="item.id"
        class="focus-hard flex h-7 items-center gap-1.5 border px-3 text-xs transition-colors duration-100"
        :class="
          tab === item.id
            ? 'cut-corner border-strong bg-accent font-semibold text-accent-fg'
            : 'border-border text-fg-muted hover:border-strong hover:text-fg'
        "
        role="tab"
        :aria-selected="tab === item.id"
        @click="tab = item.id as 'spec' | 'result'"
      >
        <component :is="item.id === 'spec' ? Settings2 : CircleHelp" :size="12" />
        {{ item.label }}
      </button>
    </div>

    <div v-if="error" class="outline-warning mx-5 mt-4 border p-3 text-sm">
      {{ error }}
    </div>

    <!-- 规范设定 -->
    <div v-if="tab === 'spec'" class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <p class="mb-4 text-xs text-fg-muted">
        勾选每块盘允许存放的内容类型。C 盘为系统盘，强制仅允许系统内容。
      </p>

      <div
        v-for="volume in spec?.volumes ?? []"
        :key="volume.volumeId"
        class="mb-3 border border-border"
      >
        <div
          class="flex h-9 items-center justify-between border-b border-border bg-surface px-3"
        >
          <span class="font-mono text-sm font-semibold">{{ volume.volumeId }}</span>
          <UiTag v-if="volume.drive.toUpperCase() === 'C'">系统盘 · 锁定</UiTag>
          <span v-else class="text-xs text-fg-faint">
            已选 {{ volume.allowedTypes.length }} 类
          </span>
        </div>
        <div class="flex flex-wrap gap-2 p-3">
          <button
            v-for="type in TYPES"
            :key="type.key"
            class="focus-hard flex h-8 items-center gap-1.5 border px-3 text-xs transition-colors duration-100"
            :class="[
              volume.allowedTypes.includes(type.key)
                ? 'border-strong bg-accent font-semibold text-accent-fg'
                : 'border-border text-fg-muted hover:border-strong hover:text-fg',
              volume.drive.toUpperCase() === 'C' && type.key !== 'system'
                ? 'cursor-not-allowed opacity-40'
                : '',
            ]"
            :disabled="volume.drive.toUpperCase() === 'C' && type.key !== 'system'"
            @click="toggleType(volume, type.key)"
          >
            <span class="inline-flex w-3 shrink-0 justify-center">
              <Check
                v-if="volume.allowedTypes.includes(type.key)"
                :size="12"
              />
            </span>
            {{ type.label }}
          </button>
        </div>
      </div>

      <div class="mt-4 flex items-center gap-3">
        <UiButton variant="ghost" @click="reset">
          <RotateCcw :size="14" />
          恢复默认
        </UiButton>
        <span v-if="dirty" class="text-xs text-fg-muted">有未保存的修改</span>
      </div>
    </div>

    <!-- 扫描结果 -->
    <div v-else class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="!scan" class="text-sm text-fg-muted">
        尚未扫描。点击顶部「开始扫描」。
      </div>

      <template v-else>
        <div
          class="mb-5 grid grid-cols-5 gap-3 border border-border p-3 text-xs"
        >
          <div>
            <div class="text-fg-muted">检查目录</div>
            <div class="mt-1 font-mono text-base font-semibold">
              {{ scan.checked }}
            </div>
          </div>
          <div>
            <div class="text-fg-muted">违规</div>
            <div class="mt-1 font-mono text-base font-semibold">
              {{ scan.violations }}
            </div>
          </div>
          <div>
            <div class="text-fg-muted">疑似残留</div>
            <div class="mt-1 font-mono text-base font-semibold">
              {{ scan.stale }}
            </div>
          </div>
          <div>
            <div class="text-fg-muted">待确认</div>
            <div class="mt-1 font-mono text-base font-semibold">
              {{ scan.unknown }}
            </div>
          </div>
          <div>
            <div class="text-fg-muted">小额</div>
            <div class="mt-1 font-mono text-base font-semibold">
              {{ scan.minor }}
            </div>
          </div>
        </div>

        <p class="mb-4 text-xs text-fg-faint">
          大小为快速统计的逻辑大小（递归前 8 层），用于判断目录量级；
          精确的实际占用请看「磁盘占用」页。
        </p>

        <!-- 违规 -->
        <div v-if="violations.length > 0" class="mb-6">
          <h2 class="mb-2 flex items-center gap-2 text-sm font-semibold">
            <AlertTriangle :size="14" />
            不符合规范
            <UiTag kind="danger">{{ violations.length }}</UiTag>
          </h2>

          <div v-for="group in violationsByVolume" :key="group[0]" class="mb-4">
            <button
              class="focus-hard flex h-7 w-full items-center gap-2 border-b border-strong text-left text-xs font-semibold text-fg-muted transition-colors duration-100 hover:text-fg"
              @click="toggleCollapse(`violation:${group[0]}`)"
            >
              <component
                :is="
                  isCollapsed(`violation:${group[0]}`) ? ChevronRight : ChevronDown
                "
                :size="12"
              />
              {{ group[0] }}
              <span class="font-normal">（{{ group[1].length }}）</span>
            </button>
            <template v-if="!isCollapsed(`violation:${group[0]}`)">
              <div
                v-for="item in group[1]"
                :key="item.path"
                class="grid grid-cols-[minmax(160px,1fr)_64px_90px_minmax(150px,1fr)_52px_24px_24px] items-center gap-2 border-b border-border py-2 text-xs"
              >
                <span class="min-w-0 truncate" :title="item.path">
                  {{ item.name }}
                </span>
                <span class="text-fg-muted">
                  {{ typeLabel(item.contentType) }}
                </span>
                <span class="font-mono">{{ formatBytes(item.bytes) }}</span>
                <span
                  class="min-w-0 truncate text-fg-muted"
                  :title="item.evidence"
                >
                  {{ item.evidence }}
                </span>
                <span class="font-mono text-right">
                  {{ item.suggestedVolume || "—" }}
                </span>
                <button
                  class="focus-hard flex h-5 w-5 items-center justify-center text-fg-muted transition-colors duration-100 hover:text-fg"
                  :title="`打开 ${item.path}`"
                  @click="openDir(item.path)"
                >
                  <ExternalLink :size="12" />
                </button>
                <button
                  class="focus-hard flex h-5 w-5 items-center justify-center text-fg-muted transition-colors duration-100 hover:text-fg"
                  :title="`忽略 ${item.path}：不再提示`"
                  @click="ignoreItem(item)"
                >
                  <EyeOff :size="12" />
                </button>
              </div>
            </template>
          </div>
        </div>

        <!-- 疑似残留 -->
        <div v-if="stale.length > 0" class="mb-6">
          <h2 class="mb-2 flex items-center gap-2 text-sm font-semibold">
            疑似残留
            <UiTag kind="warning">{{ stale.length }}</UiTag>
          </h2>
          <div v-for="group in staleByVolume" :key="group[0]" class="mb-3">
            <button
              class="focus-hard flex h-7 w-full items-center gap-2 border-b border-strong text-left text-xs font-semibold text-fg-muted transition-colors duration-100 hover:text-fg"
              @click="toggleCollapse(`stale:${group[0]}`)"
            >
              <component
                :is="isCollapsed(`stale:${group[0]}`) ? ChevronRight : ChevronDown"
                :size="12"
              />
              {{ group[0] }}
              <span class="font-normal">（{{ group[1].length }}）</span>
            </button>
            <template v-if="!isCollapsed(`stale:${group[0]}`)">
              <div
                v-for="item in group[1]"
                :key="item.path"
                class="grid grid-cols-[minmax(180px,1fr)_100px_minmax(220px,1fr)_24px] items-center gap-2 border-b border-border py-2 text-xs"
              >
                <span class="min-w-0 truncate" :title="item.path">
                  {{ item.name }}
                </span>
                <span class="font-mono">{{ formatBytes(item.bytes) }}</span>
                <span
                  class="min-w-0 truncate text-fg-muted"
                  :title="item.evidence"
                >
                  {{ item.evidence }}
                </span>
                <button
                  class="focus-hard flex h-5 w-5 items-center justify-center text-fg-muted transition-colors duration-100 hover:text-fg"
                  :title="`打开 ${item.path}`"
                  @click="openDir(item.path)"
                >
                  <ExternalLink :size="12" />
                </button>
              </div>
            </template>
          </div>
        </div>

        <!-- 待确认 -->
        <div v-if="unknowns.length > 0">
          <h2 class="mb-2 flex items-center gap-2 text-sm font-semibold">
            待确认
            <UiTag>{{ unknowns.length }}</UiTag>
          </h2>
          <p class="mb-2 text-xs text-fg-faint">
            无法识别类型，不算违规。可指定类型，之后不再重复询问。
          </p>
          <div v-for="group in unknownByVolume" :key="group[0]" class="mb-3">
            <button
              class="focus-hard flex h-7 w-full items-center gap-2 border-b border-strong text-left text-xs font-semibold text-fg-muted transition-colors duration-100 hover:text-fg"
              @click="toggleCollapse(`unknown:${group[0]}`)"
            >
              <component
                :is="
                  isCollapsed(`unknown:${group[0]}`) ? ChevronRight : ChevronDown
                "
                :size="12"
              />
              {{ group[0] }}
              <span class="font-normal">（{{ group[1].length }}）</span>
            </button>
            <template v-if="!isCollapsed(`unknown:${group[0]}`)">
              <div
                v-for="item in group[1].slice(0, 60)"
                :key="item.path"
                class="grid grid-cols-[minmax(160px,1fr)_90px_minmax(240px,1fr)_24px] items-center gap-2 border-b border-border py-2 text-xs"
              >
                <span class="min-w-0 truncate" :title="item.path">
                  {{ item.name }}
                </span>
                <span class="font-mono">{{ formatBytes(item.bytes) }}</span>
                <div class="flex min-w-0 gap-1">
                  <button
                    v-for="type in TYPES.filter((t) => t.key !== 'system')"
                    :key="type.key"
                    class="focus-hard shrink-0 border border-border px-1.5 py-0.5 text-fg-muted transition-colors duration-100 hover:border-strong hover:text-fg"
                    @click="assignType(item, type.key)"
                  >
                    {{ type.label }}
                  </button>
                </div>
                <button
                  class="focus-hard flex h-5 w-5 items-center justify-center text-fg-muted transition-colors duration-100 hover:text-fg"
                  :title="`打开 ${item.path}`"
                  @click="openDir(item.path)"
                >
                  <ExternalLink :size="12" />
                </button>
              </div>
              <div
                v-if="group[1].length > 60"
                class="py-2 text-xs text-fg-faint"
              >
                仅显示前 60 项，该盘共 {{ group[1].length }} 项
              </div>
            </template>
          </div>
        </div>

        <!-- 小额违规：不符合规范但体量太小，搬移不划算 -->
        <div v-if="minors.length > 0" class="mt-6">
          <h2 class="mb-2 flex items-center gap-2 text-sm font-semibold">
            小额违规
            <UiTag>{{ minors.length }}</UiTag>
          </h2>
          <p class="mb-2 text-xs text-fg-faint">
            不符合规范，但小于 100 MB，搬移收益低于风险，不建议处理。列出仅供了解。
          </p>
          <div
            v-for="item in minors"
            :key="item.path"
            class="grid grid-cols-[minmax(180px,1fr)_100px_minmax(220px,1fr)] items-center gap-2 border-b border-border py-1.5 text-xs text-fg-muted"
          >
            <span class="min-w-0 truncate" :title="item.path">
              {{ item.volume }} · {{ item.name }}
            </span>
            <span class="font-mono">{{ formatBytes(item.bytes) }}</span>
            <span class="min-w-0 truncate" :title="item.evidence">
              {{ typeLabel(item.contentType) }}
            </span>
          </div>
        </div>

        <div
          v-if="
            violations.length === 0 &&
            stale.length === 0 &&
            unknowns.length === 0 &&
            minors.length === 0
          "
          class="py-8 text-center text-sm text-fg-muted"
        >
          全部目录符合规范
        </div>
      </template>
    </div>

    <footer
      class="flex h-8 shrink-0 items-center gap-4 border-t border-border px-5 text-xs text-fg-faint"
    >
      <span>只读扫描 · 不迁移 · 不上传</span>
      <span v-if="scan" class="ml-auto font-mono">
        {{ scan.elapsedMs }}ms
      </span>
      <span v-else class="ml-auto font-mono">pc-helm 0.1.0</span>
    </footer>
  </section>
</template>
