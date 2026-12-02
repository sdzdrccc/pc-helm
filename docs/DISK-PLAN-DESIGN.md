# 磁盘规划 · 设计规格

- 日期：2026-12-02
- 状态：设计已确认，待实现
- 定位：阶段 2 的只读功能；**只列差异，不迁移** —— 迁移要等阶段 3 的变更集

## 1. 一句话定义

用户设定「每块盘允许放什么类型的内容」，工具扫描全盘，列出**不符合规范的目录**和**识别不了的目录**，给出依据与建议目标盘。

## 2. 已确认的决策

| 决策点 | 结论 |
|---|---|
| C 盘策略 | **系统 + 用户数据**（2026-12-02 修正，原为「严格仅系统」） |
| 分类粒度 | **八类**：系统 / 应用 / 游戏 / 项目 / 缓存 / 用户数据 / 媒体 / 归档 |
| 未知目录 | **单独一组「待确认」**，不算违规，可手动指定类型 |

## 3. 数据模型

### 3.1 内容类型（8 类）

```
System / Application / Game / Project / Cache / UserData / Media / Archive
```

另有 `Unknown` 表示未识别，不参与合规判断，单独成组。

### 3.2 规范（spec）

存放在 `%LOCALAPPDATA%\PC Helm\spec.json`，版本化 JSON。

```json
{
  "version": 1,
  "updatedAt": "2026-12-02T12:00:00+08:00",
  "volumes": [
    {
      "volumeId": "C:",
      "drive": "C",
      "allowedTypes": ["System"]
    },
    {
      "volumeId": "D:",
      "drive": "D",
      "allowedTypes": ["Application", "Game", "Cache"]
    }
  ],
  "overrides": [
    {
      "path": "D:\\zxc",
      "contentType": "Project",
      "note": "我的工程目录"
    }
  ]
}
```

**要点**：

- `volumeId` 用**盘符**即可（pc-helm 是单机工具，不追求卷 GUID 绑定；旧项目用 GUID 是为了应对盘符变化，这里过度设计）。
- `overrides` 是用户手动指定，优先级最高，命中后不再走规则。
- C 盘限定在**系统 + 用户数据**之间，用户不能放开到游戏/大型应用/媒体。

  **为什么不是「仅系统」**：实测 C 盘 569 个违规里 526 个是 UserData（用户目录与 AppData），
  而用户数据本来就该在 C 盘的用户目录。按「仅系统」跑，等于把正常目录全判成违规，
  噪音盖过了真问题。修正后违规降到 11 个，都是真该搬的游戏、缓存、媒体。
- 加载时若 JSON 损坏：备份为 `spec.json.broken-<时间戳>`，再重建默认规范。不覆盖原始内容。

### 3.3 默认规范（按本机实际布局）

| 盘 | 允许类型 | 依据 |
|---|---|---|
| C: | System / UserData | 用户数据本就在用户目录，禁掉会产生大量假阳性 |
| D: | Application / Game / Cache | 有 WeGameApps / Program Files / 下载缓存 |
| E: | Game / Project / Media | 有 SteamLibrary / zxc / 腾讯电脑管家截图 |
| F: | Project / Archive / Game | 有 zxc / Perforce / Yuzu / 模拟器 / SteamLibrary |
| 其他盘 | Application / Cache | 兜底 |

用户可在设置页逐盘勾选，改完即写回 spec.json。

### 3.4 扫描发现（Finding）

```rust
struct Finding {
    path: String,          // 完整路径
    name: String,          // 目录名
    volume: String,        // 所属盘
    content_type: ContentType,
    confidence: Confidence,   // Confirmed / Probable / Unknown
    evidence: String,         // 为什么识别成这个类型
    bytes: u64,               // 实际占用（复用磁盘占用的口径）
    file_count: u32,
    status: FindStatus,       // Violation / Unknown / Compliant / Stale
    reason: String,           // 违规原因
    suggested_volume: String, // 建议目标盘
    last_write: Option<i64>,  // 目录内最后写入时间（毫秒时间戳）
}
```

### 3.5 「应用数据」与「残留」的区分（2026-12-02 实测）

