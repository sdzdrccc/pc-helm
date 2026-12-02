//! 排查日志。
//!
//! 权限相关的问题在用户机器上很难复现，把关键节点写进
//! `%TEMP%\pc-helm-debug.log`，出问题时可以直接看到是
//! 「没提权」「写不进」还是「reg 导入失败」。

use std::io::Write;
use std::path::PathBuf;

/// 日志文件路径。
pub fn log_path() -> PathBuf {
    std::env::temp_dir().join("pc-helm-debug.log")
}

/// 追加一行日志。失败时静默忽略。
pub fn log(message: &str) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
    {
        let _ = writeln!(file, "[{stamp}] {message}");
    }
}

/// 把 ANSI / OEM 代码页的字节转成可读文本。
///
/// `reg.exe` 的中文错误输出是 GBK（代码页 936），
/// 直接按 UTF-8 解码会得到一片乱码，根本看不出错误原因。
pub fn decode_oem(bytes: &[u8]) -> String {
    use windows::Win32::Globalization::{
        MultiByteToWideChar, CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS,
    };

    if bytes.is_empty() {
        return String::new();
    }

    unsafe {
        let len = MultiByteToWideChar(
            CP_OEMCP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            None,
        );
        if len <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut buf = vec![0u16; len as usize];
        MultiByteToWideChar(
            CP_OEMCP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            Some(&mut buf),
        );
        String::from_utf16_lossy(&buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_handles_empty() {
        assert_eq!(decode_oem(&[]), "");
    }

    #[test]
    fn decode_handles_ascii() {
        assert_eq!(decode_oem(b"ok"), "ok");
    }

    #[test]
    fn decode_handles_gbk() {
        // 「拒绝访问」的 GBK 编码
        let gbk = [0xBE, 0xDC, 0xBE, 0xF8, 0xB7, 0xC3, 0xCE, 0xCA];
        let text = decode_oem(&gbk);
        assert!(text.contains("拒绝"), "GBK 解码结果不符：{text}");
    }

    #[test]
    fn log_writes_without_panic() {
        log("测试写入");
    }
}
