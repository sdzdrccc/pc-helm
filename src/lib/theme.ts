/// 界面主题模式。
export type ThemeMode = "system" | "light" | "dark";

const STORAGE_KEY = "pc-helm:theme";

/// 把主题作用到文档根元素。
///
/// `system` 时移除属性，交给 CSS 的 prefers-color-scheme 判断；
/// 手动模式写 data-theme，覆盖系统偏好。
export function applyTheme(mode: ThemeMode) {
  const root = document.documentElement;
  if (mode === "system") {
    root.removeAttribute("data-theme");
  } else {
    root.dataset.theme = mode;
  }
}

/// 启动时尽早应用主题，避免首屏闪烁。
///
/// 设置文件的权威来源在后端，但那是异步 IPC；
/// 这里先用 localStorage 的镜像值顶上，等设置加载完再校正一次。
export function applyThemeOnBoot() {
  const cached = localStorage.getItem(STORAGE_KEY);
  const mode: ThemeMode =
    cached === "light" || cached === "dark" || cached === "system"
      ? cached
      : "system";
  applyTheme(mode);
}

/// 应用并记住主题。
export function setTheme(mode: ThemeMode) {
  applyTheme(mode);
  localStorage.setItem(STORAGE_KEY, mode);
}
