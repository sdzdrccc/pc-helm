<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Check,
  RefreshCw,
  ShieldCheck,
  Square,
  SquareCheck,
  TimerOff,
  ToggleLeft,
  ToggleRight,
} from "@lucide/vue";
import UiButton from "../components/ui/UiButton.vue";
import UiTag from "../components/ui/UiTag.vue";

interface UpdatePauseStatus {
  paused: boolean;
  until: string;
  daysLeft: number;
}

interface DefenderStatus {
  serviceEnabled: boolean;
  realtimeEnabled: boolean;
  tamperProtected: boolean;
  error: string | null;
}

interface TweakItem {
  id: string;
  group: string;
  title: string;
  detail: string;
  optimized: boolean;
  needsExplorer: boolean;
  blocked: boolean;
}

const pause = ref<UpdatePauseStatus | null>(null);
const defender = ref<DefenderStatus | null>(null);
const tweaks = ref<TweakItem[]>([]);
const loading = ref(true);
const busy = ref("");
const error = ref("");
const notice = ref("");
/// 被系统独占保护、无法通过注册表修改的项。
const protectedTitle = ref("");

/// 有开关改动需要重启资源管理器。
const needsExplorer = ref(false);

/// 按分组聚合开关，保持定义顺序。
const groups = computed(() => {
  const map = new Map<string, TweakItem[]>();
  for (const item of tweaks.value) {
    const list = map.get(item.group) ?? [];
    list.push(item);
    map.set(item.group, list);
  }
  return Array.from(map.entries());
});

/// 提示是否显示：只在「该项仍未完成」时提示。
/// 用户去设置里改完、回来刷新后，项变成已完成，提示自动消失。
const protectedVisible = computed(() => {
  if (!protectedTitle.value) return false;
  const item = tweaks.value.find((t) => t.title === protectedTitle.value);
  return item ? !item.optimized : false;
});

/// 已优化的项数。
const optimizedCount = computed(
  () => tweaks.value.filter((item) => item.optimized).length,
);

