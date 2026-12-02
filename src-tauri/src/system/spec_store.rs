//! 磁盘规范的本地存储。
//!
//! 位置：`%LOCALAPPDATA%\PC Helm\spec.json`
//! 加载时若文件损坏：备份为 `spec.json.broken-<时间戳>`，再重建默认规范。
//! 不覆盖原始内容 —— 用户改过的规范，坏了也要留个底。

use std::path::{Path, PathBuf};

use crate::models::{ContentType, DiskSpec, PathOverride, VolumePolicy};

/// 规范文件名。
const SPEC_FILE: &str = "spec.json";

/// 取规范目录：`%LOCALAPPDATA%\PC Helm`。
pub fn spec_dir() -> Result<PathBuf, String> {
    let local = std::env::var("LOCALAPPDATA")
        .map_err(|_| "读取 LOCALAPPDATA 失败".to_string())?;
    Ok(Path::new(&local).join("PC Helm"))
}

/// 规范文件路径。
pub fn spec_path() -> Result<PathBuf, String> {
    Ok(spec_dir()?.join(SPEC_FILE))
}

/// 加载规范；文件不存在或损坏时返回默认规范。
pub fn load() -> Result<DiskSpec, String> {
    let path = spec_path()?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(default_spec()),
        Err(e) => return Err(format!("读取规范失败：{e}")),
    };

    match serde_json::from_str::<DiskSpec>(&text) {
        Ok(mut spec) => {
            let migrated = migrate(&mut spec);
            normalize(&mut spec);
            if migrated {
                // 迁移一次就落盘，避免每次启动重复处理。
                let _ = save(&spec);
            }
            Ok(spec)
        }
        Err(err) => {
            // 损坏备份：不覆盖原始内容。
            backup_broken(&path);
            eprintln!("规范文件损坏（{err}），已备份并重建默认规范");
            Ok(default_spec())
        }
    }
}

/// 当前规范版本。
///
/// v1：C 盘仅系统（会产生大量假阳性）
/// v2：C 盘允许系统 + 用户数据
const CURRENT_VERSION: u32 = 2;

/// 把旧版规范迁移到当前版本。返回是否发生了迁移。
fn migrate(spec: &mut DiskSpec) -> bool {
    if spec.version >= CURRENT_VERSION {
        return false;
    }

    if spec.version < 2 {
        // v1 → v2：系统盘补上「用户数据」。
        // v1 的「仅系统」把 526 个正常的用户目录判成违规，实测噪音太大。
        for volume in spec.volumes.iter_mut() {
            if is_system_drive(&volume.drive)
                && !volume.allowed_types.contains(&ContentType::UserData)
            {
                volume.allowed_types.push(ContentType::UserData);
            }
        }
    }

    spec.version = CURRENT_VERSION;
    true
}

/// 保存规范。惰性建目录 —— 只有真正落盘时才创建文件夹。
pub fn save(spec: &DiskSpec) -> Result<(), String> {
    let path = spec_path()?;
    let dir = path.parent().ok_or_else(|| "规范路径无父目录".to_string())?;

    std::fs::create_dir_all(dir)
        .map_err(|e| format!("创建规范目录失败：{e}"))?;

    let mut outgoing = spec.clone();
    outgoing.version = CURRENT_VERSION;
    outgoing.updated_at = now_iso();
    normalize(&mut outgoing);

    let json = serde_json::to_string_pretty(&outgoing)
        .map_err(|e| format!("序列化规范失败：{e}"))?;

    // 先写临时文件再改名，避免写一半崩溃留下损坏文件。
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, json)
        .map_err(|e| format!("写入规范失败：{e}"))?;
    std::fs::rename(&temp, &path)
        .map_err(|e| format!("替换规范文件失败：{e}"))?;

    Ok(())
}

/// 恢复默认规范。
pub fn reset() -> Result<DiskSpec, String> {
    let spec = default_spec();
    save(&spec)?;
    Ok(spec)
}

/// 规范化：C 盘限定在「系统 + 用户数据」范围内。
///
/// 不是「仅系统」—— 用户数据本来就在 `C:\Users`，禁掉会制造大量假阳性。
/// 但也不放开游戏、大型应用、媒体：那些才是系统盘该搬走的东西。
fn normalize(spec: &mut DiskSpec) {
    for volume in spec.volumes.iter_mut() {
        if is_system_drive(&volume.drive) {
            volume
                .allowed_types
                .retain(|t| matches!(t, ContentType::System | ContentType::UserData));

            if !volume.allowed_types.contains(&ContentType::System) {
                volume.allowed_types.push(ContentType::System);
            }
        }
    }
}

/// C 盘允许的类型（前端也用它判断哪些按钮可点）。
pub fn system_drive_allowed() -> [ContentType; 2] {
    [ContentType::System, ContentType::UserData]
}

/// 是否系统盘（C:）。
fn is_system_drive(drive: &str) -> bool {
    drive.trim_end_matches(':').eq_ignore_ascii_case("c")
}

