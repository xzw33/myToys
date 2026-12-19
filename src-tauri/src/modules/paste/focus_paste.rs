use std::ffi::c_void;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

pub fn foreground_window() -> isize {
    unsafe {
        let hwnd = GetForegroundWindow();
        hwnd.0 as isize
    }
}

fn hwnd_from_raw(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

pub enum PasteOutcome {
    Pasted,
    CopiedOnly(String),
}

fn key_event(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

pub fn restore_foreground(raw: isize) {
    if raw == 0 {
        return;
    }
    unsafe {
        let _ = SetForegroundWindow(hwnd_from_raw(raw));
    }
}

/// 恢复目标窗口前台并发送 Ctrl+V；失败时返回已复制的提示，不循环重试
pub fn restore_and_paste(raw: isize) -> PasteOutcome {
    if raw == 0 {
        return PasteOutcome::CopiedOnly("未找到原窗口，已复制，请手动 Ctrl+V".into());
    }
    let target = hwnd_from_raw(raw);
    unsafe {
        let _ = SetForegroundWindow(target);
        std::thread::sleep(Duration::from_millis(30));
        if GetForegroundWindow() != target {
            let _ = SetForegroundWindow(target);
            std::thread::sleep(Duration::from_millis(30));
        }
        if GetForegroundWindow() != target {
            return PasteOutcome::CopiedOnly("目标窗口未回到前台，已复制，请手动 Ctrl+V".into());
        }
        std::thread::sleep(Duration::from_millis(80));
        let inputs = [
            key_event(0x11, false), // Ctrl down
            key_event(0x56, false), // V down
            key_event(0x56, true),  // V up
            key_event(0x11, true),  // Ctrl up
        ];
        let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if sent != inputs.len() as u32 {
            return PasteOutcome::CopiedOnly("模拟按键失败，已复制，请手动 Ctrl+V".into());
        }
        std::thread::sleep(Duration::from_millis(60));
        if GetForegroundWindow() != target {
            return PasteOutcome::CopiedOnly("目标窗口已切换，已复制，请手动 Ctrl+V".into());
        }
        PasteOutcome::Pasted
    }
}
