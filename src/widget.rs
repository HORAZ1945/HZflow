use crate::config::WidgetPosition;
use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PillState {
    Idle,
    Listening,
    Transcribing,
    Done,
    Error,
}

#[derive(Debug, Clone)]
pub struct PillSnapshot {
    pub visible: bool,
    pub state: PillState,
    pub position: WidgetPosition,
    pub scale: f32,
    pub opacity: f32,
    pub peaks: [f32; 32],
    pub accent_rgb: [u8; 3],
}

impl Default for PillSnapshot {
    fn default() -> Self {
        Self {
            visible: true,
            state: PillState::Idle,
            position: WidgetPosition::TopCenter,
            scale: 1.0,
            opacity: 0.92,
            peaks: [0.0; 32],
            accent_rgb: [79, 156, 255],
        }
    }
}

/// Renders the crisp HZFlow icon (matte obsidian rounded tile + glowing Hz waveform).
pub fn build_app_icon_rgba(size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let s = size as f32;
    let half = s * 0.5;
    let corner = s * 0.24;

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5 - half;
            let py = y as f32 + 0.5 - half;
            let qx = px.abs() - (half - 1.5 - corner);
            let qy = py.abs() - (half - 1.5 - corner);
            let dist = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - corner;

            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }

            let ny = y as f32 / s;
            let mut r = 10.0 + ny * 10.0;
            let mut g = 14.0 + ny * 14.0;
            let mut b = 26.0 + ny * 26.0;

            // Subtle crisp border rim
            if dist > -1.8 {
                let rim = ((dist + 1.8) / 1.8).clamp(0.0, 1.0) * (1.1 - ny * 0.6).clamp(0.2, 1.0);
                r += 95.0 * rim;
                g += 145.0 * rim;
                b += 255.0 * rim;
            }

            // Sharp central Hz needle waveform
            let nx = x as f32 / s;
            let wave = if (0.18..=0.82).contains(&nx) {
                let t = (nx - 0.5) / 0.32;
                let env = (1.0 - t * t).max(0.0);
                let spike = (t * 9.5).sin().abs() * env * 0.34;
                let d_line = (ny - (0.5 - spike * (if (t * 9.5).sin() >= 0.0 { 1.0 } else { -1.0 }))).abs();
                if d_line < 0.036 {
                    1.0
                } else {
                    ((0.09 - d_line) / 0.09).max(0.0) * 0.35
                }
            } else {
                0.0
            };

            r = r * (1.0 - wave) + 120.0 * wave;
            g = g * (1.0 - wave) + 205.0 * wave;
            b = b * (1.0 - wave) + 255.0 * wave;

            let idx = (y * size + x) * 4;
            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (alpha * 255.0) as u8;
        }
    }
    rgba
}

#[derive(Clone)]
pub struct FloatingPillHandle {
    shared: Arc<Mutex<PillSnapshot>>,
}

impl FloatingPillHandle {
    pub fn spawn(initial: PillSnapshot) -> Self {
        let shared = Arc::new(Mutex::new(initial));
        let worker_shared = Arc::clone(&shared);
        #[cfg(target_os = "windows")]
        std::thread::spawn(move || {
            windows_pill::run_pill_window(worker_shared);
        });
        #[cfg(not(target_os = "windows"))]
        let _ = worker_shared;
        Self { shared }
    }

    pub fn update(&self, snap: PillSnapshot) {
        *self.shared.lock() = snap;
    }
}

