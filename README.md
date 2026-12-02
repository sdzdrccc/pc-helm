<div align="center">

# PC Helm

**掌控电脑 —— 极简、精准、定向、专攻的 Windows 系统工具**

<img alt="Windows 10 / 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-2563eb?logo=windows&logoColor=white">
<img alt="Rust" src="https://img.shields.io/badge/Rust-1.98-ce422b?logo=rust&logoColor=white">
<img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri&logoColor=white">
<img alt="Vue 3" src="https://img.shields.io/badge/Vue-3-42b883?logo=vuedotjs&logoColor=white">
<img alt="Tailwind CSS 4" src="https://img.shields.io/badge/Tailwind-4-38bdf8?logo=tailwindcss&logoColor=white">
<br>
<img alt="Read-only scan" src="https://img.shields.io/badge/scan-read--only-16a34a">
<img alt="No telemetry" src="https://img.shields.io/badge/telemetry-none-2563eb">
<img alt="License MIT" src="https://img.shields.io/badge/license-MIT-0e9f6e">
<img alt="Stage" src="https://img.shields.io/badge/stage-1%20%2F%203-f59e0b">

</div>

---

## 简介

把散落在系统各处的「掌控电脑」能力收拢到一个界面里：硬件、磁盘、应用、启动项。

**这是一个全新项目**，不复用 `sdz-disk-helm` 的 C# 代码，不延续旧架构。旧项目保持原样，作为功能与踩坑参照。

## 功能进度

| 模块 | 分组 | 状态 |
|---|---|---|
| 硬件检测 | 系统 | 已完成 |
| 磁盘概览 | 磁盘 | 已完成 |
| 磁盘占用 | 磁盘 | 已完成（实际占用口径） |
| 磁盘规划 | 磁盘 | 已完成（规范对照 · 只读） |
| 应用管理（LTSC 差异清单） | 系统 | 已完成 |
| 启动项 | 系统 | 已完成（只读） |
| 设置 | — | 已完成（扫描策略 · 忽略列表） |
| 默认应用 | 系统 | 待开发 |
| 右键菜单 | 系统 | 暂缓 |

> 已完成项均为**只读扫描**，不修改系统。写入能力将在阶段 3 随变更集机制一起开放。

### 磁盘占用的口径

「占用」指**磁盘上真正分配的字节**（按簇分配），不是文件自称的逻辑大小：

- NTFS **压缩文件**：逻辑 7.0 MB，磁盘实际占 6.9 MB —— 逻辑大小会骗人。
- NTFS **稀疏文件**：逻辑可能几百 MB，实际只占几 MB。
- 取数用 `GetFileInformationByHandleEx(FileStandardInfo)` 的 `AllocationSize`，
  与资源管理器「大小 on 磁盘」一致。

三条必须遵守的规则：

1. **跳过重解析点**（符号链接 / Junction）—— 不跳会无限递归且重复计入同一份数据。
2. **硬链接只计一次** —— 同一份 NTFS 记录在磁盘上只占一份空间。
3. **吞掉权限错误** —— 系统目录读不到是常态，不该让整个扫描崩掉。

### 设置

侧边栏底部设备菜单 → 设置。

- **扫描深度**：3–24 层，默认 8。越深越准也越慢（8 层覆盖约 93% 数据量、全盘约 9 秒）。
- **小额门槛**：0–10240 MB，默认 100。低于此值的违规归入「小额违规」，不计入需处理清单。
- **忽略列表**：在磁盘规划的违规项上点「忽略」，之后不再提示；占用的空间仍照常统计。

设置存在 `%LOCALAPPDATA%\PC Helm\settings.json`，与规范文件同目录。

## 技术栈

| 层 | 选型 | 说明 |
|---|---|---|
| 系统层 | Rust | 内存安全；微软官方维护的 `windows-rs`（Windows 系统接口绑定）覆盖注册表、服务、计划任务、Shell |
| 桌面壳 | Tauri 2 | 用网页技术做桌面程序；系统自带 WebView2（网页显示组件），不进包 |
| 界面 | Vue 3 + TypeScript | 组件化界面 |
| 样式 | Tailwind CSS 4 | 原子化样式框架 |
| 图标 | Lucide | 线性图标，契合棱角风格 |

**依赖管理**：Cargo（Rust 包管理）+ npm（前端包管理）。

## 视觉定位：极简黑白 · 锋利棱角

### 四条铁律

1. **无彩色** — 只用黑、白、灰。状态不靠颜色表达，靠形状、纹理、图标、文字。
2. **零圆角** — 默认圆角 `0px`，上限 `2px`。拒绝卡片式的圆润感。
3. **硬边界** — 靠 `1px` 实线和明暗层次划分区域，不靠阴影和渐变。
4. **无装饰** — 每个元素都必须有功能。没有纯装饰的图形、动画、留白。

### 色彩令牌

只使用以下语义令牌，禁止在组件里写死颜色值。

| 令牌 | 亮色 | 暗色 | 用途 |
|---|---|---|---|
| `--bg` | `#FFFFFF` | `#0A0A0A` | 窗口底色 |
| `--surface` | `#F5F5F5` | `#141414` | 卡片、列表区 |
| `--surface-raised` | `#FFFFFF` | `#1C1C1C` | 悬浮层、弹窗 |
| `--fg` | `#000000` | `#FAFAFA` | 主文字 |
| `--fg-muted` | `#666666` | `#A3A3A3` | 次要文字 |
| `--fg-faint` | `#999999` | `#666666` | 提示文字 |
| `--border` | `#E5E5E5` | `#333333` | 常规分隔线 |
| `--border-strong` | `#000000` | `#FAFAFA` | 强调边框 |
| `--accent` | `#000000` | `#FFFFFF` | 反色强调（选中、主按钮） |
| `--accent-fg` | `#FFFFFF` | `#000000` | 反色上的文字 |

