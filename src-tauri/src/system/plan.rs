//! 磁盘规划：候选构建、类型识别、规范对照。纯只读。
//!
//! 核心原则：
//! 1. **不递归全盘**，只挑有意义的层（各盘顶层 + 用户目录 + AppData 容器下一层）。
//! 2. **三层识别**：用户指定 → 内置路径规则 → 目录特征。命中即停。
//! 3. **残留优先于规范**：Flash 空壳这类残留不能被路径规则误判成「违规应用」。
//! 4. **不硬猜**：识别不了就 Unknown，单独成组。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::{
    AppSettings, Confidence, ContentType, DiskSpec, Finding, FindStatus, VolumePolicy,
};

/// 规模阈值：残留判定的文件数上限。
const STALE_MAX_FILES: u32 = 16;
/// 残留判定的时间阈值：365 天（秒）。
const STALE_MAX_AGE_SECS: u64 = 365 * 24 * 60 * 60;

/// 一个候选目录。
#[derive(Debug, Clone)]
struct Candidate {
    path: PathBuf,
    volume: String,
}

/// 一条路径规则：路径片段（小写）→ 类型。
/// 用「包含」匹配而非精确前缀，因为候选可能在不同盘的根下。
struct PathRule {
    fragment: &'static str,
    kind: ContentType,
}

/// 内置路径规则（约 30 条）。命中后按 specificity（片段长度）取最长。
const PATH_RULES: &[PathRule] = &[
    // 系统更新与清理工具的缓存（明确，低风险）
    PathRule { fragment: "deliveryoptimization", kind: ContentType::Cache },
    PathRule { fragment: "wudownloadcache", kind: ContentType::Cache },
    PathRule { fragment: "360recyclebin", kind: ContentType::Cache },
    PathRule { fragment: "qqpcmgr_recyclebin", kind: ContentType::Cache },
    PathRule { fragment: "qmdownload", kind: ContentType::Cache },
    PathRule { fragment: "qjcnetdiskdownload", kind: ContentType::Cache },
    // 明确的应用数据
    PathRule { fragment: "cloudmusic", kind: ContentType::Application },
    PathRule { fragment: "netease", kind: ContentType::Application },
    PathRule { fragment: "kimidata", kind: ContentType::UserData },
    PathRule { fragment: "rail_user_data", kind: ContentType::UserData },
    // 游戏平台
    PathRule { fragment: "steamlibrary", kind: ContentType::Game },
    PathRule { fragment: "wegameapps", kind: ContentType::Game },
    PathRule { fragment: "steamapps", kind: ContentType::Game },
    PathRule { fragment: "epicgames", kind: ContentType::Game },
    PathRule { fragment: "riot games", kind: ContentType::Game },
    // 应用安装
    PathRule { fragment: "program files", kind: ContentType::Application },
    PathRule { fragment: "programdata", kind: ContentType::Application },
    // 用户数据
    PathRule { fragment: "xwechat_files", kind: ContentType::UserData },
    PathRule { fragment: "wechat files", kind: ContentType::UserData },
    PathRule { fragment: "user data", kind: ContentType::UserData },
    // 缓存
    PathRule { fragment: "temp", kind: ContentType::Cache },
    PathRule { fragment: "cache", kind: ContentType::Cache },
    PathRule { fragment: "download", kind: ContentType::Cache },
    // 工程（本机 zxc 目录，用户可覆盖）
    PathRule { fragment: "perforce", kind: ContentType::Project },
    PathRule { fragment: "pokemon", kind: ContentType::Game },
];

