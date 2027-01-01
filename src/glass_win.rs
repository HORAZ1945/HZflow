//! Borderless window, live desktop refraction and cloak-to-tray (Windows).
#[cfg(windows)]
mod imp {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    fn hwnd() -> HWND {
        let title: Vec<u16> = crate::WINDOW_TITLE.encode_utf16().chain([0]).collect();
        unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) }
    }

    /// Removes the system title bar and hides this window from screen capture,
    /// so that capturing the screen returns what is behind it.
    pub fn prepare() {
        let h = hwnd();
        if h.is_null() {
            return;
        }
        unsafe {
            let style = GetWindowLongW(h, GWL_STYLE) as u32;
            if style & WS_CAPTION == WS_CAPTION {
                SetWindowLongW(h, GWL_STYLE, (style & !WS_CAPTION) as i32);
                SetWindowPos(h, null_mut(), 0, 0, 0, 0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
                SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
            }
        }
    }

    /// Half-resolution RGBA picture of the desktop behind the window.
    pub fn capture() -> Option<(u32, u32, Vec<u8>)> {
        let h = hwnd();
        if h.is_null() {
            return None;
        }
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            let mut p = POINT { x: 0, y: 0 };
            if GetClientRect(h, &mut r) == 0 || ClientToScreen(h, &mut p) == 0 {
                return None;
            }
            let (w, ht) = (r.right / 2, r.bottom / 2);
            if w < 1 || ht < 1 {
                return None;
            }
            let screen = GetDC(null_mut());
            let mem = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, w, ht);
            let old = SelectObject(mem, bmp);
            SetStretchBltMode(mem, HALFTONE);
            let ok = StretchBlt(mem, 0, 0, w, ht, screen, p.x, p.y, r.right, r.bottom, SRCCOPY);
            SelectObject(mem, old);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -ht;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut px = vec![0u8; (w * ht * 4) as usize];
            let lines = GetDIBits(mem, bmp, 0, ht as u32, px.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(null_mut(), screen);
            if ok == 0 || lines == 0 {
                return None;
            }
            for c in px.chunks_exact_mut(4) {
                c.swap(0, 2);
                c[3] = 255;
            }
            Some((w as u32, ht as u32, px))
        }
    }

    /// Cloaking keeps the event loop (and the floating pill) running.
    pub fn cloak(on: bool) {
        let h = hwnd();
        let v: i32 = on.into();
        unsafe {
            DwmSetWindowAttribute(h, DWMWA_CLOAK as u32, (&v as *const i32).cast(), 4);
            SetForegroundWindow(if on { GetShellWindow() } else { h });
        }
    }

    pub fn is_foreground() -> bool {
        unsafe { GetForegroundWindow() == hwnd() }
    }

    pub fn toggle_maximize() {
        let h = hwnd();
        unsafe {
            ShowWindow(h, if IsZoomed(h) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
        }
    }

    pub fn drag() {
        unsafe {
            ReleaseCapture();
            PostMessageW(hwnd(), WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn prepare() {}
    pub fn capture() -> Option<(u32, u32, Vec<u8>)> { None }
    pub fn cloak(_: bool) {}
    pub fn is_foreground() -> bool { false }
    pub fn toggle_maximize() {}
    pub fn drag() {}
}

pub use imp::*;