**状态不用颜色**：危险 = 斜纹填充 + 实心方块图标；警告 = 虚线边框 + 文字标注；成功 = 对勾图标 + 文字；禁用 = 不透明度 40%。

### 几何与字体

| 令牌 | 值 |
|---|---|
| `--radius` | `0px`（上限 `2px`，仅限开关滑块） |
| `--border-width` | `1px`（强调 `2px`） |
| `--space-unit` | `4px`，派生 `8 / 12 / 16 / 24 / 32` |
| `--row-height` | `40px`（列表行），`48px`（分组行） |
| `--sidebar-width` | `220px` |
| `--page-padding` | `20px` |

- 中文：`Microsoft YaHei` / `Noto Sans CJK SC`；英文与数字：`JetBrains Mono`
- 字号：`12 / 14 / 16 / 20 / 28px`；字重：`400` / `600`

**标志性元素：切角**。主按钮和选中态使用 `clip-path` 切掉右下角 6px，是整套界面锋利感的来源，仅用于这两处。

### 交互

- 悬浮态：只改边框和背景明暗，不位移、不缩放
- 选中态：反色，或左侧 `2px` 实心竖条
- 焦点态：`2px` 实线边框，不使用光晕
- 过渡时长：`≤ 120ms`，线性

### 反面清单

禁止圆角卡片、阴影、渐变、毛玻璃、任何彩色、emoji、悬挂/弹性动画、原生 `title` 提示。由 `scripts/check-style.mjs` 自动检查。

## 架构

```
pc-helm/
├── src-tauri/                  # Rust 系统层
│   ├── src/
│   │   ├── commands/           # 前端调用入口
│   │   ├── system/             # 注册表 / 设备 / 硬件 / 磁盘 / 应用 / 启动项
│   │   ├── safety/             # 变更集 / 备份 / 撤销（阶段 3）
│   │   └── models/             # 数据模型
│   └── Cargo.toml
├── src/                        # Vue 3 界面层
│   ├── assets/tokens.css       # 视觉令牌唯一来源
│   ├── components/ui/          # 基础组件
│   ├── pages/                  # 功能页面
│   └── App.vue
├── scripts/
│   ├── check-style.mjs         # 样式守护脚本
│   └── gen-icons.py            # 图标生成（纯标准库）
├── build.bat                   # 双击打包（自动关旧进程）
└── README.md
```

### 磁盘规划

用户设定「每块盘允许放什么类型的内容」，工具扫描全盘，列出不符合规范的目录。设计规格见 `docs/DISK-PLAN-DESIGN.md`。

- **八类内容**：系统 / 应用 / 游戏 / 项目 / 缓存 / 用户数据 / 媒体 / 归档。
- **默认规范**：C 系统+用户数据；D 应用+游戏+缓存；E 游戏+项目+媒体；F 项目+归档+游戏。用户可改，C 盘限定在这两类之内。
- **按优先级识别**（命中即停）：用户指定 → 残留判定 → 上下文规则 → 路径规则 → 目录特征；都不命中就是「待确认」，不硬猜。
  - 上下文规则按**位置语义**推断：AppData 下的目录就是应用数据、用户主目录下的就是用户数据，
    不需要给每个软件单独建规则。这一条把待确认从 440 降到 8。
- **违规分两级**：实际违规（≥ 100 MB，值得搬）与「小额违规」（< 100 MB，搬移收益低于风险，仅供了解）。
- **残留识别**：C 盘下 `Google` / `Tencent` 这类只有 Flash `settings.sol` 的空壳判为「疑似残留」，不误报成违规应用。
- **不递归全盘**：只挑有意义的层（各盘顶层 + 用户目录 + AppData 容器下一层），跳过系统目录。
- **只读**：只列差异与建议目标盘，不迁移、不删除。

## 开发

```bash
npm install              # 安装依赖
npm run tauri dev        # 开发模式（热更新）
build.bat                # 双击打包 NSIS 安装包
npm run check:style      # 样式守护检查
cd src-tauri && cargo test   # Rust 测试
```

**打包前提示**：若 `pc-helm.exe` 正在运行会占用文件导致打包失败。`build.bat` 已自动处理，手动打包时需先关闭程序。

## 安全边界

- **扫描只读**：所有列表页默认只读，不修改系统。
- **变更需确认**：启用 / 禁用先生成变更清单，用户确认后执行。
- **可回退**：每次变更保留备份与撤销入口。
- **本地处理**：无遥测，不上传路径、文件名、扫描结果。
- **白名单校验**：所有系统写入走固定白名单，拒绝越界操作。

## 开发路线

**阶段 1 · 打通链路**（已完成）
- Tauri 工程骨架 + 设计令牌 + 守护脚本
- 硬件检测、磁盘概览、应用管理、启动项四个只读页面
- 确认 Rust → Win32 → 前端整条链路可用

**阶段 2 · 功能铺开**
- 磁盘占用、磁盘规划、默认应用
- 统一列表交互与展开详情
**阶段 3 · 变更安全**
- 变更集：确认 → 备份 → 执行 → 可撤销
- 本地留档，导出报告

## 开发环境

本机已验证（2026-12-01）：

| 依赖 | 状态 |
|---|---|
| Rust 1.98 | 已安装，编译成 exe 实测通过 |
| Node 22 | 已安装 |
| WebView2 | 已安装（系统级） |
| npm | 已安装 |
| pnpm | 未安装，可选 |

## 许可

MIT
