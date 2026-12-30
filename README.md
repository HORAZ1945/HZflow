# HZFlow

**Offline Persian & English Push-to-Talk Speech-to-Text for Windows** — powered by [TinyASR](https://github.com/dkaraush/tinyasr) (Zipformer2 RNN-T INT4) and Silero VAD.

Built in native **Rust** with zero cloud dependencies, a floating animated ear pill (**Always-on-Top**), **5 curated themes**, full settings dashboard, and a one-click **`HZFlow-Setup.exe`** Windows installer built automatically via **GitHub Actions**.

---

## Features

- **100% Offline & Private** — Runs completely locally on your CPU using Telegram's quantized `TinyASR` engine (`en-fa.tzf` & `fa.tzf`) + `silero_vad.onnx`.
- **Global Push-to-Talk & Toggle** — Hold **`Ctrl + Space`** (configurable) to speak, release to transcribe and auto-paste straight into any active app.
- **Animated Floating Ear Widget (Always-on-Top)** — Sleek borderless capsule at the top of your screen featuring a vector-drawn ear icon:
  - *Idle:* Subtle breathing glow (or auto-hide while not speaking)
  - *Listening:* Live animated pulse rings + real-time audio waveform bars
  - *Processing:* Smooth rotating shimmer arc
  - *Done:* Crisp checkmark flash
- **Complete Settings Studio:**
  - **Dashboard:** Engine status, active model/hotkey badges, live mic meter, test controls, and recent transcription history (one-click Copy & Clear).
  - **Voice & Models:** Switch between `en-fa` (Persian + English) and `fa` (Persian only), choose language (`fa`/`en`), select microphone, adjust mic gain & VAD sensitivity, choose paste mode (Auto-paste / Preserve clipboard / Copy only).
  - **Shortcuts:** `Ctrl + Space`, `Alt + Space`, `Ctrl + Shift + Space`, `F8`, `Right Alt` — Push-to-Talk or Toggle mode.
  - **Themes & Appearance:** 5 handcrafted themes (*Midnight Obsidian*, *Neon Pulse*, *Emerald Studio*, *Warm Amber*, *Clean Daylight*) + floating widget position, opacity, scale, and visibility.
  - **System & About:** Bilingual UI toggle (**فارسی / English**), launch on Windows startup, sound cues, version & license credits.
- **Zero Prerequisites for Users** — Friends simply download and run **`HZFlow-Setup.exe`** (or extract `HZFlow-Portable.zip`). No Python, Rust, or Visual Studio needed.

---

## How to Build `HZFlow-Setup.exe` (Zero Local Downloads!)

You do **not** need to install Rust or Visual Studio Build Tools on your PC. GitHub's free Windows servers compile everything and bundle the models for you:

1. Create a new repository on GitHub (e.g. `hzflow`).
2. Upload all files in this folder to the repository.
3. Open the **Actions** tab on GitHub → select **Build HZFlow Windows Installer** → click **Run workflow**.
4. After a few minutes, download **`HZFlow-Setup.exe`** (or `HZFlow-Portable.zip`) directly from the workflow run's **Artifacts**.
5. To publish an official release for everyone, push a tag like `v1.0.0`:
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
   GitHub Actions automatically creates a **GitHub Release** with `HZFlow-Setup.exe` and `HZFlow-Portable.zip` attached!

---

## Local Development (Optional)

If you have Rust and MSVC Build Tools installed locally:

```powershell
# 1. Build tinyasr native library and place tinyasr.dll beside HZFlow.exe
# 2. Place en-fa.tzf, fa.tzf, and silero_vad.onnx inside ./models/
cargo build --release
```

---

## Credits & License

- **HZFlow** is licensed under **GPL-3.0-or-later**.
- Speech recognition engine: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) (GPL-3.0).
- Models: [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR).
- Voice Activity Detection: Silero VAD (MIT).
