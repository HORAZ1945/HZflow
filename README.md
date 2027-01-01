<p align="center">
  <img src="assets/hzflow-banner.jpg" alt="HZFlow — Offline Liquid Glass Voice-to-Text Studio for Windows" width="100%" />
</p>

<h1 align="center">HZFlow v2.0</h1>

<p align="center">
  <strong>Fast, private, 100% offline Persian (Farsi) & English Push-to-Talk speech-to-text studio for Windows.</strong><br/>
  Powered by <a href="https://github.com/dkaraush/tinyasr">TinyASR</a> and native GPU <a href="https://github.com/MasterKPG/rust-glass">rust-glass</a> Liquid Glass.
</p>

<p align="center">
  <a href="https://github.com/HORAZ1945/HZflow/releases"><img src="https://img.shields.io/github/v/release/HORAZ1945/HZflow?include_prereleases&style=flat-square&color=ff6b00&label=Release" alt="Latest Release" /></a>
  <a href="https://github.com/HORAZ1945/HZflow/actions"><img src="https://img.shields.io/github/actions/workflow/status/HORAZ1945/HZflow/build.yml?style=flat-square&label=Windows%20Build" alt="Build Status" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-0078D4?style=flat-square" alt="Windows x64" />
  <img src="https://img.shields.io/badge/Privacy-100%25%20Offline-10B981?style=flat-square" alt="100% Offline" />
  <img src="https://img.shields.io/badge/Languages-English%20%26%20%D9%81%D8%A7%D8%B1%D8%B3%DB%8C-A855F7?style=flat-square" alt="English and Persian" />
  <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-4F9CFF?style=flat-square" alt="License GPL-3.0" />
</p>

<p align="center">
  <a href="#download-windows-x64"><strong>Download Installer</strong></a> ·
  <a href="#key-features">Features</a> ·
  <a href="#floating-ear-pill">Floating Pill</a> ·
  <a href="#liquid-glass-themes">Themes</a> ·
  <a href="#global-hotkeys--modes">Hotkeys</a> ·
  <a href="#معرفی-فارسی">فارسی</a>
</p>

---

## Why HZFlow?

Most dictation tools send your voice to the cloud, require monthly subscriptions, or struggle with Persian (Farsi) typing on Windows. **HZFlow** runs completely locally on your CPU using quantized **TinyASR** models, wraps the interface in real GPU-accelerated **Liquid Glass** refraction (`rust-glass`), and types Persian and English directly into any app with zero cloud latency.

- **Zero Cloud, Zero API Keys** — Your audio never leaves your PC.
- **No Clipboard Clobbering** — Uses Win32 `SendInput` (`KEYEVENTF_UNICODE`) to type straight into browsers, editors, chat apps, and games.
- **Lightweight & Portable** — Ships as both a Windows installer (`HZFlow-Setup.exe`) and a standalone portable archive (`HZFlow-Portable.zip`).

---

## Download (Windows x64)