本人在 C 盘根看到 `Flash_Center` / `Google` / `Tencent` / `360se6` / `SogouExplorer` / `Macromedia`，
名字像应用数据，实际逐个下钻后确认**全是 Flash Player 残留**：

| 目录 | 实际内容 | 大小 | 最后写入 |
|---|---|---|---|
| Flash_Center / Google / Tencent / 360se6 / SogouExplorer | 各只有一个 `settings.sol`（Flash 设置） | 315 B | 2024-05-17 |
| Macromedia | 一个 `settings.sol` | 317 B | 2024-05-17 |
| Riot Games | 4 个 `.old.old` 后缀旧版 DLL/EXE | 118.6 MB | 2025-07-13 |
| GameRecorderCache / NVIDIA | 空目录 | 0 | — |

Adobe Flash 2020 年底停止支持。这些是装系统时留下的空壳，**不是活跃应用数据，可以改/可以删**。

**由此得出三条识别规则**：

1. **不能只看目录名判类型**。`Google` 目录下只有 Flash 残留，按路径规则会误判成 Application 或 UserData。
2. **加 `Stale` 状态**：目录内最后写入超过阈值（默认 365 天）且文件数很少，标为「疑似残留」，
   不计入违规，但单独一组列出。用户可据此决定清理。
3. **识别要看特征文件**：
   - 真正的浏览器数据目录会有 `History` / `Cookies` / `Bookmarks` / `Login Data`；
   - 只有 `Pepper Data/Shockwave Flash/settings.sol` → 残留，不是浏览器数据。

这条规则的另一个好处：避免把「能删的残留」和「不能动的应用数据」混为一谈——
后者的典型特征是**有活跃写入**，而残留是**长期不动**。

## 4. 扫描流程

### 4.1 候选目录构建（不是递归全盘）

递归全盘要有几十万目录，没意义。只挑**有意义的层**：

| 位置 | 扫描层级 | 理由 |
|---|---|---|
| 各盘根目录 | 顶层子目录 | 抓 Tencent / SteamLibrary / zxc 这类 |
| `C:\Users\<user>` | 顶层子目录 | 抓 Desktop / Documents / xwechat_files |
| `AppData\Local` | 子目录 + Tencent/Microsoft/Google 下一层 | 大容器不拆开会混成一个无法归属的目录 |
| `AppData\Roaming` | 子目录 + Tencent 下一层 | 同上 |

**跳过**：Windows / Program Files / ProgramData / System Volume Information / $Recycle.Bin / Recovery / Boot 等系统目录。

候选之间去重，避免同一路径被算两次。

### 4.2 三层识别（按优先级，命中即停）

1. **用户指定**：`spec.overrides` 里精确匹配的路径。置信度 `Confirmed`。
2. **内置路径规则**：编译进 Rust 的常量表（约 30 条起步），变量展开后匹配。置信度 `Probable`。

   示例：
   - `%USERPROFILE%\xwechat_files` → UserData
   - `%APPDATA%\Tencent` → UserData
   - `%LOCALAPPDATA%\Google\Chrome\User Data` → UserData
   - `SteamLibrary` / `WeGameApps` → Game
   - `Temp` / `*Cache*` → Cache

3. **目录特征**：读目录内的文件名判断（不读文件内容）。置信度 `Probable`。
   - `.git` / `package.json` / `*.sln` → Project
   - `.pak` / `steamapps` / `UnityPlayer.dll` → Game
   - `History` / `Cookies` / `Bookmarks` / `Login Data` → UserData（真浏览器数据）
   - **只有 `Pepper Data/Shockwave Flash/settings.sol`** → **Stale（残留）**，不是 UserData
   - 文件名带 `.old` / `.old.old` / `.bak` 且长期无写入 → **Stale**
   - 目录内只有 `Cache` / `GPUCache` / `logs` → Cache
   - 有 `.exe` → Application

4. 都不命中 → `Unknown`，单独成组。

### 4.3 规范对照

```
if 命中残留特征（settings.sol 独占 / .old.old / 长期无写入）:
    status = Stale          // 不算违规，单独「疑似残留」组
elif content_type == Unknown:
    status = Unknown        // 不算违规，「待确认」组
elif content_type in volume.allowed_types:
    status = Compliant      // 不显示
else:
    status = Violation
```

