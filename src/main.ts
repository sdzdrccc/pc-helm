import { createApp } from "vue";
import App from "./App.vue";
import "./assets/tokens.css";
import "./assets/main.css";
import { applyThemeOnBoot } from "./lib/theme";

// 先定主题再挂载，避免首屏闪一下亮色。
applyThemeOnBoot();

createApp(App).mount("#app");
