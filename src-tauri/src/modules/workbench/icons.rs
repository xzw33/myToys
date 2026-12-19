use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ, RGBQUAD,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::FSCTL_GET_REPARSE_POINT;
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn encode_png_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Option<Vec<u8>> {
    let img = image::RgbaImage::from_raw(width, height, pixels)?;
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .ok()?;
    Some(buf.into_inner())
}

/// 从 HICON 提取 RGBA 像素（处理 32 位 alpha 与 1 位掩码透明）
unsafe fn icon_to_rgba(hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = ICONINFO::default();
    GetIconInfo(hicon, &mut info).ok()?;
    let color = info.hbmColor;
    let mask = info.hbmMask;
    if color.0.is_null() {
        if !mask.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(mask.0));
        }
        return None;
    }

    let result = (|| -> Option<(u32, u32, Vec<u8>)> {
        let mut bmp = BITMAP::default();
        if GetObjectW(
            HGDIOBJ(color.0),
            size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut c_void),
        ) == 0
        {
            return None;
        }
        let w = bmp.bmWidth;
        let h = bmp.bmHeight;
        if w <= 0 || h <= 0 || w > 256 || h > 256 {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        if dc.0.is_null() {
            return None;
        }

        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let count = (w as usize) * (h as usize);
        let mut pixels = vec![0u8; count * 4];
        let got = GetDIBits(
            dc,
            color,
            0,
            h as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );
        if got == 0 {
            let _ = DeleteDC(dc);
            return None;
        }

        // 是否包含有效的 alpha 通道
        let has_alpha = pixels.chunks_exact(4).any(|p| p[3] != 0);

        let mut mask_bits: Vec<u8> = Vec::new();
        let mut mask_stride = 0usize;
        if !has_alpha && !mask.0.is_null() {
            #[repr(C)]
            struct MaskBitmapInfo {
                header: BITMAPINFOHEADER,
                colors: [RGBQUAD; 2],
            }
            let mut mask_bi = MaskBitmapInfo {
                header: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: h,
                    biPlanes: 1,
                    biBitCount: 1,
                    biCompression: BI_RGB.0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                colors: [
                    RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 },
                    RGBQUAD { rgbBlue: 255, rgbGreen: 255, rgbRed: 255, rgbReserved: 0 },
                ],
            };
            mask_stride = (((w as usize) + 31) / 32) * 4;
            mask_bits = vec![0u8; mask_stride * (h as usize)];
            let got_mask = GetDIBits(
                dc,
                mask,
                0,
                h as u32,
                Some(mask_bits.as_mut_ptr() as *mut c_void),
                &mut mask_bi as *mut MaskBitmapInfo as *mut BITMAPINFO,
                DIB_RGB_COLORS,
            );
            if got_mask == 0 {
                mask_bits.clear();
            }
        }
        let _ = DeleteDC(dc);

        // BGRA -> RGBA
        let mut rgba = vec![0u8; count * 4];
        for y in 0..(h as usize) {
            for x in 0..(w as usize) {
                let idx = (y * (w as usize) + x) * 4;
                let b = pixels[idx];
                let g = pixels[idx + 1];
                let r = pixels[idx + 2];
                let alpha = if has_alpha {
                    pixels[idx + 3]
                } else if !mask_bits.is_empty() {
                    // mask 位图默认自底向上；位为 1 表示透明
                    let mask_y = (h as usize) - 1 - y;
                    let byte = mask_bits[mask_y * mask_stride + x / 8];
                    let bit = (byte >> (7 - (x % 8))) & 1;
                    if bit == 1 { 0 } else { 255 }
                } else {
                    255
                };
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = alpha;
            }
        }
        Some((w as u32, h as u32, rgba))
    })();

    let _ = DeleteObject(HGDIOBJ(color.0));
    if !mask.0.is_null() {
        let _ = DeleteObject(HGDIOBJ(mask.0));
    }
    result
}

