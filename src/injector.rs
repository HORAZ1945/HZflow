use crate::config::OutputMode;
use arboard::Clipboard;
use std::thread;
use std::time::Duration;

#[cfg(target_os = "windows")]
fn is_ctrl_physically_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe { (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(target_os = "windows"))]
fn is_ctrl_physically_down() -> bool {
    false
}

/// Directly types UTF-16 Unicode text (Persian & English) into the active cursor
/// using native Win32 `SendInput` (`KEYEVENTF_UNICODE`) — NEVER touches the clipboard!
#[cfg(target_os = "windows")]
fn type_unicode_direct(text: &str) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput,
    };

    // Wait briefly if Ctrl is still physically held so browsers like Opera GX don't treat
    // incoming characters as Ctrl+key shortcuts.
    for _ in 0..12 {
        if !is_ctrl_physically_down() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    let units: Vec<u16> = text.encode_utf16().collect();
    if units.is_empty() {
        return;
    }

    // Send in small chunks so Opera GX / Chromium text fields accept every character reliably
    for chunk in units.chunks(32) {
        let mut inputs: Vec<INPUT> = Vec::with_capacity(chunk.len() * 2);
        for &u in chunk {
            let down = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: u,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            let up = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: u,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            inputs.push(down);
            inputs.push(up);
        }
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
        thread::sleep(Duration::from_millis(6));
    }
}

#[cfg(not(target_os = "windows"))]
fn type_unicode_direct(_text: &str) {}

/// Delivers dictated text directly into the active window (Opera GX, editors, chat apps, etc.)
/// WITHOUT touching or overwriting the Windows clipboard unless CopyOnly mode is explicitly selected.
pub fn deliver_text(text: &str, mode: OutputMode) -> Result<(), String> {
    if text.is_empty() || text.trim().is_empty() {
        return Ok(());
    }

    if matches!(mode, OutputMode::CopyOnly) {
        let mut clipboard = Clipboard::new().map_err(|e| format!("Clipboard error: {e}"))?;
        clipboard
            .set_text(text.to_string())
            .map_err(|e| format!("Clipboard write error: {e}"))?;
        return Ok(());
    }

    type_unicode_direct(text);
    Ok(())
}

pub fn copy_to_clipboard(text: &str) {
    if let Ok(mut cb) = Clipboard::new() {
        let _ = cb.set_text(text.to_string());
    }
}

#[cfg(target_os = "windows")]
pub fn set_launch_on_startup(enable: bool) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
        RegOpenKeyExW, RegSetValueExW,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = to_wide("HZFlow");
    let mut hkey: HKEY = std::ptr::null_mut();

    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) == 0 {
            if enable {
                if let Ok(exe) = std::env::current_exe() {
                    let val = to_wide(&format!("\"{}\"", exe.display()));
                    RegSetValueExW(
                        hkey,
                        name.as_ptr(),
                        0,
                        REG_SZ,
                        val.as_ptr() as *const u8,
                        (val.len() * 2) as u32,
                    );
                }
            } else {
                RegDeleteValueW(hkey, name.as_ptr());
            }
            RegCloseKey(hkey);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_launch_on_startup(_enable: bool) {}
