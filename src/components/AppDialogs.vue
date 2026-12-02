<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import {
  ArrowUpRight,
  Check,
  ExternalLink,
  Monitor,
  Moon,
  RefreshCw,
  Sun,
  X,
} from "@lucide/vue";
import UiButton from "./ui/UiButton.vue";
import UiDialog from "./ui/UiDialog.vue";
import { setTheme, type ThemeMode } from "../lib/theme";

interface AppSettings {
  version: number;
  scanDepth: number;
  minorThresholdMb: number;
  ignoredPaths: string[];
  theme: ThemeMode;
}

/// 当前打开的弹窗；null 表示都关着。
const current = ref<"appearance" | "help" | "update" | "about" | null>(null);

const theme = ref<ThemeMode>("system");
const themeError = ref("");

/// 更新检查状态。
type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "latest"; version: string }
  | { kind: "available"; version: string; url: string }
  | { kind: "failed"; reason: string };
const update = ref<UpdateState>({ kind: "idle" });

/// 版本号从应用元数据读，避免和 package.json / tauri.conf.json 脱节。
const currentVersion = ref("—");
const REPO = "sdzdrccc/pc-helm";
const REPO_URL = `https://github.com/${REPO}`;

const themeOptions: { id: ThemeMode; label: string; icon: typeof Sun }[] = [
  { id: "system", label: "跟随系统", icon: Monitor },
  { id: "light", label: "浅色", icon: Sun },
  { id: "dark", label: "深色", icon: Moon },
];

onMounted(async () => {
  try {
    currentVersion.value = await getVersion();
  } catch {
    // 读不到就保留占位符，不影响其它功能。
  }
});

/// 打开某个弹窗。
function open(kind: "appearance" | "help" | "update" | "about") {
  current.value = kind;
  if (kind === "appearance") {
    void loadTheme();
  }
}

function close() {
  current.value = null;
}

async function loadTheme() {
  try {
    const settings = await invoke<AppSettings>("get_settings");
    theme.value = settings.theme;
  } catch {
    // 读取失败就用当前值，不改动界面。
  }
}

async function chooseTheme(mode: ThemeMode) {
  themeError.value = "";
  theme.value = mode;
  setTheme(mode);

  // 落盘：读完整设置再回写，避免覆盖其它字段。
  try {
    const settings = await invoke<AppSettings>("get_settings");
    settings.theme = mode;
    await invoke("save_settings", { settings });
  } catch (e) {
    themeError.value = `已应用，但保存失败：${
      e instanceof Error ? e.message : String(e)
    }`;
  }
}

/// 用系统默认浏览器打开链接。
async function openUrl(url: string) {
  try {
    await invoke("open_url", { url });
  } catch {
    // 打不开就算了，用户可以从仓库地址自行访问。
  }
}

/// 检查更新：查 GitHub 最新 release，与本地版本比对。
async function checkUpdate() {
  update.value = { kind: "checking" };
  try {
    const response = await fetch(
      `https://api.github.com/repos/${REPO}/releases/latest`,
      { headers: { Accept: "application/vnd.github+json" } },
    );
    if (response.status === 404) {
      // 仓库没有发布过 Release 不等于「已是最新」。
      // 早先这里直接回 latest，等于把 404 当成成功，是假绿。
      update.value = {
        kind: "failed",
        reason: "仓库暂无 Release 记录，无法比对版本",
      };
      return;
    }
    if (!response.ok) {
      update.value = {
        kind: "failed",
        reason: `GitHub 返回 ${response.status}`,
      };
      return;
    }
    const data = (await response.json()) as {
      tag_name?: string;
      html_url?: string;
    };
    const latest = (data.tag_name ?? "").replace(/^v/i, "");
    if (!latest) {
      update.value = { kind: "failed", reason: "响应里没有版本号" };
      return;
    }
    if (compareVersions(latest, currentVersion.value) > 0) {
      update.value = {
        kind: "available",
        version: latest,
        url: data.html_url ?? REPO_URL,
      };
    } else {
      update.value = { kind: "latest", version: currentVersion.value };
    }
  } catch (e) {
    update.value = {
      kind: "failed",
      reason: e instanceof Error ? e.message : "网络请求失败",
    };
  }
}