/// 扫描一次规划，返回全部发现。
pub fn scan(spec: &DiskSpec, settings: &AppSettings) -> Result<Vec<Finding>, String> {
    let candidates = build_candidates(spec)?;

    // 候选路径 → 下标。遍历时据此判断「这个目录要不要记结果」。
    let index: HashMap<&Path, usize> = candidates
        .iter()
        .enumerate()
        .map(|(i, c)| (c.path.as_path(), i))
        .collect();

    // ★ 每个盘的根目录只遍历一次，后序累计出每个候选的总量。
    // 早先的写法是「每个候选各自递归整棵树」，但候选大量嵌套
    // （C:\Users / C:\Users\X / AppData / AppData\Local 都是候选），
    // 同一批文件会被反复遍历十几遍，实测 280 秒都跑不完。
    // ★ 只从「顶层候选」开始遍历，不从盘根开始 —— 后者会把 Windows、
    // Program Files 这些跳过目录也扫一遍，等于全盘扫描。
    // 顶层候选 = 没有任何其它候选是它祖先的那些。
    let mut totals: Vec<Option<DirTotals>> = vec![None; candidates.len()];
    for (i, candidate) in candidates.iter().enumerate() {
        if totals[i].is_some() {
            continue;
        }
        let has_candidate_ancestor = candidates.iter().enumerate().any(|(j, other)| {
            j != i && candidate.path.starts_with(&other.path)
        });
        if has_candidate_ancestor {
            continue;
        }
        let result = walk_collect(&candidate.path, 0, settings.scan_depth, &index, &mut totals);
        totals[i] = Some(result);
    }

    let mut findings = Vec::with_capacity(candidates.len());
    for (i, candidate) in candidates.iter().enumerate() {
        let totals = totals[i].unwrap_or_default();
        if let Some(finding) = inspect(candidate, spec, totals, settings) {
            findings.push(finding);
        }
    }

    // 违规排前，然后残留、未知、合规；组内按占用降序。
    findings.sort_by(|a, b| {
        status_rank(a.status)
            .cmp(&status_rank(b.status))
            .then_with(|| b.bytes.cmp(&a.bytes))
            .then_with(|| a.path.cmp(&b.path))
    });

    Ok(findings)
}

// 扫描深度与小额阈值已改为用户可调，见 models::AppSettings。
// 默认值依据：深度 8 覆盖 93% 字节量、全盘约 9 秒；小额 100 MB。

/// 后序遍历：先算子目录，再累计自身，遇到候选就记录总量。
///
/// 这样每个文件只被访问一次，候选嵌套也不会重复计算。
fn walk_collect(
    dir: &Path,
    depth: u32,
    max_depth: u32,
    candidates: &HashMap<&Path, usize>,
    totals: &mut Vec<Option<DirTotals>>,
) -> DirTotals {
    let mut local = DirTotals::default();

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let meta = match entry.metadata() {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            // 重解析点：跟随会重复计入甚至无限递归。
            if is_reparse(&meta) {
                continue;
            }

            if meta.is_dir() {
                if depth < max_depth {
                    let sub = walk_collect(&entry.path(), depth + 1, max_depth, candidates, totals);
                    local.bytes += sub.bytes;
                    local.file_count += sub.file_count;
                    local.last_write = later(local.last_write, sub.last_write);
                }
            } else {
                local.bytes += meta.len();
                local.file_count += 1;
                local.last_write = later(local.last_write, modified_ms(&meta));
            }
        }
    }

    if let Some(&i) = candidates.get(dir) {
        totals[i] = Some(local);
    }
    local
}

/// 目录总量，可缓存。
#[derive(Clone, Copy, Default)]
struct DirTotals {
    bytes: u64,
    file_count: u32,
    last_write: Option<i64>,
}