async function loadAll() {
  loading.value = true;
  error.value = "";
  try {
    const [pauseResult, defenderResult, tweakResult] = await Promise.all([
      invoke<UpdatePauseStatus>("get_update_pause"),
      invoke<DefenderStatus>("get_defender_status"),
      invoke<{ items: TweakItem[] }>("list_tweaks"),
    ]);
    pause.value = pauseResult;
    defender.value = defenderResult;
    tweaks.value = tweakResult.items;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function pauseOneYear() {
  busy.value = "pause";
  error.value = "";
  notice.value = "";
  try {
    await invoke("pause_update_one_year");
    notice.value = "已暂停。需要在弹出的窗口里允许管理员权限才会生效。";
    await loadAll();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = "";
  }
}

async function resumeUpdate() {
  busy.value = "resume";
  error.value = "";
  notice.value = "";
  try {
    await invoke("resume_update");
    notice.value = "已恢复更新。同样需要管理员权限。";
    await loadAll();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = "";
  }
}

async function toggleDefender() {
  if (!defender.value) return;
  const next = !defender.value.realtimeEnabled;
  busy.value = "defender";
  error.value = "";
  notice.value = "";
  try {
    await invoke("set_defender_realtime", { enable: next });
    notice.value = next ? "已开启实时保护。" : "已关闭实时保护。";
    await loadAll();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = "";
  }
}

async function toggleTweak(item: TweakItem) {
  busy.value = item.id;
  error.value = "";
  notice.value = "";
  try {
    const outcome = await invoke<"direct" | "elevated" | "systemProtected">(
      "set_tweak",
      { id: item.id, optimize: !item.optimized },
    );
    protectedTitle.value = "";
    await loadAll();

    if (outcome === "systemProtected") {
      protectedTitle.value = item.title;
      return;
    }
    if (item.needsExplorer) {
      needsExplorer.value = true;
    }
    if (outcome === "elevated") {
      notice.value = `「${item.title}」已通过管理员权限写入。`;
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = "";
  }
}

/// 打开任务栏设置页，用于系统保护项的手动调整。
async function openTaskbarSettings() {
  try {
    await invoke("open_settings_page", { uri: "ms-settings:taskbar" });
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function restartExplorer() {
  busy.value = "explorer";
  error.value = "";
  try {
    await invoke("restart_explorer");
    needsExplorer.value = false;
    notice.value = "资源管理器已重启，改动已生效。";
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = "";
  }
}

onMounted(loadAll);
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col">
    <header
      class="flex h-16 shrink-0 items-center justify-between border-b border-border px-5"
    >
      <div>
        <h1 class="text-lg font-semibold leading-none">系统优化</h1>
        <p class="mt-1 text-xs text-fg-muted">
          关掉不用的功能 · 减少内存占用与广告 · 每项都可单独恢复
        </p>
      </div>
      <UiButton variant="ghost" :disabled="loading" @click="loadAll">
        <RefreshCw :size="14" :class="loading ? 'animate-spin' : ''" />
        刷新
      </UiButton>
    </header>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      <div v-if="error" class="outline-warning mb-4 border p-3 text-sm">
        {{ error }}
      </div>
      <div v-if="notice" class="mb-4 flex items-start gap-2 border border-border p-3 text-xs">
        <Check :size="13" class="mt-0.5 shrink-0" />
        <span>{{ notice }}</span>
      </div>

      <div
        v-if="protectedVisible"
        class="outline-warning mb-4 space-y-2 border p-3 text-xs"
      >
        <div class="flex items-start gap-2">
          <AlertTriangle :size="13" class="mt-0.5 shrink-0" />
          <span>
            「{{ protectedTitle }}」被系统独占保护。Win11 25H2 起，UAC 开启时
            任务栏相关设置在注册表层不允许第三方写入（管理员权限也不行），
            必须在任务栏设置里手动调整；改完回到这里点「刷新」即可，提示会自动消失。
          </span>
        </div>
        <div class="pl-5">
          <UiButton variant="ghost" @click="openTaskbarSettings">
            打开任务栏设置
          </UiButton>
        </div>
      </div>

      <div v-if="loading" class="text-sm text-fg-muted">读取中…</div>

      <template v-else>
        <!-- Windows 更新 -->
        <div class="mb-5 border border-border">
          <div
            class="flex h-9 items-center justify-between border-b border-border bg-surface px-3"
          >
            <span class="flex items-center gap-2 text-sm font-semibold">
              <TimerOff :size="14" />
              Windows 更新
            </span>
            <UiTag v-if="pause?.paused" kind="warning">已暂停</UiTag>
          </div>

          <div class="p-3">
            <div v-if="pause?.paused" class="mb-3">
              <p class="text-sm">
                已暂停到 <span class="font-mono">{{ pause.until.slice(0, 10) }}</span>
                <span class="ml-2 text-xs text-fg-muted">
                  还剩约 {{ pause.daysLeft }} 天
                </span>
              </p>
            </div>
            <p v-else class="mb-3 text-sm text-fg-muted">
              当前未暂停，系统会自动检查并安装更新。
            </p>

            <div class="flex items-center gap-2">
              <UiButton
                v-if="!pause?.paused"
                variant="primary"
                :disabled="busy === 'pause'"
                @click="pauseOneYear"
              >
                {{ busy === "pause" ? "处理中…" : "暂停更新一年" }}
              </UiButton>
              <UiButton
                v-else
                variant="ghost"
                :disabled="busy === 'resume'"
                @click="resumeUpdate"
              >
                {{ busy === "resume" ? "处理中…" : "恢复更新" }}
              </UiButton>
              <span class="text-xs text-fg-faint">需要管理员权限</span>
            </div>

            <p class="mt-3 text-xs leading-relaxed text-fg-muted">
              走微软预留的官方暂停机制：不禁用更新服务、不影响商店、不影响手动打补丁，
              随时可以恢复。缺点是无法获得安全更新，请自行权衡。
            </p>
          </div>
        </div>

        <!-- 安全中心 -->
        <div class="mb-5 border border-border">
          <div
            class="flex h-9 items-center justify-between border-b border-border bg-surface px-3"
          >
            <span class="flex items-center gap-2 text-sm font-semibold">
              <ShieldCheck :size="14" />
              安全中心
            </span>
            <UiTag v-if="defender?.error" kind="warning">读取失败</UiTag>
          </div>

          <div class="p-3">
            <div v-if="defender?.error" class="text-xs text-fg-muted">
              {{ defender.error }}
            </div>

            <template v-else-if="defender">
              <dl class="mb-3 space-y-1.5 text-xs">
                <div class="flex gap-3">
                  <dt class="w-20 shrink-0 text-fg-faint">实时保护</dt>
                  <dd>{{ defender.realtimeEnabled ? "开启" : "关闭" }}</dd>
                </div>
                <div class="flex gap-3">
                  <dt class="w-20 shrink-0 text-fg-faint">篡改防护</dt>
                  <dd>
                    {{ defender.tamperProtected ? "开启" : "关闭" }}
                    <span v-if="defender.tamperProtected" class="ml-1 text-fg-faint">
                      （开启时无法通过程序修改）
                    </span>
                  </dd>
                </div>
              </dl>

              <div class="flex items-center gap-2">
                <UiButton
                  variant="ghost"
                  :disabled="busy === 'defender'"
                  @click="toggleDefender"
                >
                  {{
                    busy === "defender"
                      ? "处理中…"
                      : defender.realtimeEnabled
                        ? "关闭实时保护"
                        : "开启实时保护"
                  }}
                </UiButton>
                <span
                  v-if="defender.tamperProtected && defender.realtimeEnabled"
                  class="text-xs text-fg-faint"
                >
                  需先到安全中心手动关闭篡改防护
                </span>
              </div>

              <div class="mt-3 flex items-start gap-2 border-t border-border pt-3">
                <AlertTriangle :size="13" class="mt-0.5 shrink-0 text-fg-muted" />
                <p class="text-xs leading-relaxed text-fg-muted">
                  本工具不提供「卸载 Defender」。Win11 上它是系统组件，没有官方卸载途径；
                  删注册表键的做法可能导致系统更新失败、安全中心打不开，甚至需要重装系统。
                  关闭实时保护后重启可能自动恢复，这属于系统行为。
                </p>
              </div>
            </template>
          </div>
        </div>

        <!-- 清爽开关 -->
        <div class="mb-2 flex items-center justify-between">
          <h2 class="flex items-center gap-2 text-sm font-semibold">
            清爽开关
            <UiTag>{{ optimizedCount }} / {{ tweaks.length }}</UiTag>
          </h2>
          <UiButton
            v-if="needsExplorer"
            variant="primary"
            :disabled="busy === 'explorer'"
            @click="restartExplorer"
          >
            {{ busy === "explorer" ? "重启中…" : "重启资源管理器生效" }}
          </UiButton>
        </div>

        <div
          v-for="[group, items] in groups"
          :key="group"
          class="mb-4 border border-border"
        >
          <div
            class="flex h-8 items-center gap-2 border-b border-border bg-surface px-3 text-xs font-semibold"
          >
            {{ group }}
            <span class="font-normal text-fg-faint">
              {{ items.filter((i) => i.optimized).length }}/{{ items.length }}
            </span>
          </div>

          <div
            v-for="item in items"
            :key="item.id"
            class="flex items-start gap-3 border-b border-border px-3 py-2.5 last:border-b-0"
            :class="
              item.blocked
                ? ''
                : 'cursor-pointer transition-colors duration-100 hover:bg-surface'
            "
            role="button"
            :tabindex="item.blocked ? -1 : 0"
            @click="!item.blocked && toggleTweak(item)"
            @keydown.enter="!item.blocked && toggleTweak(item)"
          >
            <component
              :is="item.optimized ? SquareCheck : Square"
              :size="15"
              class="mt-0.5 shrink-0"
              :class="item.optimized ? 'text-fg' : 'text-fg-faint'"
            />
            <span class="min-w-0 flex-1">
              <span class="block text-xs font-medium">{{ item.title }}</span>
              <span class="mt-0.5 block text-xs text-fg-muted">
                {{ item.blocked ? "当前系统版本已由系统接管，无法通过此工具修改。" : item.detail }}
              </span>
            </span>

            <!-- 被系统接管：直接给跳转，不让人白点 -->
            <button
              v-if="item.blocked"
              class="focus-hard shrink-0 whitespace-nowrap text-[11px] underline"
              @click.stop="openTaskbarSettings"
            >
              打开任务栏设置
            </button>
            <template v-else>
              <span
                v-if="item.needsExplorer"
                class="shrink-0 text-[11px] text-fg-faint"
              >
                需重启资源管理器
              </span>
              <component
                :is="item.optimized ? ToggleRight : ToggleLeft"
                :size="16"
                class="shrink-0"
                :class="item.optimized ? 'text-fg' : 'text-fg-faint'"
              />
            </template>
          </div>
        </div>

        <p class="mt-2 text-xs leading-relaxed text-fg-faint">
          这些开关改的是当前用户注册表，不改系统服务。
          主界面以普通权限运行；个别开关需要管理员时，会弹一次授权框，
          由独立的辅助进程完成，主界面不会常驻高权限。
        </p>
        <p class="mt-1 text-xs leading-relaxed text-fg-faint">
          不做的项：禁用 Windows Search（搜索会明显变慢）、禁用 Edge 服务（WebView2 应用会受影响）、
          改 msconfig 处理器个数（伪优化，那是在限制核心数）。
        </p>
      </template>
    </div>
  </section>
</template>
