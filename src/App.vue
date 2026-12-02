<script setup lang="ts">
import { ref } from "vue";
import UiSidebar from "./components/ui/UiSidebar.vue";
import AppManagementPage from "./pages/AppManagementPage.vue";
import DiskOverviewPage from "./pages/DiskOverviewPage.vue";
import DiskPlanPage from "./pages/DiskPlanPage.vue";
import DiskUsagePage from "./pages/DiskUsagePage.vue";
import HardwarePage from "./pages/HardwarePage.vue";
import StartupPage from "./pages/StartupPage.vue";
import PlaceholderPage from "./pages/PlaceholderPage.vue";

const active = ref("hardware");
</script>

<template>
  <div class="flex h-full w-full bg-bg text-fg">
    <UiSidebar v-model:active="active" />
    <HardwarePage v-if="active === 'hardware'" />
    <DiskOverviewPage v-else-if="active === 'disk-overview'" />
    <DiskPlanPage v-else-if="active === 'disk-plan'" />
    <DiskUsagePage v-else-if="active === 'disk-usage'" />
    <AppManagementPage v-else-if="active === 'app-management'" />
    <StartupPage v-else-if="active === 'startup'" />
    <PlaceholderPage v-else :id="active" />
  </div>
</template>