/// 两个时间取较晚者。
fn later(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

/// 从已取的 metadata 判断是否为重解析点（Junction / 符号链接）。
/// 零额外系统调用。
fn is_reparse(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // FILE_ATTRIBUTE_REPARSE_POINT = 0x400
    meta.file_attributes() & 0x400 != 0
}

/// 文件修改时间的毫秒时间戳。
fn modified_ms(meta: &std::fs::Metadata) -> Option<i64> {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
}

/// 状态排序权重：违规 0，残留 1，未知 2，小额 3，合规 4。
fn status_rank(status: FindStatus) -> u8 {
    match status {
        FindStatus::Violation => 0,
        FindStatus::Stale => 1,
        FindStatus::Unknown => 2,
        FindStatus::Minor => 3,
        FindStatus::Compliant => 4,
    }
}

/// 构建候选目录列表。
fn build_candidates(spec: &DiskSpec) -> Result<Vec<Candidate>, String> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();

    let mut add = |path: PathBuf, volume: &str, result: &mut Vec<Candidate>| {
        if !path.is_dir() {
            return;
        }
        let key = path.to_string_lossy().to_lowercase();
        if seen.contains(&key) {
            return;
        }
        seen.insert(key);
        result.push(Candidate {
            path,
            volume: volume.to_string(),
        });
    };

    // 各盘顶层子目录。
    for policy in &spec.volumes {
        let root = PathBuf::from(format!("{}\\", policy.volume_id));
        add_children(&root, &policy.volume_id, &[], &mut add, &mut result);
    }

    // 用户目录的顶层子目录。
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let profile = PathBuf::from(profile);
        add_children(&profile, "C:", &[], &mut add, &mut result);

        // AppData\Local 下一层，大容器再下一层。
        let local = profile.join("AppData").join("Local");
        let containers = ["Tencent", "Microsoft", "Google"];
        add_children(&local, "C:", &[], &mut add, &mut result);
        for container in containers {
            add_children(&local.join(container), "C:", &[], &mut add, &mut result);
        }

        // AppData\Roaming 下一层。
        let roaming = profile.join("AppData").join("Roaming");
        add_children(&roaming, "C:", &[], &mut add, &mut result);
        add_children(&roaming.join("Tencent"), "C:", &[], &mut add, &mut result);
    }

    Ok(result)
}

/// 跳过这些系统目录，不把 Windows 这种巨量目录当候选。
const SKIP_NAMES: &[&str] = &[
    "windows", "program files", "program files (x86)", "programdata",
    "system volume information", "$recycle.bin", "recovery", "boot",
    "$winreagent", "documents and settings", "config.msi", "msocache",
    "appdata", "all users", "default", "default user",
];

fn add_children(
    parent: &Path,
    volume: &str,
    extra_skip: &[&str],
    add: &mut impl FnMut(PathBuf, &str, &mut Vec<Candidate>),
    out: &mut Vec<Candidate>,
) {
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if SKIP_NAMES.contains(&name.as_str()) || extra_skip.contains(&name.as_str()) {
            continue;
        }
        // 跳过重解析点（Junction / 符号链接）。
        if let Ok(meta) = std::fs::symlink_metadata(entry.path()) {
            use std::os::windows::fs::FileTypeExt;
            if meta.file_type().is_symlink() || meta.file_type().is_symlink_dir() {
                continue;
            }
        }
        if entry.path().is_dir() {
            add(entry.path(), volume, out);
        }
    }
}