/// 提取指定 exe / 快捷方式路径的图标，返回 data:image/png;base64,...；失败返回 None
pub fn extract_icon_data_url(path: &str) -> Option<String> {
    // GDI / Shell 图标提取串行执行，避免并发访问 Shell 图像列表时偶发失败
    static EXTRACT_LOCK: Mutex<()> = Mutex::new(());
    let _guard = EXTRACT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path_w = wide(trimmed);
    let mut shfi = SHFILEINFOW::default();
    let res = unsafe {
        SHGetFileInfoW(
            PCWSTR(path_w.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut shfi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if res == 0 || shfi.hIcon.0.is_null() {
        return None;
    }
    let rgba = unsafe { icon_to_rgba(shfi.hIcon) };
    unsafe {
        let _ = DestroyIcon(shfi.hIcon);
    }
    let (w, h, pixels) = rgba?;
    let png = encode_png_rgba(w, h, pixels)?;
    Some(format!("data:image/png;base64,{}", base64_encode(&png)))
}

/// 解析 WindowsApps 执行别名（AppExecLink 重解析点）指向的真实 exe 路径，
/// 例如 wt.exe -> WindowsApps 包内的实际可执行文件，用于提取软件本身的图标。
pub fn resolve_exec_alias_target(path: &str) -> Option<String> {
    const IO_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;
    let path_w = wide(path);
    unsafe {
        let handle = CreateFileW(
            PCWSTR(path_w.as_ptr()),
            0x8000_0000, // GENERIC_READ
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(FILE_FLAG_OPEN_REPARSE_POINT.0 | FILE_ATTRIBUTE_NORMAL.0),
            None,
        )
        .ok()?;
        let mut buf = vec![0u8; 8192];
        let mut ret = 0u32;
        let res = DeviceIoControl(
            handle,
            FSCTL_GET_REPARSE_POINT,
            None,
            0,
            Some(buf.as_mut_ptr() as *mut c_void),
            buf.len() as u32,
            Some(&mut ret),
            None,
        );
        let _ = CloseHandle(handle);
        res.ok()?;
        let len = ret as usize;
        if len < 16 {
            return None;
        }
        let tag = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if tag != IO_REPARSE_TAG_APPEXECLINK {
            return None;
        }
        // 8 字节头 + 4 字节版本号之后依次是 4 个以 NUL 结尾的 UTF-16 字符串：
        // [0] 包族名，[1] AppUserModelId，[2] 真实目标 exe 路径，[3] 标志位
        let mut off = 12usize;
        let mut strings: Vec<String> = Vec::new();
        while off + 2 <= len && strings.len() < 4 {
            let mut end = off;
            while end + 1 < len && !(buf[end] == 0 && buf[end + 1] == 0) {
                end += 2;
            }
            let units: Vec<u16> = buf[off..end.min(len)]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            strings.push(String::from_utf16_lossy(&units));
            off = end + 2;
        }
        let target = strings.get(2)?.trim().to_string();
        if target.is_empty() || !std::path::Path::new(&target).is_file() {
            None
        } else {
            Some(target)
        }
    }
}

fn cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 带缓存的图标查询（键为路径小写）
pub fn get_app_icon(path: &str) -> Option<String> {
    let key = path.trim().to_lowercase();
    if key.is_empty() {
        return None;
    }
    if let Ok(guard) = cache().lock() {
        if let Some(cached) = guard.get(&key) {
            return cached.clone();
        }
    }
    // 动作清单里保存的可能是 .lnk 或 WindowsApps 别名，统一解析到真实 exe 再取图标：
    // 避免快捷方式箭头叠加和别名存根的通用图标
    let lower = key.to_lowercase();
    let resolved = if lower.ends_with(".lnk") {
        crate::modules::workbench::apps::resolve_shortcut_target(path).unwrap_or_else(|| path.to_string())
    } else if lower.contains("\\appdata\\local\\microsoft\\windowsapps\\") {
        resolve_exec_alias_target(path).unwrap_or_else(|| path.to_string())
    } else {
        path.to_string()
    };
    let result = extract_icon_data_url(&resolved);
    if let Ok(mut guard) = cache().lock() {
        guard.insert(key, result.clone());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    #[ignore = "依赖 Windows 桌面与本机文件"]
    fn extracts_notepad_icon_png() {
        let url = extract_icon_data_url("C:\\Windows\\System32\\notepad.exe")
            .expect("notepad icon should be extractable");
        assert!(url.starts_with("data:image/png;base64,iVBOR"));
        assert!(url.len() > 100);
    }

    #[test]
    #[ignore = "依赖本机 WindowsApps 别名"]
    fn resolves_exec_alias_target_for_wt() {
        let local = std::env::var("LOCALAPPDATA").unwrap();
        let alias = std::path::PathBuf::from(local)
            .join("Microsoft")
            .join("WindowsApps")
            .join("wt.exe");
        if !alias.exists() {
            return;
        }
        let target = resolve_exec_alias_target(alias.to_string_lossy().as_ref())
            .expect("应解析出别名目标");
        assert!(target.to_lowercase().contains("windowsterminal"));
        let url = extract_icon_data_url(&target).expect("应能从真实 exe 提取图标");
        assert!(url.starts_with("data:image/png;base64,iVBOR"));
    }

}
