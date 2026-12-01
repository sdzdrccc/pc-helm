use serde::Serialize;

/// 一条开机启动项。
///
/// 阶段 1 只读：不含任何写入所需字段。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    /// 注册表值名，通常是应用名。
    pub name: String,
    /// 注册表值数据，即启动命令。
    pub command: String,
    /// 作用域：HKCU（当前用户）或 HKLM（本机）。
    pub scope: String,
    /// 完整注册表路径，便于用户核对。
    pub location: String,
}
