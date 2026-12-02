<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  AppWindow,
  ChevronDown,
  ChevronUp,
  CircleHelp,
  HardDrive,
  Info,
  MousePointer2,
  RefreshCw,
  Rocket,
  Settings,
  Sun,
  Zap,
} from "@lucide/vue";

const props = defineProps<{ active: string }>();
const emit = defineEmits<{
  (e: "update:active", value: string): void;
  (e: "menu", id: string): void;
}>();

interface DeviceInfo {
  name: string;
  osVersion: string;
}

const device = ref<DeviceInfo>({ name: "", osVersion: "" });

onMounted(async () => {
  try {
    device.value = await invoke<DeviceInfo>("get_device_info");
  } catch {
    // 读取失败时保留空值，界面显示占位符
  }
});

const tabs = [
  { id: "disk", label: "磁盘" },
  { id: "system", label: "系统" },
] as const;

const diskItems = [
  { id: "disk-overview", label: "磁盘概览", icon: HardDrive, ready: true },
  { id: "disk-plan", label: "磁盘规划", icon: HardDrive, ready: true },
  { id: "disk-usage", label: "磁盘占用", icon: HardDrive, ready: true },
];

const systemItems = [
  { id: "hardware", label: "硬件信息", icon: Activity, ready: true },
  { id: "system-optimize", label: "系统优化", icon: Zap, ready: true },
  { id: "default-apps", label: "默认应用", icon: AppWindow, ready: false },
  { id: "app-management", label: "应用管理", icon: AppWindow, ready: true },
  { id: "context-menu", label: "右键菜单", icon: MousePointer2, ready: false },
  { id: "startup", label: "启动项", icon: Rocket, ready: true },
];

const tab = ref<"disk" | "system">("system");
const items = ref(systemItems);

watch(
  () => props.active,
  (value) => {
    const inDisk = diskItems.some((item) => item.id === value);
    tab.value = inDisk ? "disk" : "system";
    items.value = inDisk ? diskItems : systemItems;
  },
  { immediate: true },
);

function switchTab(next: "disk" | "system") {
  if (tab.value === next) return;
  tab.value = next;
  items.value = next === "disk" ? diskItems : systemItems;
  emit("update:active", items.value[0].id);
}

const menuOpen = ref(false);
const triggerRef = ref<HTMLElement | null>(null);
const panelRef = ref<HTMLElement | null>(null);

/// 点击卡片外部时收起。卡片和触发按钮内部的点击不算。
function onDocumentClick(event: MouseEvent) {
  if (!menuOpen.value) return;
  const target = event.target as Node | null;
  if (!target) return;
  if (panelRef.value?.contains(target) || triggerRef.value?.contains(target)) {
    return;
  }
  menuOpen.value = false;
}

onMounted(() => document.addEventListener("click", onDocumentClick));
onBeforeUnmount(() => document.removeEventListener("click", onDocumentClick));

const menuItems = [
  { id: "settings", label: "设置", icon: Settings },
  { id: "appearance", label: "外观", icon: Sun },
  { id: "help", label: "帮助", icon: CircleHelp },
  { id: "update", label: "检查更新", icon: RefreshCw },
  { id: "about", label: "关于pc helm", icon: Info, tag: "0.1.0" },
] as const;

/// 底部菜单：设置跳页面，其余四项交给上层弹窗。
function onMenuClick(id: string) {
  menuOpen.value = false;
  if (id === "settings") {
    emit("update:active", "settings");
    return;
  }
  emit("menu", id);
}
</script>

<template>
  <aside
    class="relative flex h-full shrink-0 flex-col border-r border-border bg-surface"
    :style="{ width: 'var(--sidebar-width)' }"
  >
    <div class="flex h-14 items-center border-b border-border px-4">
      <span class="font-mono text-base font-semibold tracking-tight">PC HELM</span>
    </div>

    <div class="flex h-9 shrink-0 border-b border-border bg-bg" role="tablist">
      <button
        v-for="item in tabs"
        :key="item.id"
        class="focus-hard flex flex-1 items-center justify-center border-r border-border text-xs transition-colors duration-100 last:border-r-0"
        :class="
          tab === item.id
            ? 'cut-corner bg-accent font-semibold text-accent-fg'
            : 'text-fg-muted hover:text-fg'
        "
        role="tab"
        :aria-selected="tab === item.id"
        @click="switchTab(item.id)"
      >
        {{ item.label }}
      </button>
    </div>

    <nav class="flex-1 overflow-auto py-2">
      <button
        v-for="item in items"
        :key="item.id"
        class="focus-hard cut-corner relative flex h-9 w-full items-center gap-3 px-4 text-left text-sm transition-colors duration-100"
        :class="[
          active === item.id
            ? 'bg-accent font-semibold text-accent-fg'
            : 'text-fg-muted hover:bg-bg hover:text-fg',
          item.ready ? '' : 'opacity-40',
        ]"
        :aria-current="active === item.id ? 'page' : undefined"
        @click="emit('update:active', item.id)"
      >
        <component :is="item.icon" :size="14" :stroke-width="1.5" />
        <span>{{ item.label }}</span>
      </button>
    </nav>

    <div class="shrink-0 px-4 pb-4 pt-3">
      <button
        ref="triggerRef"
        class="focus-hard flex h-12 w-full items-center gap-2.5 border border-border bg-bg px-2.5 text-left transition-colors duration-100 hover:border-strong"
        :aria-expanded="menuOpen"
        @click="menuOpen = !menuOpen"
      >
        <span class="grid shrink-0 grid-cols-2 gap-0.5">
          <span v-for="n in 4" :key="n" class="block h-[7px] w-[7px] bg-fg" />
        </span>
        <span class="min-w-0 flex-1 truncate text-xs font-semibold">
          {{ device.name || "···" }}
        </span>
        <component
          :is="menuOpen ? ChevronDown : ChevronUp"
          :size="14"
          class="shrink-0 text-fg-muted"
        />
      </button>
    </div>

    <div
      v-if="menuOpen"
      ref="panelRef"
      class="absolute bottom-[76px] left-3 z-10 border border-strong bg-bg"
      style="width: 196px"
      role="menu"
    >
      <div class="flex items-center gap-2 border-b border-border px-2.5 py-2.5">
        <span class="grid shrink-0 grid-cols-2 gap-0.5">
          <span v-for="n in 4" :key="n" class="block h-2 w-2 bg-fg" />
        </span>
        <span class="min-w-0">
          <span class="block truncate text-[15px] font-semibold leading-tight tracking-tight">
            {{ device.name || "···" }}
          </span>
          <span class="mt-0.5 block truncate text-[11px] text-fg-faint">
            {{ device.osVersion }}
          </span>
        </span>
      </div>

      <button
        v-for="item in menuItems"
        :key="item.id"
        class="focus-hard flex h-[30px] w-full items-center gap-2 px-3 text-left text-[11px] transition-colors duration-100 hover:bg-surface"
        role="menuitem"
        @click="onMenuClick(item.id)"
      >
        <component :is="item.icon" :size="13" :stroke-width="1.3" class="shrink-0" />
        <span>{{ item.label }}</span>
        <span v-if="'tag' in item" class="ml-auto font-mono text-[11px] text-fg-faint">
          {{ item.tag }}
        </span>
      </button>
    </div>
  </aside>
</template>
