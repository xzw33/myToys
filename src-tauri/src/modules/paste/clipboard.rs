use crate::modules::paste::model::ClipboardSnapshot;
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;
const CF_DIBV5: u32 = 17;
const MAX_TEXT_BYTES: usize = 1024 * 1024;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn open_clipboard_retry() -> bool {
    for _ in 0..10 {
        if OpenClipboard(None).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn html_clipboard_format() -> u32 {
    let name = wide("HTML Format");
    unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) }
}

unsafe fn read_unicode_text() -> Option<String> {
    let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
    let size = GlobalSize(HGLOBAL(handle.0));
    if size > MAX_TEXT_BYTES {
        return None;
    }
    let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u16;
    if ptr.is_null() {
        return None;
    }
    let count = size / 2;
    let slice = std::slice::from_raw_parts(ptr, count);
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    let text = String::from_utf16_lossy(&slice[..len]);
    let _ = GlobalUnlock(HGLOBAL(handle.0));
    Some(text)
}

unsafe fn read_html_bytes() -> Option<Vec<u8>> {
    let format = html_clipboard_format();
    if format == 0 || IsClipboardFormatAvailable(format).is_err() {
        return None;
    }
    let handle = GetClipboardData(format).ok()?;
    let size = GlobalSize(HGLOBAL(handle.0));
    if size == 0 || size > MAX_TEXT_BYTES {
        return None;
    }
    let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u8;
    if ptr.is_null() {
        return None;
    }
    let bytes = std::slice::from_raw_parts(ptr, size).to_vec();
    let _ = GlobalUnlock(HGLOBAL(handle.0));
    Some(bytes)
}

/// 解析 CF_HTML 头：StartHTML / EndHTML / StartFragment / EndFragment 均为从数据起始算起的字节偏移
pub fn parse_cf_html(bytes: &[u8]) -> Option<String> {
    let header_text = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let find_offset = |key: &str| -> Option<isize> {
        header_text.lines().find_map(|line| {
            let line = line.trim();
            line.strip_prefix(key).and_then(|rest| rest.trim().parse::<isize>().ok())
        })
    };
    let start_fragment = find_offset("StartFragment:");
    let end_fragment = find_offset("EndFragment:");
    let start_html = find_offset("StartHTML:");
    let end_html = find_offset("EndHTML:");
    let (start, end) = match (start_fragment, end_fragment) {
        (Some(s), Some(e)) if s >= 0 && e > s && (e as usize) <= bytes.len() => (s as usize, e as usize),
        _ => match (start_html, end_html) {
            (Some(s), Some(e)) if s >= 0 && e > s && (e as usize) <= bytes.len() => (s as usize, e as usize),
            _ => {
                // 无有效偏移时退回整个文本
                let text = String::from_utf8_lossy(bytes).to_string();
                return Some(text);
            }
        },
    };
    let fragment = &bytes[start..end];
    let text = String::from_utf8_lossy(fragment).to_string();
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

/// 读取剪贴板：文本 / HTML / 图片存在性；记录超限标记
pub fn read_clipboard() -> Result<ClipboardSnapshot, String> {
    unsafe {
        if !open_clipboard_retry() {
            return Err("剪贴板被其他程序占用，请稍后重试".into());
        }
        let result = (|| -> Result<ClipboardSnapshot, String> {
            let mut snap = ClipboardSnapshot::default();
            if IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok() {
                if let Some(text) = read_unicode_text() {
                    if text.len() > MAX_TEXT_BYTES {
                        snap.too_large = true;
                    } else if !text.is_empty() {
                        snap.text = Some(text);
                    }
                } else if IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok() {
                    // 格式存在但读取失败/超限：按超限处理
                    snap.too_large = true;
                }
            }
            if let Some(bytes) = read_html_bytes() {
                if bytes.len() > MAX_TEXT_BYTES {
                    snap.too_large = true;
                } else if let Some(html) = parse_cf_html(&bytes) {
                    if html.len() > MAX_TEXT_BYTES {
                        snap.too_large = true;
                    } else {
                        snap.html = Some(html);
                    }
                }
            }
            snap.has_image = IsClipboardFormatAvailable(CF_DIB).is_ok()
                || IsClipboardFormatAvailable(CF_DIBV5).is_ok();
            Ok(snap)
        })();
        let _ = CloseClipboard();
        result
    }
}

/// 写入纯文本到剪贴板（CF_UNICODETEXT），打开失败按 20ms 重试 10 次。
pub fn write_text(text: &str) -> Result<(), String> {
    unsafe {
        if !open_clipboard_retry() {
            return Err("无法打开剪贴板".into());
        }
        let result = (|| -> Result<(), String> {
            EmptyClipboard().map_err(|e| format!("清空剪贴板失败：{e}"))?;
            let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = utf16.len() * std::mem::size_of::<u16>();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|e| format!("分配剪贴板内存失败：{e}"))?;
            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                return Err("锁定剪贴板内存失败".into());
            }
            std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
            let _ = GlobalUnlock(hmem);
            SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)).map_err(|e| format!("写入剪贴板失败：{e}"))?;
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cf_html_fragment() {
        let html_body = "<p>Hello <b>World</b></p>";
        let header = "Version:0.9\r\nStartHTML:0000000100\r\nEndHTML:0000000200\r\nStartFragment:0000000150\r\nEndFragment:0000000180\r\n";
        let mut data = header.as_bytes().to_vec();
        // 补齐偏移以匹配真实格式（StartFragment 指向片段起点）
        let start_frag = data.len();
        let frag = html_body.as_bytes();
        data.extend_from_slice(frag);
        let end_frag = data.len();
        let header = format!(
            "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n",
            0, data.len(), start_frag, end_frag
        );
        // 偏移基于完整头；重写头并重新计算片段偏移
        let mut payload = header.as_bytes().to_vec();
        let sf = payload.len();
        payload.extend_from_slice(frag);
        let ef = payload.len();
        let header2 = format!(
            "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n",
            0, payload.len(), sf, ef
        );
        let mut final_bytes = header2.as_bytes().to_vec();
        let sf2 = final_bytes.len();
        final_bytes.extend_from_slice(frag);
        let ef2 = final_bytes.len();
        let header3 = format!(
            "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n",
            0, final_bytes.len(), sf2, ef2
        );
        let mut data3 = header3.as_bytes().to_vec();
        data3.extend_from_slice(frag);
        // 头长度可能因数字位数变化而不稳定；直接按实际偏移构造固定长度头
        let mut frag_offset = 0usize;
        let mut header_final = String::new();
        for _ in 0..3 {
            let candidate = format!(
                "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n",
                0,
                header_final.len() + frag.len(),
                frag_offset,
                frag_offset + frag.len()
            );
            // 重新计算
            let sf = candidate.len();
            let total = sf + frag.len();
            let candidate = format!(
                "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n",
                0, total, sf, total
            );
            frag_offset = candidate.len();
            header_final = candidate;
        }
        let mut bytes = header_final.as_bytes().to_vec();
        assert_eq!(bytes.len(), frag_offset);
        bytes.extend_from_slice(frag);
        let parsed = parse_cf_html(&bytes).unwrap();
        assert_eq!(parsed, html_body);
    }

    #[test]
    fn malformed_offsets_fall_back_to_text() {
        let bytes = "Version:0.9\r\nStartFragment:999999\r\nEndFragment:9999999\r\nplain text";
        let parsed = parse_cf_html(bytes.as_bytes()).unwrap();
        assert!(parsed.contains("Version:0.9"));
    }
}