**顺序很重要**：残留判定必须在类型识别之后、规范对照之前。
否则 `Google` 这种名字会被路径规则先判成 Application，
再因为 C 盘只允许 System 而报违规 —— 结果把一个 315 字节的 Flash 残留说成「违规应用」。

违规原因按 C 盘与否分两种措辞：

- 系统盘：「位于系统盘，规范要求只放系统内容；当前为{类型}。」
- 其他盘：「{盘}未允许{类型}，规范差异。」

### 4.4 建议目标盘

在每个非系统盘允许的类型里找第一个能容纳该类型的盘，按顺序 D → E → F。找不到就留空，显示「无合适目标」。

### 4.5 可配置项（2026-12-02 增补）

扫描策略不再硬编码，改由 `settings.json` 控制（见「设置」页）：

| 配置 | 默认 | 作用 |
|---|---|---|
| `scanDepth` | 8 | 递归统计深度。8 层覆盖约 93% 字节量，全盘约 9 秒 |
| `minorThresholdMb` | 100 | 低于此值的违规归入「小额」，不计入需处理清单 |
| `ignoredPaths` | 空 | 命中的目录不报违规，但大小仍计入父目录 |

设计依据：这两个阈值原本由实现方拍定，但合不合适取决于磁盘余量——
C 盘还剩 500 GB 和只剩 20 GB，合理门槛完全不同。交给用户调。

## 5. 与现有模块的复用

- **占用大小**：复用 `system/usage.rs` 的 `allocation_size` 口径（实际磁盘占用），不重新实现。
- **盘符列表**：复用 `list_disks` command。
- **样式**：`UiTag` 的 `warning` / `danger` 状态令牌；状态靠纹理与文字，不靠颜色（遵守 README 视觉铁律）。
- **扫描线程**：复用 `spawn_blocking` + `Channel` 回传进度的模式。

## 6. 新增文件清单

```
src-tauri/src/models/plan.rs          # ContentType / VolumePolicy / Spec / Override / Finding
src-tauri/src/system/plan.rs          # 候选构建 + 三层识别 + 规范对照
src-tauri/src/system/spec_store.rs    # spec.json 读写、损坏备份、默认规范
src-tauri/src/commands/plan.rs        # get_spec / save_spec / scan_plan / set_override
src/pages/DiskPlanPage.vue            # 规范设置 + 扫描结果
```

`lib.rs` 注册 4 个 command，`App.vue` 加路由，`UiSidebar` 把 `disk-plan` 改为 ready。

## 7. 界面结构

`DiskPlanPage.vue` 分两个 Tab：

**规范**：每个盘一行，列出允许类型（可勾选）。底部「恢复默认」。
**扫描结果**：顶部「开始扫描」+ 进度。结果按状态分四组：
- 违规（按盘分组，每项显示路径 / 类型 / 依据 / 占用 / 建议）
- 疑似残留（Flash 空壳、`.old.old` 旧版本等）—— 用斜纹标记，提示可清理
- 待确认（未知类型，每项可手动指定类型）
- 统计条：扫描了 X 个目录，违规 Y 个，残留 Z 个，待确认 W 个

**「不能改」的判定**：真正的活跃应用数据（有 `History`/`Cookies` 等特征文件、且近期有写入）
在界面上标注「应用使用中·不建议手动迁移」，并**不生成建议目标盘**——
它要迁移必须用应用自带的设置（如微信的文件位置设置），直接搬目录会导致应用继续写回原处。

## 8. 分阶段实现顺序

1. 数据模型 + spec_store（含默认规范、损坏备份）—— 可单测
2. 候选构建 + 三层识别 —— 可单测（对真实目录）
3. 规范对照 + 建议目标盘 —— 可单测
4. command 接线 —— 可单测（真实目录扫一遍）
5. 前端页面 + 接线 —— Edge 无头截图核对
6. README 更新 + 提交推送

## 9. 明确不做

- 不迁移、不删除任何文件或目录（阶段 3 才做写入）
- 不做注册表应用清册、不做社区规则包、不做 JSON Schema（极简定位）
- 不跟随 Junction / 符号链接
- 不扫描网络盘、移动盘、非 NTFS 卷
- 不把未知目录硬猜成某个类型
