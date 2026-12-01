//! WMI 查询基础层：通过 COM 执行 WQL，把结果转成字符串键值表。
//!
//! 纯只读：只做 ExecQuery，不调用任何写入或方法调用。

use std::collections::HashMap;

use windows::core::{BSTR, GUID, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoTaskMemFree, CoUninitialize,
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VariantClear, VariantToStringAlloc, VARIANT};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
    WBEM_GENERIC_FLAG_TYPE,
};

const CLSID_WBEM_LOCATOR: GUID = GUID::from_u128(0x4590f811_1d3a_11d0_891f_00aa004b2e24);

/// 在默认命名空间 ROOT\CIMV2 执行查询。
pub(crate) fn query(
    wql: &str,
    fields: &[&str],
) -> Result<Vec<HashMap<String, String>>, String> {
    query_ns("ROOT\\CIMV2", wql, fields)
}

/// 在指定命名空间执行查询（如 root\WMI 取温度与显示器）。
pub(crate) fn query_ns(
    namespace: &str,
    wql: &str,
    fields: &[&str],
) -> Result<Vec<HashMap<String, String>>, String> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        // RPC_E_CHANGED_MODE 表示当前线程已是其他套间模型，仍可继续用。
        let need_uninit = hr.is_ok();

        let result = query_inner(namespace, wql, fields);

        if need_uninit {
            CoUninitialize();
        }
        result
    }
}

unsafe fn query_inner(
    namespace: &str,
    wql: &str,
    fields: &[&str],
) -> Result<Vec<HashMap<String, String>>, String> {
    let locator: IWbemLocator = CoCreateInstance(&CLSID_WBEM_LOCATOR, None, CLSCTX_INPROC_SERVER)
        .map_err(|e| format!("创建 WMI 定位器失败: {e}"))?;

    let services = locator
        .ConnectServer(
            &BSTR::from(namespace),
            &BSTR::new(),
            &BSTR::new(),
            &BSTR::new(),
            0,
            &BSTR::new(),
            None,
        )
        .map_err(|e| format!("连接 WMI 命名空间失败: {e}"))?;

    CoSetProxyBlanket(
        &services,
        RPC_C_AUTHN_WINNT,
        RPC_C_AUTHZ_NONE,
        None,
        RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
        None,
        EOAC_NONE,
    )
    .map_err(|e| format!("设置 WMI 安全级别失败: {e}"))?;

    let enumerator = services
        .ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(wql),
            WBEM_GENERIC_FLAG_TYPE(WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0),
            None,
        )
        .map_err(|e| format!("执行 WMI 查询失败: {e}"))?;

    let mut rows = Vec::new();
    loop {
        let mut objects: [Option<IWbemClassObject>; 1] = [None];
        let mut returned = 0u32;
        enumerator
            .Next(-1, &mut objects, &mut returned)
            .ok()
            .map_err(|e| format!("枚举 WMI 结果失败: {e}"))?;

        if returned == 0 {
            break;
        }

        if let Some(object) = objects[0].take() {
            rows.push(read_row(&object, fields));
        }
    }

    Ok(rows)
}

unsafe fn read_row(object: &IWbemClassObject, fields: &[&str]) -> HashMap<String, String> {
    let mut row = HashMap::new();

    for field in fields {
        let name: Vec<u16> = field.encode_utf16().chain(std::iter::once(0)).collect();
        let mut variant = VARIANT::default();

        if object
            .Get(PCWSTR(name.as_ptr()), 0, &mut variant, None, None)
            .is_ok()
        {
            if let Some(text) = variant_text(&variant) {
                row.insert((*field).to_string(), text);
            }
        }

        let _ = VariantClear(&mut variant);
    }

    row
}

unsafe fn variant_text(variant: &VARIANT) -> Option<String> {
    let allocated = VariantToStringAlloc(variant).ok()?;
    let text = allocated.to_string().unwrap_or_default();
    CoTaskMemFree(Some(allocated.0 as *const core::ffi::c_void));

    if text.trim().is_empty() {
        None
    } else {
        Some(text.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_physical_memory() {
        let rows = query(
            "SELECT Capacity, Speed, Manufacturer, PartNumber FROM Win32_PhysicalMemory",
            &["Capacity", "Speed", "Manufacturer", "PartNumber"],
        )
        .expect("WMI 查询内存失败");

        assert!(!rows.is_empty(), "没有读到内存条");
        for row in &rows {
            println!("{row:?}");
        }
    }
}