/// Renders the floating capsule into premultiplied BGRA pixels for Win32 UpdateLayeredWindow.
/// Design: translucent frosted Liquid Glass capsule, dual specular bevel rim, glowing state dot,
/// and 32 full-height razor-sharp vertical Hz needle spikes.
#[cfg(target_os = "windows")]
fn render_pill_bgra(w: usize, h: usize, snap: &PillSnapshot, phase: f32) -> Vec<u8> {
    let mut bgra = vec![0u8; w * h * 4];
    let wf = w as f32;
    let hf = h as f32;
    let pad = 2.0_f32;
    let half_w = wf * 0.5 - pad;
    let half_h = hf * 0.5 - pad;
    let radius = half_h;
    let cx = wf * 0.5;
    let cy = hf * 0.5;

    let [ar, ag, ab] = match snap.state {
        PillState::Idle => [180, 195, 220],
        PillState::Listening => snap.accent_rgb,
        PillState::Transcribing => [245, 178, 56],
        PillState::Done => [52, 211, 153],
        PillState::Error => [248, 113, 113],
    };

    let base_alpha = snap.opacity.clamp(0.45, 1.0);

    // 1. Capsule body + dual optical specular bevel rim
    for y in 0..h {
        let py = y as f32 + 0.5 - cy;
        let ny = (py + half_h) / (half_h * 2.0).max(1.0);
        for x in 0..w {
            let px = x as f32 + 0.5 - cx;
            let qx = px.abs() - (half_w - radius).max(0.0);
            let qy = py.abs();
            let dist = (qx.max(0.0).powi(2) + qy.powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;

            let coverage = (0.5 - dist).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }

            // Translucent frosted Liquid Glass capsule body with subtle diagonal optical sheen
            let nx = x as f32 / wf.max(1.0);
            let sheen = ((nx * 0.75 + ny * 0.9 - 0.55) * std::f32::consts::PI).cos().max(0.0).powi(4);
            let top_gloss = (1.0 - ny * 1.45).clamp(0.0, 1.0).powi(2);
            let mut r = 12.0 + (1.0 - ny) * 22.0 + sheen * 28.0 + top_gloss * 26.0;
            let mut g = 18.0 + (1.0 - ny) * 28.0 + sheen * 36.0 + top_gloss * 32.0;
            let mut b = 30.0 + (1.0 - ny) * 42.0 + sheen * 48.0 + top_gloss * 42.0;
            let glass_alpha = (base_alpha * 0.76).clamp(0.42, 0.84);
            let mut a = glass_alpha * coverage;

            // Dual optical bevel rim: bright top specular arc + cool cyan/accent bottom bounce
            if dist > -2.4 {
                let rim = ((dist + 2.4) / 2.4).clamp(0.0, 1.0).powi(2);
                let top_arc = (1.18 - ny * 1.05).clamp(0.0, 1.0);
                let bot_arc = ((ny - 0.55) / 0.45).clamp(0.0, 1.0);
                let tint_mix = if snap.state == PillState::Listening || snap.state == PillState::Done {
                    0.55
                } else {
                    0.28
                };
                let rr = 242.0 * (1.0 - tint_mix) + ar as f32 * tint_mix;
                let rg = 248.0 * (1.0 - tint_mix) + ag as f32 * tint_mix;
                let rb = 255.0 * (1.0 - tint_mix) + ab as f32 * tint_mix;
                let rim_alpha = rim * (top_arc * 0.86 + bot_arc * 0.42);
                r = r * (1.0 - rim_alpha) + rr * rim_alpha;
                g = g * (1.0 - rim_alpha) + rg * rim_alpha;
                b = b * (1.0 - rim_alpha) + rb * rim_alpha;
                a = a.max((rim_alpha * 0.92).min(0.98) * coverage);
            }

            let idx = (y * w + x) * 4;
            bgra[idx] = (b.clamp(0.0, 255.0) * a) as u8;
            bgra[idx + 1] = (g.clamp(0.0, 255.0) * a) as u8;
            bgra[idx + 2] = (r.clamp(0.0, 255.0) * a) as u8;
            bgra[idx + 3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }

    let blend_pixel = |buf: &mut [u8], x: i32, y: i32, cr: f32, cg: f32, cb: f32, ca: f32| {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || ca <= 0.0 {
            return;
        }
        let idx = (y as usize * w + x as usize) * 4;
        let inv = 1.0 - ca;
        buf[idx] = (buf[idx] as f32 * inv + cb * ca).clamp(0.0, 255.0) as u8;
        buf[idx + 1] = (buf[idx + 1] as f32 * inv + cg * ca).clamp(0.0, 255.0) as u8;
        buf[idx + 2] = (buf[idx + 2] as f32 * inv + cr * ca).clamp(0.0, 255.0) as u8;
        let out_a = (buf[idx + 3] as f32 / 255.0) * inv + ca;
        buf[idx + 3] = (out_a.clamp(0.0, 1.0) * 255.0) as u8;
    };

    // 2. Left glowing status indicator dot
    let dot_x = pad + half_h * 0.92;
    let dot_y = cy;
    let dot_r = (hf * 0.14).max(3.5);
    let glow_r = dot_r * 2.5;
    let min_x = (dot_x - glow_r).floor() as i32;
    let max_x = (dot_x + glow_r).ceil() as i32;
    let min_y = (dot_y - glow_r).floor() as i32;
    let max_y = (dot_y + glow_r).ceil() as i32;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let d = ((x as f32 + 0.5 - dot_x).powi(2) + (y as f32 + 0.5 - dot_y).powi(2)).sqrt();
            if d < glow_r {
                let glow = (1.0 - d / glow_r).powi(2) * 0.35;
                blend_pixel(&mut bgra, x, y, ar as f32, ag as f32, ab as f32, glow);
            }
            let core = (dot_r + 0.5 - d).clamp(0.0, 1.0);
            if core > 0.0 {
                blend_pixel(&mut bgra, x, y, ar as f32, ag as f32, ab as f32, core);
            }
        }
    }

    // 3. 32 full-height razor-sharp vertical Hz needle spikes
    let wave_left = dot_x + dot_r + hf * 0.30;
    let wave_right = wf - pad - half_h * 0.62;
    let wave_w = (wave_right - wave_left).max(20.0);
    let bars = 32usize;
    let max_bar_h = (hf * 0.62).max(12.0);
    let bar_w = (wave_w / (bars as f32 * 2.1)).clamp(1.2, 2.2);

    for i in 0..bars {
        let t = i as f32 / (bars - 1) as f32;
        let center_env = (1.0 - ((t - 0.5) * 2.0).powi(2)).clamp(0.18, 1.0);
        let raw_amp = match snap.state {
            PillState::Idle => 0.10 + 0.06 * ((t * 9.0 + phase * 1.4).sin().abs()) * center_env,
            PillState::Listening => {
                let p = snap.peaks[i].clamp(0.0, 1.0);
                (0.14 + p * 0.86) * center_env
            }
            PillState::Transcribing => {
                0.22 + 0.52 * ((t * 10.0 - phase * 4.5).sin().abs()) * center_env
            }
            PillState::Done => 0.18 + 0.25 * center_env,
            PillState::Error => 0.16,
        };

        let half_bar = (raw_amp * max_bar_h * 0.5).max(1.5);
        let bx = wave_left + t * wave_w;
        let x0 = (bx - bar_w * 0.5).floor() as i32;
        let x1 = (bx + bar_w * 0.5).ceil() as i32;
        let y0 = (cy - half_bar).floor() as i32;
        let y1 = (cy + half_bar).ceil() as i32;

        let alpha = if snap.state == PillState::Idle { 0.55 } else { 0.96 };
        let cr = if snap.state == PillState::Listening {
            240.0 * 0.45 + ar as f32 * 0.55
        } else {
            ar as f32
        };
        let cg = if snap.state == PillState::Listening {
            246.0 * 0.45 + ag as f32 * 0.55
        } else {
            ag as f32
        };
        let cb = if snap.state == PillState::Listening {
            255.0 * 0.45 + ab as f32 * 0.55
        } else {
            ab as f32
        };

        for y in y0..=y1 {
            let vy = ((y as f32 + 0.5 - cy).abs() - (half_bar - 0.6)).max(0.0);
            let va = (1.0 - vy).clamp(0.0, 1.0);
            for x in x0..=x1 {
                let vx = ((x as f32 + 0.5 - bx).abs() - (bar_w * 0.5 - 0.5)).max(0.0);
                let ha = (1.0 - vx).clamp(0.0, 1.0);
                blend_pixel(&mut bgra, x, y, cr, cg, cb, alpha * va * ha);
            }
        }
    }

    bgra
}

