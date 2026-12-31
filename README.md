<div align="center">

<img src="assets/hzflow.png" alt="HZFlow Logo" width="110" />

# HZFlow — اچ زد فلو

**Free Offline Persian & English Push-to-Talk Speech-to-Text App for Windows**  
**نرم‌افزار رایگان، کاملاً آفلاین و سریع تبدیل گفتار به متن فارسی و انگلیسی برای ویندوز (جایگزین Wispr Flow)**

[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D4?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/HORAZ1945/HZflow/releases)
[![Built With](https://img.shields.io/badge/Built%20With-Rust-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Privacy](https://img.shields.io/badge/100%25-Offline%20%26%20Private-00C896?style=for-the-badge)](#features)
[![Languages](https://img.shields.io/badge/Languages-Persian%20%7C%20English-6366F1?style=for-the-badge)](#ویژگی‌ها)
[![Releases](https://img.shields.io/github/v/release/HORAZ1945/HZflow?style=for-the-badge&color=0EA5E9)](https://github.com/HORAZ1945/HZflow/releases)

<!-- After uploading your generated images to assets/, uncomment the line below: -->
<!-- <img src="assets/banner.png" alt="HZFlow Banner — اچ زد فلو" width="100%" /> -->

</div>

---

## What is HZFlow?

**HZFlow (اچ زد فلو)** is a lightweight, privacy-first **offline speech-to-text (ASR)** desktop application for **Windows**, built natively in **Rust**. It works as a fast, free, local **Wispr Flow alternative** with first-class support for both **Persian (فارسی)** and **English**.

Hold your hotkey, speak naturally, release—and your words are typed directly into any active window with **zero cloud dependency**, **zero subscriptions**, and **zero internet required**.

---

## Features

| Feature | Description |
| :--- | :--- |
| **100% Offline & Private** | All audio processing and speech recognition run locally on your machine. Your voice never leaves your PC. |
| **Persian & English (دوزبانه)** | Accurate local recognition for both **Farsi (فارسی)** and **English**, with proper RTL Persian display support. |
| **Push-to-Talk & Hotkey Modes** | Hold or toggle your preferred global hotkey (`hotkey.rs`) and dictate directly into any app (`injector.rs`). |
| **Floating Glass Widget** | Sleek, unobtrusive floating capsule (`widget.rs`) with live audio feedback that stays out of your way. |
| **System Tray Support** | Minimizes cleanly to the Windows system tray (`tray.rs`) so it's always ready when you need it. |
| **Native Rust Performance** | Fast startup, tiny memory footprint, and smooth audio capture (`audio.rs`) tailored for Windows. |
| **Customizable Themes & i18n** | Dark modern themes (`theme.rs`) and bilingual interface (`i18n.rs`). |

<!-- Optional UI showcase & feature visual (uncomment after uploading to assets/): -->
<!--
<p align="center">
  <img src="assets/showcase.png" alt="HZFlow Floating Widget Showcase" width="49%" />
  <img src="assets/features.png" alt="HZFlow Key Features" width="49%" />
</p>
-->

---

## Download & Installation

Download the latest Windows build from the [**Releases page**](https://github.com/HORAZ1945/HZflow/releases) (or from the latest green workflow run in [**GitHub Actions**](https://github.com/HORAZ1945/HZflow/actions)):

- **`HZFlow-Setup.exe`** — Standard Windows installer (recommended).
- **`HZFlow-Portable.zip`** — No-install portable package; extract and run `HZFlow.exe`.

> **Quick Start:**
> 1. Launch **HZFlow**.
> 2. Pick your microphone and preferred **Push-to-Talk** hotkey.
> 3. Click into any text field (Telegram, Word, Browser, VS Code, etc.), hold your hotkey, speak Persian or English, and release!

---

## Build from Source

Make sure you have [Rust](https://rustup.rs/) installed on Windows:

```bash
git clone https://github.com/HORAZ1945/HZflow.git
cd HZflow
cargo build --release
```

The compiled binary will be available at `target/release/HZFlow.exe` (or check `Cargo.toml` for exact binary name).

---

<div dir="rtl">

## اچ زد فلو (HZFlow) چیست؟

**اچ زد فلو (HZFlow)** یک نرم‌افزار **رایگان، کاملاً آفلاین و فوق‌سریع تبدیل صدا به متن (Speech-to-Text)** برای **ویندوز** است که با زبان **Rust** ساخته شده و به‌عنوان یک جایگزین محلی و آزاد برای **Wispr Flow** طراحی شده است.

کافی است کلید میانبر را نگه دارید، به **فارسی یا انگلیسی** صحبت کنید و رها کنید؛ متن شما بدون نیاز به اینترنت و بدون ارسال صدا به هیچ سروری، مستقیم در هر برنامه‌ای که در حال تایپ هستید درج می‌شود.

### ویژگی‌ها
- **کاملاً آفلاین و امن:** پردازش صدا روی سیستم خودتان انجام می‌شود و هیچ دیتایی به فضای ابری ارسال نمی‌گردد.
- **پشتیبانی از فارسی و انگلیسی:** تشخیص گفتار دقیق برای زبان فارسی و انگلیسی با پشتیبانی از نمایش راست‌به‌چپ (RTL).
- **حالت Push-to-Talk:** تایپ صوتی سریع در تمام برنامه‌های ویندوز (تلگرام، مرورگر، ورد، وی‌اس‌کد و...).
- **ویجت شناور شیشه‌ای:** نمایشگر زیبا و مینیمال وضعیت میکروفون هنگام ضبط صدا.
- **اجرا در پس‌زمینه (System Tray):** همیشه در کنار ساعت ویندوز آماده به‌کار است.
- **سرعت و بهینگی بالا:** نوشته‌شده با Rust برای مصرف بسیار کم رم و پردازنده.

### دانلود و نصب
نسخه‌های آماده ویندوز را از بخش [**Releases**](https://github.com/HORAZ1945/HZflow/releases) یا از آخرین بیلد موفق در [**GitHub Actions**](https://github.com/HORAZ1945/HZflow/actions) دریافت کنید:
- **`HZFlow-Setup.exe`** — فایل نصبی استاندارد ویندوز (پیشنهادی).
- **`HZFlow-Portable.zip`** — نسخه پرتابل بدون نیاز به نصب.

</div>

---

## Keywords / کلیدواژه‌ها

`HZFlow` · `اچ زد فلو` · `اچ‌زد فلو` · `تبدیل گفتار به متن فارسی آفلاین` · `تایپ صوتی ویندوز` · `Persian Speech to Text` · `Farsi Offline ASR` · `Wispr Flow Alternative` · `Push-to-Talk` · `Rust Windows App`

---

## Repository

- **GitHub:** [HORAZ1945/HZflow](https://github.com/HORAZ1945/HZflow)
- **Actions / Builds:** [github.com/HORAZ1945/HZflow/actions](https://github.com/HORAZ1945/HZflow/actions)
- **Releases:** [github.com/HORAZ1945/HZflow/releases](https://github.com/HORAZ1945/HZflow/releases)
