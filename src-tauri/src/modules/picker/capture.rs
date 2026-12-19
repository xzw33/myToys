use std::ffi::c_void;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HGDIOBJ,
    ROP_CODE, SRCCOPY,
};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

pub struct Snapshot {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
    /// 行优先 RGBA（alpha 恒为 255）
    pub pixels: Vec<u8>,
}

impl Snapshot {
    pub fn pixel_at(&self, x: i32, y: i32) -> Option<(u8, u8, u8)> {
        if x < self.origin_x || y < self.origin_y {
            return None;
        }
        let lx = x - self.origin_x;
        let ly = y - self.origin_y;
        if lx < 0 || ly < 0 || lx >= self.width as i32 || ly >= self.height as i32 {
            return None;
        }
        let idx = ((ly as usize) * (self.width as usize) + (lx as usize)) * 4;
        if idx + 2 >= self.pixels.len() {
            return None;
        }
        Some((self.pixels[idx], self.pixels[idx + 1], self.pixels[idx + 2]))
    }
}

fn capture_impl() -> Result<Snapshot, String> {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if w <= 0 || h <= 0 {
            return Err("虚拟屏幕尺寸无效".into());
        }

        let screen_dc = GetDC(None);
        if screen_dc.0.is_null() {
            return Err("无法获取屏幕 DC".into());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(None, screen_dc);
            return Err("无法创建内存 DC".into());
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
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
            },
            bmiColors: Default::default(),
        };

        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => b,
            Err(e) => {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return Err(format!("创建位图失败：{e}"));
            }
        };
        if bits.is_null() {
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return Err("位图缓冲区为空".into());
        }
        let old = SelectObject(mem_dc, bitmap);

        let rop = ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0);
        let blt = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, rop);

        let result = if let Err(e) = blt {
            Err(format!("截图失败：{e}"))
        } else {
            let pixel_count = (w as usize) * (h as usize);
            let len = pixel_count * 4;
            let raw = std::slice::from_raw_parts(bits as *const u8, len);
            let mut pixels = vec![0u8; len];
            for i in 0..pixel_count {
                let o = i * 4;
                pixels[o] = raw[o + 2]; // R
                pixels[o + 1] = raw[o + 1]; // G
                pixels[o + 2] = raw[o]; // B
                pixels[o + 3] = 255;
            }
            Ok(Snapshot {
                origin_x: x,
                origin_y: y,
                width: w as u32,
                height: h as u32,
                pixels,
            })
        };

        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        result
    }
}

/// 捕获整个虚拟桌面（所有显示器、物理像素）
pub fn capture_virtual_screen() -> Result<Snapshot, String> {
    unsafe {
        let prev = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let result = capture_impl();
        let _ = SetThreadDpiAwarenessContext(prev);
        let _ = HGDIOBJ::default();
        result
    }
}

pub fn encode_png(snapshot: &Snapshot) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(snapshot.width, snapshot.height, snapshot.pixels.clone())
        .ok_or_else(|| "快照像素数据无效".to_string())?;
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| format!("PNG 编码失败：{e}"))?;
    Ok(buf.into_inner())
}