/// 比较语义化版本。返回正数表示 a 更新。
function compareVersions(a: string, b: string): number {
  const pa = a.split(".").map((n) => Number.parseInt(n, 10) || 0);
  const pb = b.split(".").map((n) => Number.parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i += 1) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

const updateMessage = computed(() => {
  switch (update.value.kind) {
    case "checking":
      return "正在查询 GitHub…";
    case "latest":
      return `已是最新版本 ${update.value.version}`;
    case "available":
      return `发现新版本 ${update.value.version}`;
    case "failed":
      return `检查失败：${update.value.reason}`;
    default:
      return "点击下方按钮查询是否有新版本。";
  }
});

const helpSections = [
  {
    title: "磁盘",
    body: "概览看各盘容量；占用按实际分配字节统计目录大小；规划设定每块盘允许放什么，列出不符合规范的目录。",
  },
  {
    title: "系统",
    body: "硬件信息读各部件型号与容量；应用管理列出 LTSC 与原版的差异；启动项只读展示开机自启。",
  },
  {
    title: "设置",
    body: "侧边栏底部设备菜单进入。可调扫描深度、小额门槛，管理忽略列表与主题。",
  },
  {
    title: "只读原则",
    body: "当前所有功能均只读扫描，不修改系统。写入能力会在后续阶段随变更集机制开放。",
  },
];

defineExpose({ open });
</script>

<template>
  <!-- 外观 -->
  <UiDialog :open="current === 'appearance'" heading="外观" :width="420" @close="close">
    <p class="mb-3 text-xs text-fg-muted">
      界面只有黑白灰，无彩色。主题切换即时生效。
    </p>
    <div class="grid grid-cols-3 gap-2">
      <button
        v-for="option in themeOptions"
        :key="option.id"
        class="focus-hard flex h-16 flex-col items-center justify-center gap-1.5 border text-xs transition-colors duration-100"
        :class="
          theme === option.id
            ? 'border-strong bg-accent font-semibold text-accent-fg'
            : 'border-border text-fg-muted hover:border-strong hover:text-fg'
        "
        @click="chooseTheme(option.id)"
      >
        <component :is="option.icon" :size="16" />
        {{ option.label }}
      </button>
    </div>
    <p v-if="themeError" class="mt-3 text-xs">{{ themeError }}</p>
  </UiDialog>

  <!-- 帮助 -->
  <UiDialog :open="current === 'help'" heading="帮助" :width="560" @close="close">
    <div class="space-y-4">
      <div v-for="section in helpSections" :key="section.title">
        <h3 class="mb-1 text-sm font-semibold">{{ section.title }}</h3>
        <p class="text-xs leading-relaxed text-fg-muted">{{ section.body }}</p>
      </div>
      <div class="border-t border-border pt-3">
        <p class="text-xs text-fg-muted">
          数据位置：规范与设置都在
          <span class="font-mono">%LOCALAPPDATA%\PC Helm\</span>
        </p>
      </div>
    </div>
  </UiDialog>

  <!-- 检查更新 -->
  <UiDialog
    :open="current === 'update'"
    heading="检查更新"
    :width="440"
    @close="close"
  >
    <div class="flex items-center gap-3 py-1">
      <span
        class="flex h-8 w-8 shrink-0 items-center justify-center border border-border"
      >
        <Check v-if="update.kind === 'latest'" :size="16" />
        <ArrowUpRight v-else-if="update.kind === 'available'" :size="16" />
        <X v-else-if="update.kind === 'failed'" :size="16" />
        <span v-else class="font-mono text-xs">…</span>
      </span>
      <p class="text-sm">{{ updateMessage }}</p>
    </div>

    <p class="mt-3 text-xs text-fg-faint">
      当前版本 {{ currentVersion }} · 检查源 GitHub Releases
    </p>

    <template #footer>
      <UiButton variant="ghost" @click="close">关闭</UiButton>
      <UiButton
        v-if="update.kind === 'available'"
        variant="primary"
        @click="openUrl(update.url)"
      >
        <ExternalLink :size="13" />
        前往下载
      </UiButton>
      <UiButton
        v-else
        variant="primary"
        :disabled="update.kind === 'checking'"
        @click="checkUpdate"
      >
        <RefreshCw :size="13" :class="update.kind === 'checking' ? 'animate-spin' : ''" />
        {{ update.kind === 'checking' ? '查询中' : '检查' }}
      </UiButton>
    </template>
  </UiDialog>

  <!-- 关于 -->
  <UiDialog :open="current === 'about'" heading="关于 PC Helm" :width="460" @close="close">
    <div class="mb-4 flex items-baseline gap-2">
      <span class="font-mono text-lg font-semibold tracking-tight">PC HELM</span>
      <span class="font-mono text-xs text-fg-muted">v{{ currentVersion }}</span>
    </div>
    <p class="mb-4 text-xs leading-relaxed text-fg-muted">
      掌控电脑 —— 极简、精准、定向、专攻的 Windows 系统工具。
      把散落在系统各处的查看与管理能力收拢到一个界面。
    </p>

    <dl class="space-y-2 border-t border-border pt-3 text-xs">
      <div class="flex gap-3">
        <dt class="w-16 shrink-0 text-fg-faint">技术栈</dt>
        <dd>Rust · Tauri 2 · Vue 3 · Tailwind CSS 4</dd>
      </div>
      <div class="flex gap-3">
        <dt class="w-16 shrink-0 text-fg-faint">协议</dt>
        <dd>MIT</dd>
      </div>
      <div class="flex gap-3">
        <dt class="w-16 shrink-0 text-fg-faint">仓库</dt>
        <dd class="min-w-0">
          <button
            class="focus-hard flex items-center gap-1 break-all text-left hover:underline"
            @click="openUrl(REPO_URL)"
          >
            {{ REPO_URL }}
            <ExternalLink :size="11" class="shrink-0" />
          </button>
        </dd>
      </div>
      <div class="flex gap-3">
        <dt class="w-16 shrink-0 text-fg-faint">隐私</dt>
        <dd>无遥测，不联网上传任何数据</dd>
      </div>
    </dl>
  </UiDialog>
</template>