1. Open the **[Releases](https://github.com/HORAZ1945/HZflow/releases)** page.
2. Download either:
   - **`HZFlow-Setup.exe`** — Standard installer with optional Desktop shortcut and Run-on-Startup.
   - **`HZFlow-Portable.zip`** — Extract anywhere and run `HZFlow.exe` (includes `tinyasr.dll` and all offline models).
3. Launch HZFlow, pick your microphone & shortcut, hold **`Ctrl + Space`**, speak, and release.

> **Note:** All required offline models (`en-fa.tzf`, `fa.tzf`, `silero_vad.onnx`, `tinylid.bin`) are pre-bundled inside both downloads.

---

## Key Features

| Feature | Details |
| :--- | :--- |
| **Offline Speech Engine** | `tinyasr.dll` running locally on CPU with Silero VAD speech detection |
| **Auto Language Detection** | Bundled `tinylid.bin` switches automatically between **Persian (`fa`)** and **English (`en`)** |
| **Dual Models** | Switch between `en-fa.tzf` (bilingual) and `fa.tzf` (Persian-only) anytime |
| **Speech DSP Chain** | 80 Hz high-pass, 7.6 kHz low-pass, gentle presence boost, soft AGC & silence trim |
| **Offline Typo Fixer** | Built-in conservative spell correction for English and Persian transcripts |
| **System Tray & Cloak** | Cloaks cleanly to the Windows System Tray so hotkeys and the floating pill stay live |
| **Bilingual UI** | Instant toggle between English and Persian interface languages |

---

## Floating Ear Pill

<p align="center">
  <img src="assets/hzflow-pill.jpg" alt="HZFlow Always-on-Top Liquid Glass Floating Pill" width="90%" />
</p>

A razor-sharp, click-through **Always-on-Top** Win32 layered capsule sits discreetly at the top edge of your screen (Top Center, Top Left, or Top Right) with a real-time oscilloscope waveform and glowing state indicator:

- **Idle** — Subtle frosted glass
- **Listening** — Theme accent glow with live microphone peak waveform
- **Transcribing** — Amber pulse
- **Done / Error** — Crisp green or red feedback flash

---

## Liquid Glass Themes

<p align="center">
  <img src="assets/hzflow-themes.jpg" alt="HZFlow Six Liquid Glass Color Themes" width="90%" />
</p>

Powered by `rust-glass` v0.5.1 with live GPU refraction, adjustable tint, and optional Reduce Motion mode:

- **Orange & Black (Ember Noir)** — Default high-contrast matte obsidian with warm amber glow
- **Obsidian Aura** — Deep midnight blue & violet refraction
- **Neon Pulse** — Electric magenta, purple & cyan
- **Emerald Studio** — Calm studio emerald & teal
- **Warm Amber** — Rich amber, crimson & gold
- **Clean Daylight** — Bright frosted ice light mode

---

## Global Hotkeys & Modes

Choose **Push-to-Talk** (hold while speaking), **Toggle** (tap to start/stop), or **Both** (hold to talk, double-tap to lock):

- `Ctrl + Space` *(default)*
- `Alt + Space`
- `Ctrl + Shift + Space`
- `F8`
- `Right Alt`
- **Custom Shortcut Recorder** — Record your own combo right inside the app (press `Esc` to cancel)

### Text Output Modes
- **Auto-Paste & Restore Clipboard** *(default)* — Types via direct Unicode `SendInput`
- **Auto-Paste** — Direct Unicode typing into the focused cursor
- **Copy Only** — Copies transcripts to clipboard without typing

---

## Tech Stack & Building from Source

- **Language:** Rust (Edition 2024, MSRV 1.90+)
- **UI Framework:** `rust-glass` v0.5.1 (wgpu GPU Liquid Glass)
- **ASR Runtime:** [TinyASR](https://github.com/dkaraush/tinyasr) (`c-api`, compiled as `tinyasr.dll`)
- **Audio Capture:** `cpal` 16 kHz mono capture
- **Windows Integration:** `windows-sys` 0.59 (DWM cloak, `SetWindowDisplayAffinity`, `UpdateLayeredWindow`, `SendInput`, Registry startup)
- **Installer:** Inno Setup 6 (`installer/hzflow.iss`)
- **CI/CD:** GitHub Actions (`.github/workflows/build.yml`) builds `HZFlow-Setup.exe` & `HZFlow-Portable.zip` on Windows runners and automatically publishes GitHub Releases on `v*` tags.

```bash
cargo build --release
```

Place `tinyasr.dll` alongside `HZFlow.exe` and `en-fa.tzf`, `fa.tzf`, `silero_vad.onnx`, and `tinylid.bin` inside a `models/` directory next to the executable.

---

<div dir="rtl" id="معرفی-فارسی">

## معرفی فارسی

**HZFlow** یک ابزار تبدیل گفتار به متن (Speech-to-Text) **کاملاً آفلاین، سریع و رایگان** برای ویندوز ۱۰ و ۱۱ است که از زبان‌های **فارسی و انگلیسی** پشتیبانی می‌کند.

- **۱۰۰٪ آفلاین و خصوصی:** تمام پردازش‌ها روی CPU سیستم خودتان با موتور **TinyASR** انجام می‌شود و هیچ صدایی به اینترنت ارسال نمی‌شود.
- **تشخیص خودکار زبان:** با کمک `tinylid.bin` به‌صورت خودکار بین فارسی و انگلیسی جابه‌جا می‌شود.
- **رابط کاربری Liquid Glass واقعی:** طراحی‌شده با موتور GPU **`rust-glass`** همراه با ۶ تم رنگی، کپسول شناور Always-on-Top و تایپ مستقیم Unicode بدون خراب کردن کلیپ‌بورد.
- **کلیدهای میانبر انعطاف‌پذیر:** پشتیبانی از Push-to-Talk، Toggle و حالت ترکیبی (پیش‌فرض: `Ctrl + Space`).
- **دانلود:** آخرین نسخه **`HZFlow-Setup.exe`** یا **`HZFlow-Portable.zip`** را از بخش **[Releases](https://github.com/HORAZ1945/HZflow/releases)** دریافت کنید.

</div>

---

<p align="center">
  <sub>Licensed under <a href="https://www.gnu.org/licenses/gpl-3.0.html">GPL-3.0-or-later</a> · Word frequency lists by hermitdave/FrequencyWords (CC BY-SA 4.0) · Built with TinyASR & rust-glass</sub>
</p>