#[cfg(target_os = "windows")]
mod windows_pill {
    use super::{PillSnapshot, render_pill_bgra};
    use crate::config::WidgetPosition;
    use parking_lot::Mutex;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
        ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetSystemMetrics, HWND_TOPMOST,
        MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SM_CXSCREEN, SW_HIDE, SW_SHOWNOACTIVATE,
        SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA,
        UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    pub fn run_pill_window(shared: Arc<Mutex<PillSnapshot>>) {
        unsafe {
            let class_name = to_wide("HZFlowLayeredPill");
            let hinst = GetModuleHandleW(null());

            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let ex_style = WS_EX_LAYERED
                | WS_EX_TOPMOST
                | WS_EX_TRANSPARENT
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW;

            let hwnd = CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP,
                0,
                22,
                220,
                42,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );

            if hwnd.is_null() {
                return;
            }

            let start = Instant::now();
            let mut msg: MSG = std::mem::zeroed();
            let mut was_visible = false;

            loop {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let snap = shared.lock().clone();
                if !snap.visible {
                    if was_visible {
                        ShowWindow(hwnd, SW_HIDE);
                        was_visible = false;
                    }
                    thread::sleep(Duration::from_millis(80));
                    continue;
                }

                let scale = snap.scale.clamp(0.75, 1.5);
                let w = (224.0 * scale).round() as usize;
                let h = (42.0 * scale).round() as usize;
                let screen_w = GetSystemMetrics(SM_CXSCREEN).max(640);
                let x = match snap.position {
                    WidgetPosition::TopCenter => (screen_w - w as i32) / 2,
                    WidgetPosition::TopLeft => 24,
                    WidgetPosition::TopRight => (screen_w - w as i32 - 24).max(0),
                };
                let y = 20;

                let phase = start.elapsed().as_secs_f32();
                let bgra = render_pill_bgra(w, h, &snap, phase);

                let screen_dc = GetDC(null_mut());
                let mem_dc = CreateCompatibleDC(screen_dc);
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w as i32,
                        biHeight: -(h as i32), // top-down DIB
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [std::mem::zeroed()],
                };
                let mut bits: *mut core::ffi::c_void = null_mut();
                let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);

                if !dib.is_null() && !bits.is_null() {
                    std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
                    let old = SelectObject(mem_dc, dib);

                    let dst_pt = POINT { x, y };
                    let size = SIZE {
                        cx: w as i32,
                        cy: h as i32,
                    };
                    let src_pt = POINT { x: 0, y: 0 };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };

                    UpdateLayeredWindow(
                        hwnd,
                        screen_dc,
                        &dst_pt,
                        &size,
                        mem_dc,
                        &src_pt,
                        0,
                        &blend,
                        ULW_ALPHA,
                    );

                    SelectObject(mem_dc, old);
                    DeleteObject(dib);
                }

                DeleteDC(mem_dc);
                ReleaseDC(null_mut(), screen_dc);

                SetWindowPos(hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE);
                if !was_visible {
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    was_visible = true;
                }

                thread::sleep(Duration::from_millis(33));
            }
        }
    }
}
