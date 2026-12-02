<script setup lang="ts">
import { computed, ref } from "vue";
import type { Component } from "vue";
import AppDialogs from "./components/AppDialogs.vue";
import UiSidebar from "./components/ui/UiSidebar.vue";
import AppManagementPage from "./pages/AppManagementPage.vue";
import DiskOverviewPage from "./pages/DiskOverviewPage.vue";
import DiskPlanPage from "./pages/DiskPlanPage.vue";
import DiskUsagePage from "./pages/DiskUsagePage.vue";
import HardwarePage from "./pages/HardwarePage.vue";
import SettingsPage from "./pages/SettingsPage.vue";
import StartupPage from "./pages/StartupPage.vue";
import SystemOptimizePage from "./pages/SystemOptimizePage.vue";
import PlaceholderPage from "./pages/PlaceholderPage.vue";

const active = ref("hardware");

const dialogs = ref<InstanceType<typeof AppDialogs> | null>(null);

const pages: Record<string, Component> = {
  hardware: HardwarePage,
  "system-optimize": SystemOptimizePage,
  "disk-overview": DiskOverviewPage,
  "disk-plan": DiskPlanPage,
  "disk-usage": DiskUsagePage,
  "app-management": AppManagementPage,
  startup: StartupPage,
  settings: SettingsPage,
};

/// 当前页面。未实现的模块落到占位页。
const currentPage = computed<Component>(
  () => pages[active.value] ?? PlaceholderPage,
);

/// 只有占位页需要 id 参数。
const pageProps = computed(() =>
  currentPage.value === PlaceholderPage ? { id: active.value } : {},
);
</script>

<template>
  <div class="flex h-full w-full bg-bg text-fg">
    <UiSidebar
      v-model:active="active"
      @menu="(id: string) => dialogs?.open(id as 'appearance' | 'help' | 'update' | 'about')"
    />
    <!-- KeepAlive：切菜单不销毁页面实例。
         否则扫描结果、滚动位置全丢，回来还得重扫一遍。
         key 用菜单 id：占位页被多个菜单复用，没有 key 会互相污染。 -->
    <KeepAlive>
      <component :is="currentPage" :key="active" v-bind="pageProps" />
    </KeepAlive>
    <AppDialogs ref="dialogs" />
  </div>
</template>
