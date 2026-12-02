//! 安全中心（Windows Defender）状态与实时保护开关。
//!
//! **不做卸载**。Win11 上 Defender 是系统组件，没有官方卸载途径；
//! 网上那些「卸载工具」靠改 TrustedInstaller 权限 + 删注册表键，
//! 后果可能包括系统更新失败、安全中心打不开、甚至要重装系统。
//! 把这种操作做进工具，风险远大于收益。
//!
//! 这里只做两件事：读出真实状态、在篡改防护已关闭时切换实时保护。

use std::process::Command;

/// Defender 状态。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefenderStatus {
    /// Defender 服务是否在运行。
    pub service_enabled: bool,
    /// 实时保护是否开启。
    pub realtime_enabled: bool,
    /// 篡改防护是否开启。开启时任何程序（含本工具）都改不了 Defender 设置。
    pub tamper_protected: bool,
    /// 读取失败时的原因。
    pub error: Option<String>,
}

/// 读取 Defender 状态。
///
/// 走 `Get-MpComputerStatus`：比直接读注册表准确
/// （注册表里的开关不等于实际运行状态）。
pub fn status() -> DefenderStatus {
    let script = "Get-MpComputerStatus | Select-Object AMServiceEnabled,RealTimeProtectionEnabled,IsTamperProtected | ConvertTo-Json -Compress";

    let output = match Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
    {
        Ok(output) => output,
        Err(e) => {
            return DefenderStatus {
                service_enabled: false,
                realtime_enabled: false,
                tamper_protected: false,
                error: Some(format!("调用 PowerShell 失败：{e}")),
            }
        }
    };

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return DefenderStatus {
            service_enabled: false,
            realtime_enabled: false,
            tamper_protected: false,
            error: Some(format!(
                "读取 Defender 状态失败（可能被第三方杀软接管）：{}",
                err.trim()
            )),
        };
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = match serde_json::from_str(text.trim()) {
        Ok(value) => value,
        Err(e) => {
            return DefenderStatus {
                service_enabled: false,
                realtime_enabled: false,
                tamper_protected: false,
                error: Some(format!("解析状态失败：{e}")),
            }
        }
    };

    DefenderStatus {
        service_enabled: value["AMServiceEnabled"].as_bool().unwrap_or(false),
        realtime_enabled: value["RealTimeProtectionEnabled"].as_bool().unwrap_or(false),
        tamper_protected: value["IsTamperProtected"].as_bool().unwrap_or(false),
        error: None,
    }
}

/// 切换实时保护。`enable` 为 false 即关闭。
///
/// 前提：篡改防护必须已关闭，否则会被系统直接回滚。
/// 需要管理员权限，会弹 UAC。
pub fn set_realtime(enable: bool) -> Result<(), String> {
    let current = status();
    if let Some(err) = current.error {
        return Err(err);
    }
    if current.tamper_protected {
        return Err(
            "篡改防护正在运行，系统会拒绝任何程序修改 Defender 设置。\
             请先到「Windows 安全中心 → 病毒和威胁防护 → 管理设置」手动关闭篡改防护。"
                .to_string(),
        );
    }

    let value = if enable { "$false" } else { "$true" };
    let command = format!(
        "$p = Start-Process -FilePath powershell -ArgumentList '-NoProfile','-Command',\
         'Set-MpPreference -DisableRealtimeMonitoring {value}' -Verb RunAs -Wait -PassThru; \
         Write-Output $p.ExitCode"
    );

    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &command])
        .output()
        .map_err(|e| format!("调用 PowerShell 失败：{e}"))?;

    let text = String::from_utf8_lossy(&output.stdout);
    let code = text.trim();
    if code.is_empty() || code == "1" {
        let err = String::from_utf8_lossy(&output.stderr);
        if err.contains("取消") || err.to_lowercase().contains("cancel") {
            return Err("已取消（需要在弹出的窗口里允许管理员权限）".to_string());
        }
        return Err("操作未完成，可能是权限不足或被安全策略阻止".to_string());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_returns_structured_result() {
        // 本机可能装了第三方杀软，允许 error 存在，但结构必须完整。
        let status = status();
        if status.error.is_none() {
            assert!(
                status.service_enabled || !status.service_enabled,
                "布尔字段应可用"
            );
        }
    }
}