/// 检查一个候选目录，产出 Finding。总量由调用方传进来，不再自行遍历。
fn inspect(
    candidate: &Candidate,
    spec: &DiskSpec,
    totals: DirTotals,
    settings: &AppSettings,
) -> Option<Finding> {
    let path_text = candidate.path.to_string_lossy().to_string();
    let name = candidate.path.file_name()?.to_string_lossy().to_string();

    // 用户明确忽略的目录：不产出结果。
    // 大小统计照常（父目录的总量才不会偏小），只是不再报违规。
    if settings.is_ignored(&path_text) {
        return None;
    }

    let features = shallow_features(&candidate.path, &totals);

    // 残留探测：有界递归，抓深层隐藏的 Flash settings.sol / .old.old。
    let stale = probe_stale(&candidate.path, &features);

    // ① 用户指定（最高优先级）。
    let (kind, confidence, evidence) = if let Some(ov) = spec.override_for(&path_text) {
        (
            ov.content_type,
            Confidence::Confirmed,
            format!("用户指定：{}", ov.note),
        )
    } else {
        // ② 残留判定（在路径规则之前，避免 Flash 空壳被误判）。
        if let Some(reason) = &stale {
            (
                ContentType::Unknown,
                Confidence::Probable,
                reason.clone(),
            )
        } else {
            // ③ 上下文规则：按目录所在位置推断，不看名字。
            // AppData 的语义就是「应用数据存放区」，里面的子目录不该逐个猜 ——
            // 实测 C 盘 280 个待确认几乎全来自这里。
            if let Some((kind, evidence)) = context_rule(&path_text, &name) {
                (kind, Confidence::Probable, evidence)
            }
            // ④ 内置路径规则。
            else {
                match match_path_rule(&path_text) {
                    Some((kind, rule)) => (
                        kind,
                        Confidence::Probable,
                        format!("路径规则：命中“{rule}”"),
                    ),
                    None => {
                        // ⑤ 目录特征。
                        match features.classify() {
                            Some((kind, evidence)) => (kind, Confidence::Probable, evidence),
                            None => (
                                ContentType::Unknown,
                                Confidence::Unknown,
                                "未识别".to_string(),
                            ),
                        }
                    }
                }
            }
        }
    };

    // 规范对照。
    let (status, reason) = if stale.is_some() {
        (FindStatus::Stale, String::new())
    } else if kind == ContentType::Unknown {
        (FindStatus::Unknown, String::new())
    } else {
        match compare_to_spec(kind, &candidate.volume, spec) {
            Ok(()) => (FindStatus::Compliant, String::new()),
            // 体量太小的违规不列为「需要处理」：
            // 搬一个几 MB 的目录收益近乎为零，却可能让应用找不到路径。
            Err(_) if totals.bytes < settings.minor_threshold_bytes() => {
                (FindStatus::Minor, String::new())
            }
            Err(reason) => (FindStatus::Violation, reason),
        }
    };

    // 活跃应用数据不给建议盘 —— 要迁移必须用应用自带设置。
    let suggested = if status == FindStatus::Violation && !features.active_app_data() {
        suggest_volume(kind, spec)
    } else {
        String::new()
    };

    Some(Finding {
        path: path_text,
        name,
        volume: candidate.volume.clone(),
        content_type: kind,
        confidence,
        evidence,
        bytes: features.bytes,
        file_count: features.file_count,
        status,
        reason,
        suggested_volume: suggested,
        last_write: features.last_write,
    })
}

/// 对照规范。符合返回 Ok，不符合返回 Err(原因)。
fn compare_to_spec(kind: ContentType, volume_id: &str, spec: &DiskSpec) -> Result<(), String> {
    // 系统组件不报违规：Recovery、WindowsApps 这类在哪块盘都搬不走，
    // 提出来只会制造噪音。
    if kind == ContentType::System {
        return Ok(());
    }

    let policy = match spec.policy_for(volume_id) {
        Some(policy) => policy,
        None => return Err(format!("{volume_id} 未配置规范")),
    };

    if policy.allowed_types.contains(&kind) {
        return Ok(());
    }

    if is_system_volume(policy) {
        Err(format!(
            "位于系统盘，规范要求只放系统与用户数据；当前为{}。",
            kind.label()
        ))
    } else {
        Err(format!("{volume_id}未允许{}，规范差异。", kind.label()))
    }
}

/// 是否系统盘。
fn is_system_volume(policy: &VolumePolicy) -> bool {
    policy.drive.trim_end_matches(':').eq_ignore_ascii_case("c")
}

/// 找建议目标盘：按 D → E → F → 其他，第一个允许该类型的盘。
fn suggest_volume(kind: ContentType, spec: &DiskSpec) -> String {
    let mut volumes: Vec<&VolumePolicy> = spec.volumes.iter().collect();
    volumes.sort_by_key(|v| {
        let ch = v.drive.chars().next().unwrap_or('Z').to_ascii_uppercase();
        match ch {
            'D' => 0,
            'E' => 1,
            'F' => 2,
            _ => 3,
        }
    });

    for volume in volumes {
        if !is_system_volume(volume) && volume.allowed_types.contains(&kind) {
            return volume.volume_id.clone();
        }
    }
    String::new()
}

