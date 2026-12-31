use crate::config::OutputMode;
use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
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

/// Safely delivers text via clipboard + Ctrl+V WITHOUT releasing a physically held Ctrl key!
///
/// Root cause fixed from v1.2.x:
/// When the user physically held `Ctrl+Space` (or `Ctrl+S`, `Ctrl+D`, `Ctrl+A`, `Ctrl+K`)
/// during live streaming dictation, sending `Key::Control, Direction::Release` broke Windows'
/// held-Ctrl state and caused the OS to machine-gun repeat `space`/`s`/`d`/`a`/`k` into the app.
pub fn deliver_text(text: &str, mode: OutputMode) -> Result<(), String> {
    if text.is_empty() || text.trim().is_empty() {
        return Ok(());
    }

    let mut clipboard = Clipboard::new().map_err(|e| format!("Clipboard error: {e}"))?;

    if matches!(mode, OutputMode::CopyOnly) {
        clipboard
            .set_text(text.to_string())
            .map_err(|e| format!("Clipboard write error: {e}"))?;
        return Ok(());
    }

    let previous = if matches!(mode, OutputMode::AutoPastePreserveClipboard) {
        clipboard.get_text().ok()
    } else {
        None
    };

    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("Clipboard write error: {e}"))?;

    // Tiny settle time so the target app sees the new clipboard payload
    thread::sleep(Duration::from_millis(32));

    if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
        if is_ctrl_physically_down() {
            // User is ALREADY holding Ctrl (e.g. Ctrl+Space / Ctrl+S / Ctrl+K):
            // send ONLY 'v' so we never release their physical Ctrl modifier!
            let _ = enigo.key(Key::Unicode('v'), Direction::Click);
        } else {
            let _ = enigo.key(Key::Control, Direction::Press);
            let _ = enigo.key(Key::Unicode('v'), Direction::Click);
            let _ = enigo.key(Key::Control, Direction::Release);
        }
    }

    if let Some(prev) = previous {
        thread::sleep(Duration::from_millis(120));
        let _ = clipboard.set_text(prev);
    }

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