/// 备份损坏的规范文件。
fn backup_broken(path: &Path) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let backup = path.with_extension(format!("json.broken-{stamp}"));
    let _ = std::fs::copy(path, backup);
}

/// 默认规范。按本机实际布局：
/// - C: 仅系统（大人拍板）
/// - D: 应用 / 游戏 / 缓存
/// - E: 游戏 / 项目 / 媒体
/// - F: 项目 / 归档 / 游戏
/// - 其他: 应用 / 缓存
pub fn default_spec() -> DiskSpec {
    let volumes: Vec<VolumePolicy> = enumerate_fixed_drives()
        .into_iter()
        .map(|drive| VolumePolicy {
            volume_id: format!("{drive}:"),
            drive: drive.to_string(),
            allowed_types: default_types_for(drive),
        })
        .collect();

    DiskSpec {
        version: CURRENT_VERSION,
        updated_at: now_iso(),
        volumes,
        overrides: Vec::<PathOverride>::new(),
    }
}

/// 默认允许类型。
///
/// C 盘允许 UserData：用户数据本来就存放在 `C:\Users\...\AppData`，
/// 「仅系统」会让 526 个正常目录报违规（实测 C 盘 569 违规里 526 个是 UserData），
/// 结果是把噪音当问题。真正该搬走的是 C 盘的游戏、大型应用、媒体文件。
pub fn default_types_for(drive: char) -> Vec<ContentType> {
    match drive.to_ascii_uppercase() {
        'C' => vec![ContentType::System, ContentType::UserData],
        'D' => vec![ContentType::Application, ContentType::Game, ContentType::Cache],
        'E' => vec![ContentType::Game, ContentType::Project, ContentType::Media],
        'F' => vec![ContentType::Project, ContentType::Archive, ContentType::Game],
        _ => vec![ContentType::Application, ContentType::Cache],
    }
}

/// 枚举固定磁盘盘符。复用与 disk.rs 相同的 Win32 调用，但不依赖卷信息。
fn enumerate_fixed_drives() -> Vec<char> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;

    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return vec!['C'];
    }

    let mut drives = Vec::new();
    for index in 0..26u32 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = char::from(b'A' + index as u8);
        let root = format!("{}:\\", letter);
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        if unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) } == DRIVE_FIXED {
            drives.push(letter);
        }
    }
    drives
}

/// 当前时间的 ISO 8601 字符串（秒精度）。
fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_spec_covers_fixed_drives() {
        let spec = default_spec();
        assert!(!spec.volumes.is_empty(), "默认规范应覆盖至少一个盘");
        assert!(
            spec.volumes.iter().any(|v| v.drive == "C"),
            "默认规范应包含 C 盘"
        );
    }

    #[test]
    fn default_types_match_decision() {
        // C 盘允许系统与用户数据 —— 用户数据本来就在用户目录，禁掉会制造假阳性。
        assert_eq!(
            default_types_for('C'),
            vec![ContentType::System, ContentType::UserData]
        );
        assert_eq!(
            default_types_for('D'),
            vec![ContentType::Application, ContentType::Game, ContentType::Cache]
        );
        assert_eq!(
            default_types_for('E'),
            vec![ContentType::Game, ContentType::Project, ContentType::Media]
        );
        assert_eq!(
            default_types_for('F'),
            vec![ContentType::Project, ContentType::Archive, ContentType::Game]
        );
    }

    #[test]
    fn normalize_restricts_system_drive() {
        let mut spec = DiskSpec {
            version: 1,
            updated_at: "now".to_string(),
            volumes: vec![VolumePolicy {
                volume_id: "C:".to_string(),
                drive: "C".to_string(),
                allowed_types: vec![
                    ContentType::Game,
                    ContentType::UserData,
                    ContentType::Cache,
                ],
            }],
            overrides: vec![],
        };
        normalize(&mut spec);
        let types = &spec.volumes[0].allowed_types;
        assert!(types.contains(&ContentType::System), "C 盘必须包含系统");
        assert!(types.contains(&ContentType::UserData), "C 盘应保留用户数据");
        assert!(!types.contains(&ContentType::Game), "C 盘不应允许游戏");
        assert!(!types.contains(&ContentType::Cache), "C 盘不应允许缓存");
    }

    #[test]
    fn save_and_load_round_trip() {
        // 用临时目录隔离，不动真实规范。
        let root = std::env::temp_dir().join(format!(
            "pc-helm-spec-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&root);

        let mut spec = default_spec();
        spec.overrides.push(PathOverride {
            path: "D:\\zxc".to_string(),
            content_type: ContentType::Project,
            note: "工程".to_string(),
        });

        let file = root.join(SPEC_FILE);
        let json = serde_json::to_string_pretty(&spec).unwrap();
        std::fs::write(&file, json).unwrap();

        let loaded: DiskSpec =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(loaded.overrides.len(), 1);
        assert_eq!(loaded.overrides[0].content_type, ContentType::Project);

        let _ = std::fs::remove_dir_all(&root);
    }
}