/// 上下文规则：按目录所在位置推断类型。
///
/// 与「路径规则」的区别：这里看的是**位置语义**，不是目录名。
/// AppData 就是应用数据区、用户目录下的 Pictures 就是媒体文件夹，
/// 这是有依据的推断，不算硬猜。
fn context_rule(path: &str, name: &str) -> Option<(ContentType, String)> {
    let lower = path.to_lowercase();
    let name_lower = name.to_lowercase();

    // 缓存类目录名：含 cache / tmp / temp / download，或常见的崩溃与着色器缓存。
    // 这一条不限位置 —— 盘根的 tmp、360Downloads 之类也能命中。
    let looks_cache = name_lower.contains("cache")
        || name_lower.contains("tmp")
        || name_lower.contains("temp")
        || name_lower.contains("download")
        || name_lower.ends_with("logs")
        || name_lower == "crashdumps"
        || name_lower == "d3dscache"
        || name_lower.contains("section");
    if looks_cache {
        return Some((ContentType::Cache, "目录名为缓存类".to_string()));
    }

    // 系统组件目录（App 包、系统日志等），不该被当成用户数据。
    if matches!(
        name_lower.as_str(),
        "windowsapps" | "wpsystem" | "perflogs" | "recovery" | "boot" | "$winreagent"
    ) {
        return Some((ContentType::System, "系统组件目录".to_string()));
    }

    // AppData 三个分区（Local / Roaming / LocalLow）都是应用数据。
    let in_appdata = lower.contains("\\appdata\\local")
        || lower.contains("\\appdata\\roaming")
        || lower.contains("\\appdata\\locallow");
    if in_appdata || lower.ends_with("\\appdata") {
        return Some((ContentType::UserData, "位于 AppData 应用数据区".to_string()));
    }

    // 用户目录下的标准文件夹。
    if lower.contains("\\users\\") {
        let kind = match name_lower.as_str() {
            "pictures" | "videos" | "music" => Some((
                ContentType::Media,
                "用户目录下的媒体文件夹".to_string(),
            )),
            "documents" | "desktop" => Some((
                ContentType::UserData,
                "用户目录下的文档文件夹".to_string(),
            )),
            "downloads" => Some((
                ContentType::Cache,
                "下载目录，内容可随时清理".to_string(),
            )),
            _ => None,
        };
        if kind.is_some() {
            return kind;
        }
    }

    // 用户主目录的直接子项（C:\Users\<用户名>\xxx）：这个位置本身就是用户数据区。
    // .ssh / .m2 / .nuget / CodeBuddy 这类都在这里，逐个建规则没有尽头。
    let parts: Vec<&str> = lower.split('\\').filter(|s| !s.is_empty()).collect();
    let is_direct_profile_child = parts.len() == 4
        && parts[0].ends_with(':')
        && parts[0].len() == 2
        && parts[1] == "users";
    if is_direct_profile_child {
        return Some((
            ContentType::UserData,
            "位于用户主目录（用户数据区）".to_string(),
        ));
    }

    None
}

/// 按路径规则匹配，返回类型与命中的片段。
///
/// 用路径分段精确匹配，不用子串 —— 否则 `qianfan-desktop-app-updater`
/// 会因为含 "desktop" 被误判成用户数据（实际是应用更新缓存）。
fn match_path_rule(path: &str) -> Option<(ContentType, &'static str)> {
    let segments: Vec<String> = path
        .split(|c| c == '\\' || c == '/')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
        .collect();

    PATH_RULES
        .iter()
        .filter(|rule| {
            segments.iter().any(|seg| {
                // 含空格的片段（如 "wechat files"）整体匹配；
                // 其余要求分段完全相等，或分段以该词开头后接点号。
                if rule.fragment.contains(' ') {
                    seg.contains(rule.fragment)
                } else {
                    seg == rule.fragment || seg.starts_with(&format!("{}.", rule.fragment))
                }
            })
        })
        .max_by_key(|rule| rule.fragment.len())
        .map(|rule| (rule.kind, rule.fragment))
}

/// 目录特征统计。
#[derive(Default)]
struct DirFeatures {
    bytes: u64,
    file_count: u32,
    last_write: Option<i64>,
    /// 有真浏览器数据文件。
    has_browser_data: bool,
    /// 有项目标志。
    has_project_marker: bool,
    /// 有游戏标志。
    has_game_marker: bool,
    /// 有可执行文件。
    has_executable: bool,
    /// 有缓存目录名。
    has_cache_name: bool,
    /// 非空目录。
    nonempty: bool,
}

impl DirFeatures {
    /// 活跃应用数据：有浏览器数据文件且最近有写入。
    fn active_app_data(&self) -> bool {
        if !self.has_browser_data {
            return false;
        }
        match self.last_write {
            Some(ms) => (now_millis() - ms).max(0) as u64 / 1000 < STALE_MAX_AGE_SECS,
            None => false,
        }
    }

    /// 按目录特征分类。
    fn classify(&self) -> Option<(ContentType, String)> {
        if self.has_project_marker {
            return Some((ContentType::Project, "目录含 .git / package.json 等项目标志".to_string()));
        }
        if self.has_game_marker {
            return Some((ContentType::Game, "目录含 .pak / steamapps 等游戏标志".to_string()));
        }
        if self.has_browser_data {
            return Some((ContentType::UserData, "目录含 History / Cookies 等浏览器数据".to_string()));
        }
        if self.has_executable {
            return Some((ContentType::Application, "目录含可执行文件".to_string()));
        }
        if self.has_cache_name {
            return Some((ContentType::Cache, "目录仅含 Cache / logs 等缓存子项".to_string()));
        }
        None
    }
}

/// 残留探测：有界递归查找 Flash settings.sol 与旧版本文件。
///
/// 为什么单独做：`settings.sol` 常藏在三层以下
/// （如 `Google\Chrome\User Data\Default\Pepper Data\Shockwave Flash\...`），
/// 只看表层会漏掉。但大目录不能全递归，所以限制深度与条目数。
fn probe_stale(dir: &Path, surface: &DirFeatures) -> Option<String> {
    // 表层已有大量文件时，不可能是残留，直接跳过。
    if surface.file_count > STALE_MAX_FILES {
        return None;
    }

    let mut found_flash = false;
    let mut found_old = false;
    let mut other_files = 0u32;
    let mut visited = 0u32;

    fn walk(dir: &Path, depth: u32, visited: &mut u32, flash: &mut bool, old: &mut bool, other: &mut u32) {
        // Flash 残留路径可深达 12 层：
        // Google\Chrome\User Data\Default\Pepper Data\Shockwave Flash\WritableRoot\#SharedObjects\...\settings.sol
        if depth > 16 || *visited > 400 {
            return;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = std::fs::symlink_metadata(&path) {
                use std::os::windows::fs::FileTypeExt;
                if meta.file_type().is_symlink() || meta.file_type().is_symlink_dir() {
                    continue;
                }
            }
            if path.is_dir() {
                walk(&path, depth + 1, visited, flash, old, other);
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let full = path.to_string_lossy().to_lowercase();
            if name == "settings.sol" && full.contains("shockwave flash") {
                *flash = true;
            } else if name.ends_with(".old") || name.ends_with(".bak") {
                *old = true;
            } else {
                *other += 1;
            }
        }
    }

    walk(dir, 0, &mut visited, &mut found_flash, &mut found_old, &mut other_files);

    if found_flash && other_files == 0 {
        Some("仅含 Flash settings.sol（Adobe Flash 已停止支持）".to_string())
    } else if found_old && other_files == 0 && !found_flash {
        Some("仅含 .old / .bak 旧版本文件".to_string())
    } else if surface.nonempty && surface.file_count <= STALE_MAX_FILES {
        // 时间判据：表层最后写入超过阈值。
        if let Some(ms) = surface.last_write {
            let age_secs = (now_millis() - ms).max(0) as u64 / 1000;
            if age_secs > STALE_MAX_AGE_SECS {
                return Some(format!(
                    "仅 {} 个文件，长期无写入（疑似残留）",
                    surface.file_count
                ));
            }
        }
        None
    } else {
        None
    }
}

/// 组装特征：总量来自递归统计，特征只看浅层（前两层）。
///
/// 大小与特征分开是刻意的 —— 递归统计必须完整（否则「只有子目录」的目录会显示 0 B），
/// 但特征判断只需要看浅层，深挖没有意义还拖慢速度。
fn shallow_features(dir: &Path, totals: &DirTotals) -> DirFeatures {
    let mut out = DirFeatures {
        bytes: totals.bytes,
        file_count: totals.file_count,
        last_write: totals.last_write,
        nonempty: totals.file_count > 0,
        ..DirFeatures::default()
    };
    walk_shallow(dir, 0, &mut out);
    out
}

/// 只扫前两层，收集类型特征。不累加大小、不读文件内容。
fn walk_shallow(dir: &Path, depth: u32, out: &mut DirFeatures) {
    if depth > 2 {
        return;
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();

        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if is_reparse(&meta) {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();

        if meta.is_dir() {
            if lower.contains("cache") || lower == "logs" || lower == "tmp" {
                out.has_cache_name = true;
            }
            walk_shallow(&path, depth + 1, out);
            continue;
        }

        if matches!(
            lower.as_str(),
            "history" | "cookies" | "bookmarks" | "login data" | "web data"
        ) {
            out.has_browser_data = true;
        }
        if matches!(lower.as_str(), ".git" | "package.json" | "cargo.toml") {
            out.has_project_marker = true;
        }
        if lower.ends_with(".pak") || lower == "unityplayer.dll" || lower == "steamapps" {
            out.has_game_marker = true;
        }
        if lower.ends_with(".exe") {
            out.has_executable = true;
        }
    }
}

/// 当前时间毫秒。
fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试用：对单目录做一次后序统计。
    fn walk_for_test(path: &Path) -> DirTotals {
        let index: HashMap<&Path, usize> = HashMap::new();
        let mut totals: Vec<Option<DirTotals>> = Vec::new();
            walk_collect(path, 0, AppSettings::default().scan_depth, &index, &mut totals)
    }

    #[test]
    fn path_rules_match_expected_types() {
        assert_eq!(
            match_path_rule("E:\\SteamLibrary\\steamapps"),
            Some((ContentType::Game, "steamlibrary"))
        );
        assert_eq!(
            match_path_rule("C:\\Users\\Administrator\\xwechat_files"),
            Some((ContentType::UserData, "xwechat_files"))
        );
        assert_eq!(
            match_path_rule("F:\\zxc\\Project\\Temp"),
            Some((ContentType::Cache, "temp"))
        );
        assert_eq!(match_path_rule("D:\\unknown_xyz"), None);
    }

    #[test]
    fn nested_directory_reports_nonzero_size() {
        // 回归测试：目录只有子目录、没有直接文件时，占用不能是 0。
        // 实测 F:\腾讯电脑管家文件搬家 就是这样。
        let path = Path::new("F:\\腾讯电脑管家文件搬家");
        if path.exists() {
            let totals = walk_for_test(path);
            let features = shallow_features(path, &totals);
            println!(
                "F:\\腾讯电脑管家文件搬家：{} 个文件，{} 字节",
                features.file_count, features.bytes
            );
            assert!(features.file_count > 0, "递归后文件数应大于 0");
            assert!(features.bytes > 0, "递归后占用应大于 0");
        }
    }

    #[test]
    fn parent_totals_include_subdirs() {
        // 父目录的占用必须包含子目录里的文件。
        let path = Path::new("F:\\腾讯电脑管家文件搬家");
        if !path.exists() {
            return;
        }
        let totals = walk_for_test(path);
            let features = shallow_features(path, &totals);
        // 对比：直接子项的文件数应少于递归结果。
        let direct = std::fs::read_dir(path)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| e.path().is_file())
                    .count()
            })
            .unwrap_or(0);
        assert!(
            features.file_count as usize >= direct,
            "递归文件数 {} 不应小于直接文件数 {}",
            features.file_count,
            direct
        );
    }

    #[test]
    fn stale_detection_on_real_flash_residue() {
        // 本机实测：C:\Google 下只有 Flash settings.sol（藏在 5 层深）。
        let path = Path::new("C:\\Google");
        if path.exists() {
            let totals = walk_for_test(path);
            let features = shallow_features(path, &totals);
            let stale = probe_stale(path, &features);
            println!("C:\\Google 表层文件数 {}，探测结果 {:?}", features.file_count, stale);
            assert!(stale.is_some(), "应判定为残留");
            assert!(stale.unwrap().contains("Flash"), "依据应说明是 Flash");
        }
    }

    #[test]
    fn stale_detection_on_old_versions() {
        let path = Path::new("C:\\Riot Games");
        if path.exists() {
            let totals = walk_for_test(path);
            let features = shallow_features(path, &totals);
            let stale = probe_stale(path, &features);
            println!("C:\\Riot Games 表层文件数 {}，探测结果 {:?}", features.file_count, stale);
            assert!(stale.is_some(), "应识别为旧版本文件");
            assert!(stale.unwrap().contains("old"), "依据应说明是旧版本");
        }
    }

    #[test]
    fn compare_system_volume_rules() {
        let spec = crate::system::spec_store::default_spec();
        let c = spec.policy_for("C:").unwrap();
        assert!(compare_to_spec(ContentType::System, "C:", &spec).is_ok());
        // 用户数据在 C 盘是正常的：它本来就存放在用户目录。
        assert!(compare_to_spec(ContentType::UserData, "C:", &spec).is_ok());
        // 游戏、缓存、媒体才该搬走。
        assert!(compare_to_spec(ContentType::Game, "C:", &spec).is_err());
        assert!(compare_to_spec(ContentType::Cache, "C:", &spec).is_err());
        assert!(compare_to_spec(ContentType::Media, "C:", &spec).is_err());
        // 系统组件在任何盘都不报违规。
        assert!(compare_to_spec(ContentType::System, "D:", &spec).is_ok());
        assert_eq!(
            c.allowed_types,
            vec![ContentType::System, ContentType::UserData]
        );
    }

    #[test]
    fn suggest_volume_prefers_d_then_e_then_f() {
        let spec = crate::system::spec_store::default_spec();
        // Cache 允许在 D → 建议 D:
        assert_eq!(suggest_volume(ContentType::Cache, &spec), "D:");
        // Project 允许在 E、F → 建议 E:
        assert_eq!(suggest_volume(ContentType::Project, &spec), "E:");
        // System 只允许在 C（系统盘）→ 无建议
        assert_eq!(suggest_volume(ContentType::System, &spec), "");
    }

    #[test]
    fn full_scan_on_real_machine() {
        let spec = crate::system::spec_store::default_spec();
        let findings = scan(&spec, &AppSettings::default()).expect("扫描失败");
        println!("扫描到 {} 个候选目录：", findings.len());
        for finding in findings.iter().take(20) {
            println!(
                "  {:?} | {} | {} | {:.2} MB | {} | {}",
                finding.status,
                finding.volume,
                finding.name,
                finding.bytes as f64 / 1024.0 / 1024.0,
                finding.content_type.label(),
                finding.evidence
            );
        }
        assert!(!findings.is_empty(), "没扫到任何候选目录");

        // C 盘的 Flash 残留必须判 Stale，不能判 Violation。
        // 注意：本机有两个 Google 目录，必须按完整路径断言。
        // C:\Google 是 Flash 残留；AppData\Local\Google 是活跃应用，二者结论不同。
        let root_google = findings
            .iter()
            .find(|f| f.path.eq_ignore_ascii_case("C:\\Google"));
        if let Some(finding) = root_google {
            assert_eq!(
                finding.status,
                FindStatus::Stale,
                "C:\\Google 应判为残留，实际为 {:?}",
                finding.status
            );
            assert!(finding.evidence.contains("Flash"));
        }

        // 忽略列表生效：把某个实际存在的目录加入忽略后，结果里不该再有它。
        // 用 C:\Google（必然存在且被判残留）作样本，避免依赖特定违规项。
        // 只扫 C 盘，避免为了这个断言再跑一遍全盘。
        let mut c_only = spec.clone();
        c_only.volumes.retain(|v| v.volume_id == "C:");
        let mut settings = AppSettings::default();
        settings.ignored_paths.push("C:\\Google".to_string());
        let filtered = scan(&c_only, &settings).expect("扫描失败");
        assert!(
            !filtered
                .iter()
                .any(|f| f.path.eq_ignore_ascii_case("C:\\Google")),
            "被忽略的目录不应出现在结果里"
        );
        // 对照组：同一个盘不忽略时，它应该在。
        let baseline = scan(&c_only, &AppSettings::default()).expect("扫描失败");
        assert!(
            baseline
                .iter()
                .any(|f| f.path.eq_ignore_ascii_case("C:\\Google")),
            "未忽略时 C:\\Google 应出现在结果里"
        );
    }
}
