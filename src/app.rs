use crate::audio::{AudioCapture, enhance_speech};
use crate::config::{
    AppConfig, HotkeyMode, HotkeyPreset, ModelChoice, OutputMode, UiLanguage, WidgetPosition,
};
use crate::engine::TinyAsrEngine;
use crate::hotkey::{HotkeyListener, HotkeySignal};
use crate::injector::{copy_to_clipboard, deliver_text, set_launch_on_startup};
use crate::theme::ThemeId;
use crate::tray::{SystemTray, TrayAction};
use crate::widget::{FloatingPillHandle, PillSnapshot, PillState};
use chrono::Local;
use crossbeam_channel::{Receiver, Sender, unbounded};
use rust_glass::prelude::*;

use crate::glass_win;
use crate::spell;

const TITLE_H: f32 = 32.0;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppState {
    Idle,
    Listening,
    Transcribing,
    Done,
    Error,
}

#[derive(Debug, Clone)]
struct HistoryItem {
    timestamp: String,
    text: String,
    lang: String,
}

enum WorkerCommand {
    LoadModel(ModelChoice),
    StreamTranscribe {
        gen_id: u64,
        samples: Vec<f32>,
        lang: String,
        dsp: bool,
    },
    Transcribe {
        gen_id: u64,
        samples: Vec<f32>,
        lang: String,
        dsp: bool,
    },
}

enum WorkerEvent {
    ModelStatus {
        available: bool,
        lid_available: bool,
        message: String,
    },
    StreamChunk {
        gen_id: u64,
        full_text: String,
        detected_lang: String,
    },
    TranscriptionDone {
        gen_id: u64,
        result: Result<(String, String), String>,
    },
}

/// Computes ONLY the newly added words with at most ONE clean leading space.
/// Never emits trailing or duplicate spaces.
fn newly_added_suffix(already: &str, full: &str) -> Option<String> {
    let a_words: Vec<&str> = already.split_whitespace().collect();
    let f_words: Vec<&str> = full.split_whitespace().collect();
    if f_words.is_empty() || f_words.len() <= a_words.len() {
        return None;
    }
    let extra = f_words[a_words.len()..].join(" ");
    if extra.is_empty() {
        return None;
    }
    if a_words.is_empty() {
        Some(extra)
    } else {
        Some(format!(" {extra}"))
    }
}


fn card_or_glass<R>(ui: &mut Ui, liquid_glass: bool, f: impl FnOnce(&mut Ui) -> R) -> R {
    if liquid_glass {
        let mat = ui.ctx.theme.regular;
        ui.glass_panel(mat, f)
    } else {
        ui.card(f)
    }
}

fn spawn_asr_worker(
    initial_model: ModelChoice,
    stream_busy: Arc<AtomicBool>,
) -> (Sender<WorkerCommand>, Receiver<WorkerEvent>) {
    let (cmd_tx, cmd_rx) = unbounded::<WorkerCommand>();
    let (evt_tx, evt_rx) = unbounded::<WorkerEvent>();

    thread::spawn(move || {
        let mut engine = TinyAsrEngine::new();
        let load_initial = engine.load(initial_model);
        let _ = evt_tx.send(match load_initial {
            Ok(()) => WorkerEvent::ModelStatus {
                available: true,
                lid_available: engine.lid_available,
                message: format!("Ready ({})", initial_model.filename()),
            },
            Err(err) => WorkerEvent::ModelStatus {
                available: false,
                lid_available: false,
                message: err,
            },
        });

        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                WorkerCommand::LoadModel(model) => {
                    let res = engine.load(model);
                    let _ = evt_tx.send(match res {
                        Ok(()) => WorkerEvent::ModelStatus {
                            available: true,
                            lid_available: engine.lid_available,
                            message: format!("Ready ({})", model.filename()),
                        },
                        Err(err) => WorkerEvent::ModelStatus {
                            available: false,
                            lid_available: false,
                            message: err,
                        },
                    });
                }
                WorkerCommand::StreamTranscribe {
                    gen_id,
                    samples,
                    lang,
                    dsp,
                } => {
                    let pcm = if dsp { enhance_speech(&samples) } else { samples };
                    if pcm.len() >= 4_000
                        && let Ok(out) = engine.transcribe(&pcm, &lang)
                        && !out.text.trim().is_empty()
                    {
                        let _ = evt_tx.send(WorkerEvent::StreamChunk {
                            gen_id,
                            full_text: out.text,
                            detected_lang: out.detected_lang,
                        });
                    }
                    stream_busy.store(false, Ordering::Release);
                }
                WorkerCommand::Transcribe {
                    gen_id,
                    samples,
                    lang,
                    dsp,
                } => {
                    let pcm = if dsp { enhance_speech(&samples) } else { samples };
                    let res = engine
                        .transcribe(&pcm, &lang)
                        .map(|o| (o.text, o.detected_lang));
                    let _ = evt_tx.send(WorkerEvent::TranscriptionDone { gen_id, result: res });
                }
            }
        }
    });

    (cmd_tx, evt_rx)
}

pub struct HZFlowApp {
    cloaked: bool,
    desktop: Option<ImageId>,
    last_capture: Option<std::time::Instant>,
    config: AppConfig,
    nav_index: usize,
    state: AppState,
    state_until: Option<Instant>,
    processing_since: Option<Instant>,
    session_gen: u64,
    streamed_text: String,
    last_stream_tick: Instant,
    last_tap_at: Option<Instant>,
    toggle_locked: bool,

    audio: AudioCapture,
    hotkey: HotkeyListener,
    tray: SystemTray,
    pill: FloatingPillHandle,

    cmd_tx: Sender<WorkerCommand>,
    evt_rx: Receiver<WorkerEvent>,
    stream_busy: Arc<AtomicBool>,

    engine_available: bool,
    lid_available: bool,
    engine_status: String,
    last_detected_lang: Option<String>,
    last_error: Option<String>,
    history: Vec<HistoryItem>,
    devices: Vec<String>,

    wallpaper_id: Option<ImageId>,
    wallpaper_theme: Option<ThemeId>,
    shortcut_notice: Option<String>,
    custom_hotkey_draft: String,
    recording_hotkey: Option<Instant>,
}

impl HZFlowApp {
    pub fn new() -> Self {
        let config = AppConfig::load();
        let audio = AudioCapture::new(config.mic_gain);
        let hotkey = HotkeyListener::new(config.hotkey, config.custom_hotkey.as_deref());
        let tray = SystemTray::new();
        let stream_busy = Arc::new(AtomicBool::new(false));
        let (cmd_tx, evt_rx) = spawn_asr_worker(config.model, Arc::clone(&stream_busy));
        let devices = AudioCapture::list_input_devices();
        let accent = config.theme.accent();
        let pill = FloatingPillHandle::spawn(PillSnapshot {
            visible: config.widget_always_visible,
            state: PillState::Idle,
            position: config.widget_position,
            scale: config.widget_scale,
            opacity: config.widget_opacity,
            peaks: [0.0; 32],
            accent_rgb: [
                (accent.r * 255.0) as u8,
                (accent.g * 255.0) as u8,
                (accent.b * 255.0) as u8,
            ],
        });
        let custom_hotkey_draft = config.active_hotkey_label();

        Self {
            cloaked: false,
            desktop: None,
            last_capture: None,
            config,
            nav_index: 0,
            state: AppState::Idle,
            state_until: None,
            processing_since: None,
            session_gen: 0,
            streamed_text: String::new(),
            last_stream_tick: Instant::now(),
            last_tap_at: None,
            toggle_locked: false,
            audio,
            hotkey,
            tray,
            pill,
            cmd_tx,
            evt_rx,
            stream_busy,
            engine_available: false,
            lid_available: false,
            engine_status: "Loading TinyASR...".to_string(),
            last_detected_lang: None,
            last_error: None,
            history: Vec::new(),
            devices,
            wallpaper_id: None,
            wallpaper_theme: None,
            shortcut_notice: None,
            custom_hotkey_draft,
            recording_hotkey: None,
        }
    }

    fn ensure_wallpaper(&mut self, ctx: &mut Context) {
        if self.wallpaper_theme == Some(self.config.theme) && self.wallpaper_id.is_some() {
            return;
        }
        let w = 640u32;
        let h = 420u32;
        let rgba = self.config.theme.build_wallpaper_rgba(w, h);
        self.wallpaper_id = Some(ctx.add_image(w, h, rgba));
        self.wallpaper_theme = Some(self.config.theme);
    }

    fn set_cloaked(&mut self, on: bool) {
        self.cloaked = on;
        glass_win::cloak(on);
    }

    /// The live desktop behind the window; the theme wallpaper until the first capture.
    fn draw_backdrop(&mut self, ctx: &mut Context) {
        glass_win::prepare();
        if self.cloaked && glass_win::is_foreground() {
            self.set_cloaked(false); // chosen from the taskbar or Alt+Tab
        }
        let due = self.last_capture.is_none_or(|t| t.elapsed().as_millis() >= 66);
        if !self.cloaked && self.config.liquid_glass && due {
            self.last_capture = Some(std::time::Instant::now());
            if let Some((w, h, px)) = glass_win::capture() {
                if let Some(old) = self.desktop.replace(ctx.add_image(w, h, px)) {
                    ctx.remove_image(old);
                }
            }
        }
        let live = self.desktop.filter(|_| self.config.liquid_glass);
        if let Some(id) = live.or(self.wallpaper_id) {
            let screen = ctx.screen;
            ctx.background().image(screen, 0.0, id, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        }
        ctx.request_repaint();
    }

    /// Close, minimize and maximize buttons plus the drag strip.
    fn draw_title_buttons(&mut self, ctx: &mut Context) {
        let (origin, width) = (ctx.screen.min, ctx.screen.width());
        let colors = [Color::hex(0xFF5F57), Color::hex(0xFEBC2E), Color::hex(0x28C840)];
        let mut hit = None;
        for (i, color) in colors.into_iter().enumerate() {
            let x = origin.x + 18.0 + i as f32 * 24.0;
            let r = rect(x, origin.y + 9.0, 14.0, 14.0);
            ctx.background().fill(r, 7.0, color);
            if ctx.input.pointer.is_some_and(|p| {
                p.x >= r.min.x && p.x <= r.max.x && p.y >= r.min.y && p.y <= r.max.y
            }) {
                hit = Some(i);
            }
        }
        if !ctx.input.pressed {
            return;
        }
        match hit {
            Some(0) | Some(1) => self.set_cloaked(true),
            Some(_) => glass_win::toggle_maximize(),
            None => {
                let p = ctx.input.pointer;
                if p.is_some_and(|p| p.y - origin.y < TITLE_H - 4.0 && p.y - origin.y > 4.0 && p.x - origin.x < width) {
                    glass_win::drag();
                }
            }
        }
    }

    fn apply_theme(&self, ctx: &mut Context) {
        self.config.theme.apply_to(
            &mut ctx.theme,
            self.config.liquid_glass,
            self.config.glass_tint,
            self.config.reduce_motion,
        );
    }

    fn start_listening(&mut self) {
        if self.state == AppState::Listening
            || !self.config.listener_enabled
            || self.recording_hotkey.is_some()
        {
            return;
        }
        self.session_gen = self.session_gen.wrapping_add(1);
        self.streamed_text.clear();
        self.last_error = None;
        self.last_stream_tick = Instant::now();
        self.state_until = None;
        self.processing_since = None;

        match self.audio.start(self.config.mic_device.as_deref()) {
            Ok(()) => {
                self.state = AppState::Listening;
            }
            Err(err) => {
                self.last_error = Some(err);
                self.state = AppState::Error;
                self.state_until = Some(Instant::now() + Duration::from_secs(3));
            }
        }
    }

    fn stop_listening(&mut self) {
        if self.state != AppState::Listening {
            return;
        }
        let samples = self.audio.stop();
        if samples.len() < 4_000 {
            self.state = AppState::Idle;
            self.toggle_locked = false;
            return;
        }
        self.state = AppState::Transcribing;
        self.processing_since = Some(Instant::now());
        self.toggle_locked = false;
        let _ = self.cmd_tx.send(WorkerCommand::Transcribe {
            gen_id: self.session_gen,
            samples,
            lang: self.config.recognition_lang.clone(),
            dsp: self.config.dsp_enabled,
        });
    }

    fn poll_background(&mut self, ctx: &mut Context) {
        // 1. System tray actions
        while let Some(action) = self.tray.poll() {
            match action {
                TrayAction::OpenWindow => self.set_cloaked(false),
                TrayAction::ToggleListener => {
                    self.config.listener_enabled = !self.config.listener_enabled;
                    if !self.config.listener_enabled && self.state == AppState::Listening {
                        let _ = self.audio.stop();
                        self.state = AppState::Idle;
                        self.toggle_locked = false;
                    }
                    self.config.save();
                }
                TrayAction::Quit => {
                    self.config.save();
                    std::process::exit(0);
                }
            }
        }

        // 2. Global hotkey (Hold / Toggle / Both)
        if let Some(sig) = self.hotkey.poll() {
            match (self.config.hotkey_mode, sig) {
                (HotkeyMode::PushToTalk, HotkeySignal::Pressed) => {
                    if self.config.listener_enabled {
                        self.start_listening();
                    }
                }
                (HotkeyMode::PushToTalk, HotkeySignal::Released) => {
                    self.stop_listening();
                }
                (HotkeyMode::Toggle, HotkeySignal::Pressed) => {
                    if self.state == AppState::Listening {
                        self.stop_listening();
                    } else if self.config.listener_enabled {
                        self.toggle_locked = true;
                        self.start_listening();
                    }
                }
                (HotkeyMode::Toggle, HotkeySignal::Released) => {}
                (HotkeyMode::Both, HotkeySignal::Pressed) => {
                    if self.toggle_locked && self.state == AppState::Listening {
                        self.stop_listening();
                    } else if self.config.listener_enabled {
                        let now = Instant::now();
                        if let Some(prev) = self.last_tap_at
                            && now.duration_since(prev) <= Duration::from_millis(360)
                        {
                            self.toggle_locked = true;
                            self.last_tap_at = None;
                        } else {
                            self.last_tap_at = Some(now);
                        }
                        self.start_listening();
                    }
                }
                (HotkeyMode::Both, HotkeySignal::Released) => {
                    if !self.toggle_locked {
                        self.stop_listening();
                    }
                }
            }
        }

        // 4. Watchdog timeout (12s) so Transcribing never gets stuck
        if self.state == AppState::Transcribing
            && let Some(since) = self.processing_since
            && since.elapsed() >= Duration::from_secs(12)
        {
            self.processing_since = None;
            self.last_error = Some("Transcription timed out (12s).".to_string());
            self.state = AppState::Error;
            self.state_until = Some(Instant::now() + Duration::from_secs(3));
        }

        // 5. Reset Done/Error state back to Idle
        if let Some(until) = self.state_until
            && Instant::now() >= until
            && matches!(self.state, AppState::Done | AppState::Error)
        {
            self.state = AppState::Idle;
            self.state_until = None;
        }

        // 6. ASR Worker events
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::ModelStatus {
                    available,
                    lid_available,
                    message,
                } => {
                    self.engine_available = available;
                    self.lid_available = lid_available;
                    self.engine_status = message;
                }
                WorkerEvent::StreamChunk { .. } => {}
                WorkerEvent::TranscriptionDone { gen_id, result } => {
                    self.processing_since = None;
                    match result {
                        Ok((text, detected_lang)) => {
                            if !detected_lang.is_empty() {
                                self.last_detected_lang = Some(detected_lang.to_uppercase());
                            }
                            if gen_id == self.session_gen && !text.trim().is_empty() {
                                let to_paste = text.clone();
                                if !to_paste.trim().is_empty() {
                                    let to_paste = if self.config.spell_fix { spell::fix(&to_paste) } else { to_paste };
                                    let mode = self.config.output_mode;
                                    thread::spawn(move || {
                                        let _ = deliver_text(&to_paste, mode);
                                    });
                                }
                                self.history.insert(
                                    0,
                                    HistoryItem {
                                        timestamp: Local::now().format("%H:%M:%S").to_string(),
                                        text: if self.config.spell_fix { spell::fix(&text) } else { text },
                                        lang: detected_lang.to_uppercase(),
                                    },
                                );
                                if self.history.len() > 25 {
                                    self.history.pop();
                                }
                                self.state = AppState::Done;
                                self.state_until = Some(Instant::now() + Duration::from_secs(2));
                            } else {
                                self.state = AppState::Idle;
                            }
                        }
                        Err(err) => {
                            self.last_error = Some(err);
                            self.state = AppState::Error;
                            self.state_until = Some(Instant::now() + Duration::from_secs(3));
                        }
                    }
                }
            }
        }

        // 7. Push live telemetry to the Win32 layered floating pill
        let mut peaks = [0.0f32; 32];
        if self.state == AppState::Listening {
            let live = self.audio.live_peaks();
            if !live.is_empty() {
                for (i, slot) in peaks.iter_mut().enumerate() {
                    let src = (i * live.len()) / 32;
                    *slot = live[src.min(live.len() - 1)].clamp(-1.0, 1.0);
                }
            } else {
                let lvl = self.audio.live_level();
                peaks.fill(lvl);
            }
        }
        let accent = self.config.theme.accent();
        self.pill.update(PillSnapshot {
            visible: self.config.widget_always_visible || matches!(self.state, AppState::Listening | AppState::Transcribing),
            state: match self.state {
                AppState::Idle => PillState::Idle,
                AppState::Listening => PillState::Listening,
                AppState::Transcribing => PillState::Transcribing,
                AppState::Done => PillState::Done,
                AppState::Error => PillState::Error,
            },
            position: self.config.widget_position,
            scale: self.config.widget_scale,
            opacity: self.config.widget_opacity,
            peaks,
            accent_rgb: [
                (accent.r * 255.0) as u8,
                (accent.g * 255.0) as u8,
                (accent.b * 255.0) as u8,
            ],
        });
    }

    // card_or_glass moved to free function to prevent &self/&mut self borrow conflicts

    fn draw_dashboard(&mut self, ui: &mut Ui) {
        let glass = self.config.liquid_glass;
        let is_fa = self.config.ui_language == UiLanguage::Persian;
        
        ui.heading(if is_fa { "داشبورد" } else { "Dashboard" });
        ui.caption(if is_fa { "دستیار صوتی آفلاین و سریع با شیشه‌ی واقعی GPU" } else { "Offline Persian & English voice studio with real GPU Liquid Glass" });
        ui.space(6.0);

        let hk_label = self.config.active_hotkey_label();
        let state_text = match self.state {
            AppState::Idle => {
                if self.config.listener_enabled {
                    if is_fa {
                        format!("آماده — نگه دارید: {hk_label}")
                    } else {
                        format!("Ready — hold {hk_label}")
                    }
                } else if is_fa {
                    "شنونده متوقف است".to_string()
                } else {
                    "Listener paused".to_string()
                }
            }
            AppState::Listening => {
                if is_fa {
                    "در حال شنیدن...".to_string()
                } else {
                    "Listening...".to_string()
                }
            }
            AppState::Transcribing => {
                if is_fa {
                    "در حال تبدیل صدا به متن...".to_string()
                } else {
                    "Transcribing...".to_string()
                }
            }
            AppState::Done => {
                if is_fa {
                    "تایپ شد".to_string()
                } else {
                    "Typed".to_string()
                }
            }
            AppState::Error => {
                self.last_error.clone().unwrap_or_else(|| "Error".to_string())
            }
        };

        let listening = self.state == AppState::Listening;
        let accent = self.config.theme.accent();
        let mut toggle_record = false;
        let mut toggle_listener = false;

        card_or_glass(ui, glass, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(360.0, |ui| {
                    ui.strong(&state_text);
                    let engine_line = if self.lid_available {
                        format!("{}  •  Auto FA/EN", self.engine_status)
                    } else {
                        self.engine_status.clone()
                    };
                    ui.caption(&engine_line);
                });
                ui.spacer();
                let rec_label = if listening {
                    if is_fa { "توقف" } else { "Stop" }
                } else if is_fa {
                    "ضبط دستی"
                } else {
                    "Record"
                };
                if ui
                    .add(Button::new(rec_label).prominent().tinted(if listening {
                        Color::RED
                    } else {
                        accent
                    }))
                    .clicked()
                {
                    toggle_record = true;
                }
                let p_label = if self.config.listener_enabled {
                    if is_fa { "مکث" } else { "Pause" }
                } else if is_fa {
                    "فعال‌سازی"
                } else {
                    "Resume"
                };
                if ui.button(p_label).clicked() {
                    toggle_listener = true;
                }
            });
        });

        if toggle_record {
            if listening {
                self.stop_listening();
            } else {
                self.start_listening();
            }
        }
        if toggle_listener {
            self.config.listener_enabled = !self.config.listener_enabled;
            self.config.save();
        }

        ui.space(6.0);

        if !self.streamed_text.is_empty() {
            let preview = self.streamed_text.clone();
            card_or_glass(ui, glass, |ui| {
                ui.strong(if is_fa { "متن زنده" } else { "Live Transcript" });
                ui.label(&preview);
            });
            ui.space(6.0);
        }

        let mut clear_history = false;
        let mut copy_item: Option<String> = None;
        let history_clone = self.history.clone();

        card_or_glass(ui, glass, |ui| {
            ui.horizontal(|ui| {
                ui.strong(if is_fa {
                    "تاریخچه اخیر"
                } else {
                    "Recent Transcripts"
                });
                ui.spacer();
                if !history_clone.is_empty()
                    && ui
                        .add(Button::new(if is_fa { "پاک کردن" } else { "Clear" }).small())
                        .clicked()
                {
                    clear_history = true;
                }
            });
            if history_clone.is_empty() {
                ui.caption(if is_fa {
                    "هنوز متنی ضبط نشده. کلید میانبر را نگه دارید و صحبت کنید."
                } else {
                    "No transcripts yet. Hold your shortcut and speak."
                });
            } else {
                for item in history_clone.iter().take(6) {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.vertical(520.0, |ui| {
                            ui.label(&item.text);
                            ui.caption(&format!("{}  •  {}", item.timestamp, item.lang));
                        });
                        ui.spacer();
                        if ui
                            .add(Button::icon_only(Icon::Copy).small())
                            .clicked()
                        {
                            copy_item = Some(item.text.clone());
                        }
                    });
                }
            }
        });

        if clear_history {
            self.history.clear();
        }
        if let Some(t) = copy_item {
            copy_to_clipboard(&t);
        }
    }

    fn draw_voice(&mut self, ui: &mut Ui) {
        let glass = self.config.liquid_glass;
        let is_fa = self.config.ui_language == UiLanguage::Persian;
        ui.heading(if is_fa {
            "صدا و مدل"
        } else {
            "Voice & Engine"
        });
        ui.caption(if is_fa {
            "تنظیمات مدل آفلاین TinyASR، و میکروفون"
        } else {
            "Offline TinyASR model, and microphone settings"
        });
        ui.space(6.0);

        let mut model_changed = false;
        let mut model_idx = match self.config.model {
            ModelChoice::EnFa => 0usize,
            ModelChoice::Fa => 1usize,
        };
        let mut lang_idx = match self.config.recognition_lang.as_str() {
            "fa" => 1usize,
            "en" => 2usize,
            _ => 0usize,
        };
        let mut dsp_enabled = self.config.dsp_enabled;
        let mut mic_gain = self.config.mic_gain;
        let mut out_idx = match self.config.output_mode {
            OutputMode::AutoPastePreserveClipboard => 0usize,
            OutputMode::AutoPaste => 1usize,
            OutputMode::CopyOnly => 2usize,
        };

        card_or_glass(ui, glass, |ui| {
            SettingsRow::new(if is_fa { "مدل گفتار" } else { "Speech Model" })
                .icon(Icon::Layers, Color::BLUE)
                .show(ui, |ui| {
                    let labels = if is_fa {
                        ["فارسی + انگلیسی", "فقط فارسی"]
                    } else {
                        ["FA + EN", "Persian Only"]
                    };
                    if ui.add(Segmented::new(&mut model_idx, &labels).fit()).changed() {
                        model_changed = true;
                    }
                });

            ui.separator();

            SettingsRow::new(if is_fa { "زبان تشخیص" } else { "Language" })
                .icon(Icon::Mic, Color::INDIGO)
                .show(ui, |ui| {
                    let labels = ["Auto", "FA", "EN"];
                    if ui.add(Segmented::new(&mut lang_idx, &labels).fit()).changed() {
                        self.config.recognition_lang = match lang_idx {
                            1 => "fa".to_string(),
                            2 => "en".to_string(),
                            _ => "auto".to_string(),
                        };
                        self.config.save();
                    }
                });

            ui.separator();

            SettingsRow::new(if is_fa { "تصحیح غلط املایی" } else { "Fix Small Typos" })
                .icon(Icon::Keyboard, Color::GREEN)
                .show(ui, |ui| {
                    let mut spell_fix = self.config.spell_fix;
                    if ui.add(Toggle::new(&mut spell_fix)).changed() {
                        self.config.spell_fix = spell_fix;
                        self.config.save();
                    }
                });

            ui.separator();

            SettingsRow::new(if is_fa {
                "بهینه‌سازی خودکار صدا (DSP)"
            } else {
                "Auto Speech Cleanup (DSP)"
            })
            .icon(Icon::Sliders, Color::TEAL)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut dsp_enabled)).changed() {
                    self.config.dsp_enabled = dsp_enabled;
                    self.config.save();
                }
            });

            ui.separator();

            SettingsRow::new(if is_fa {
                "تقویت صدا (Gain)"
            } else {
                "Microphone Gain"
            })
            .icon(Icon::Volume, Color::ORANGE)
            .show(ui, |ui| {
                if ui
                    .add(Slider::new(&mut mic_gain, 0.5..=2.5).width(180.0))
                    .changed()
                {
                    self.config.mic_gain = mic_gain;
                    self.audio.set_gain(mic_gain);
                    self.config.save();
                }
            });

            ui.separator();

            SettingsRow::new(if is_fa { "حالت خروجی" } else { "Output Mode" })
                .icon(Icon::Copy, Color::PURPLE)
                .show(ui, |ui| {
                    let labels = if is_fa {
                        ["پیست + حفظ کلیپ‌بورد", "پیست ساده", "فقط کپی"]
                    } else {
                        ["Paste (Safe)", "Paste", "Copy Only"]
                    };
                    if ui.add(Segmented::new(&mut out_idx, &labels).fit()).changed() {
                        self.config.output_mode = match out_idx {
                            1 => OutputMode::AutoPaste,
                            2 => OutputMode::CopyOnly,
                            _ => OutputMode::AutoPastePreserveClipboard,
                        };
                        self.config.save();
                    }
                });
        });

        if model_changed {
            let next = if model_idx == 1 {
                ModelChoice::Fa
            } else {
                ModelChoice::EnFa
            };
            if next != self.config.model {
                self.config.model = next;
                self.config.save();
                let _ = self.cmd_tx.send(WorkerCommand::LoadModel(next));
            }
        }

        ui.space(6.0);
        let devices = self.devices.clone();
        let active_dev = self.config.mic_device.clone();
        let mut selected_dev: Option<Option<String>> = None;
        card_or_glass(ui, glass, |ui| {
            ui.strong(if is_fa {
                "میکروفون ورودی"
            } else {
                "Input Microphone"
            });
            if ui
                .add(
                    Button::new(if is_fa {
                        "پیش‌فرض سیستم"
                    } else {
                        "System Default"
                    })
                    .selected(active_dev.is_none()),
                )
                .clicked()
            {
                selected_dev = Some(None);
            }
            for dev in devices.iter().take(5) {
                if ui
                    .add(Button::new(dev).selected(active_dev.as_deref() == Some(dev.as_str())))
                    .clicked()
                {
                    selected_dev = Some(Some(dev.clone()));
                }
            }
        });
        if let Some(choice) = selected_dev {
            self.config.mic_device = choice;
            self.config.save();
        }
    }

    fn draw_shortcuts(&mut self, ui: &mut Ui) {
        let glass = self.config.liquid_glass;
        let is_fa = self.config.ui_language == UiLanguage::Persian;
        ui.heading(if is_fa { "میانبرها" } else { "Shortcuts" });
        ui.caption(if is_fa {
            "مشکل رگباری‌شدن Ctrl+Space / Ctrl+S / Ctrl+K در نسخه ۲.۰ کاملاً حل شد."
        } else {
            "Held Ctrl+key repeat leak is fixed at the modifier level in v2.0."
        });
        ui.space(6.0);

        let mut mode_idx = match self.config.hotkey_mode {
            HotkeyMode::PushToTalk => 0usize,
            HotkeyMode::Toggle => 1usize,
            HotkeyMode::Both => 2usize,
        };
        let mut apply_preset: Option<HotkeyPreset> = None;
        let active_label = self.config.active_hotkey_label();

        card_or_glass(ui, glass, |ui| {
            SettingsRow::new(if is_fa { "حالت کلید" } else { "Trigger Mode" })
                .icon(Icon::Keyboard, Color::BLUE)
                .show(ui, |ui| {
                    let labels = if is_fa {
                        ["نگه‌داشتن", "تک‌ضربه", "ترکیبی (Both)"]
                    } else {
                        ["Hold (PTT)", "Toggle", "Both"]
                    };
                    if ui.add(Segmented::new(&mut mode_idx, &labels).fit()).changed() {
                        self.config.hotkey_mode = match mode_idx {
                            0 => HotkeyMode::PushToTalk,
                            1 => HotkeyMode::Toggle,
                            _ => HotkeyMode::Both,
                        };
                        self.config.save();
                    }
                });

            ui.separator();

            ui.strong(if is_fa {
                "کلیدهای آماده"
            } else {
                "Quick Presets"
            });
            ui.horizontal(|ui| {
                for preset in HotkeyPreset::ALL {
                    let active =
                        self.config.custom_hotkey.is_none() && self.config.hotkey == *preset;
                    if ui
                        .add(Button::new(preset.label()).selected(active).small())
                        .clicked()
                    {
                        apply_preset = Some(*preset);
                    }
                }
            });

            let rec = match (self.recording_hotkey.is_some(), is_fa) {
                (true, true) => "کلیدها را بزنید… (Esc: لغو)",
                (true, false) => "Press keys… (Esc cancels)",
                (false, true) => "ضبط میانبر دلخواه",
                (false, false) => "Record custom shortcut",
            };
            if ui.button(rec).clicked() && self.recording_hotkey.is_none() {
                self.recording_hotkey = Some(Instant::now());
            }

            ui.separator();
            ui.caption(&format!(
                "{} {active_label}",
                if is_fa {
                    "میانبر فعال:"
                } else {
                    "Active shortcut:"
                }
            ));
            if let Some(note) = &self.shortcut_notice {
                ui.caption(note);
            }
        });

        if let Some(preset) = apply_preset {
            match self.hotkey.register(preset) {
                Ok(()) => {
                    self.config.hotkey = preset;
                    self.config.custom_hotkey = None;
                    self.custom_hotkey_draft = preset.label().to_string();
                    self.shortcut_notice = Some(format!("Registered {}", preset.label()));
                    self.config.save();
                }
                Err(e) => {
                    self.shortcut_notice = Some(e);
                }
            }
        }
    }

    fn poll_hotkey_recording(&mut self) {
        let Some(since) = self.recording_hotkey else {
            return;
        };
        let combo = crate::hotkey::held_combo();
        if combo.is_none() && since.elapsed() < Duration::from_secs(8) {
            return;
        }
        self.recording_hotkey = None;
        let Some(label) = combo.filter(|c| c != "Esc") else {
            return;
        };
        match self.hotkey.register_label(&label) {
            Ok(()) => {
                self.config.custom_hotkey = Some(label.clone());
                self.custom_hotkey_draft = label.clone();
                self.shortcut_notice = Some(format!("Registered {label}"));
                self.config.save();
            }
            Err(e) => self.shortcut_notice = Some(e),
        }
    }

    fn draw_appearance(&mut self, ui: &mut Ui) {
        let glass = self.config.liquid_glass;
        let is_fa = self.config.ui_language == UiLanguage::Persian;
        ui.heading(if is_fa {
            "ظاهر و ویجت"
        } else {
            "Appearance & Widget"
        });
        ui.caption(if is_fa {
            "موتور واقعی GPU Liquid Glass (rust-glass v0.5.1) با شکست نور حقیقی"
        } else {
            "Real GPU optical Liquid Glass powered by rust-glass v0.5.1"
        });
        ui.space(6.0);

        let mut liquid_glass = self.config.liquid_glass;
        let mut glass_tint = self.config.glass_tint;
        let mut reduce_motion = self.config.reduce_motion;
        let mut widget_on = self.config.widget_always_visible;
        let mut pos_idx = match self.config.widget_position {
            WidgetPosition::TopCenter => 0usize,
            WidgetPosition::TopLeft => 1usize,
            WidgetPosition::TopRight => 2usize,
        };
        let mut widget_scale = self.config.widget_scale;
        let mut widget_opacity = self.config.widget_opacity;
        let mut ui_lang_idx = match self.config.ui_language {
            UiLanguage::English => 0usize,
            UiLanguage::Persian => 1usize,
        };
        let mut picked_theme: Option<ThemeId> = None;

        card_or_glass(ui, glass, |ui| {
            SettingsRow::new(if is_fa {
                "لیکوئید گلس واقعی (توصیه‌شده)"
            } else {
                "Liquid Glass Refraction (Recommended)"
            })
            .icon(Icon::Drop, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut liquid_glass)).changed() {
                    self.config.liquid_glass = liquid_glass;
                    self.config.save();
                }
            });

            ui.separator();

            SettingsRow::new(if is_fa { "تینت شیشه" } else { "Glass Tint" })
                .icon(Icon::Sliders, Color::INDIGO)
                .show(ui, |ui| {
                    if ui
                        .add(Slider::new(&mut glass_tint, 0.08..=0.85).width(180.0))
                        .changed()
                    {
                        self.config.glass_tint = glass_tint;
                        self.config.save();
                    }
                });

            ui.separator();

            SettingsRow::new(if is_fa {
                "کاهش حرکت"
            } else {
                "Reduce Motion"
            })
            .icon(Icon::Eye, Color::TEAL)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut reduce_motion)).changed() {
                    self.config.reduce_motion = reduce_motion;
                    self.config.save();
                }
            });

            ui.separator();

            SettingsRow::new(if is_fa { "زبان برنامه" } else { "App Language" })
                .icon(Icon::Palette, Color::PURPLE)
                .show(ui, |ui| {
                    let labels = ["English", "فارسی"];
                    if ui
                        .add(Segmented::new(&mut ui_lang_idx, &labels).fit())
                        .changed()
                    {
                        self.config.ui_language = if ui_lang_idx == 1 {
                            UiLanguage::Persian
                        } else {
                            UiLanguage::English
                        };
                        self.config.save();
                    }
                });

            ui.separator();

            ui.strong(if is_fa { "تم‌های رنگی" } else { "Color Themes" });
            ui.horizontal(|ui| {
                for t in ThemeId::ALL {
                    let label = if is_fa { t.name_fa() } else { t.name_en() };
                    if ui
                        .add(
                            Button::new(label)
                                .selected(self.config.theme == *t)
                                .small(),
                        )
                        .clicked()
                    {
                        picked_theme = Some(*t);
                    }
                }
            });
        });

        if let Some(t) = picked_theme {
            self.config.theme = t;
            self.config.save();
        }

        ui.space(6.0);

        card_or_glass(ui, glass, |ui| {
            ui.strong(if is_fa {
                "کپسول شناور Always-on-Top (لایه‌ی مجزای ویندوز)"
            } else {
                "Floating Ear Pill (Always-on-Top)"
            });

            SettingsRow::new(if is_fa {
                "نمایش همیشگی کپسول"
            } else {
                "Show Floating Pill"
            })
            .icon(Icon::Window, Color::GREEN)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut widget_on)).changed() {
                    self.config.widget_always_visible = widget_on;
                    self.config.save();
                }
            });

            ui.separator();

            SettingsRow::new(if is_fa { "موقعیت" } else { "Position" })
                .icon(Icon::Layers, Color::BLUE)
                .show(ui, |ui| {
                    let labels = ["Top Center", "Top Left", "Top Right"];
                    if ui.add(Segmented::new(&mut pos_idx, &labels).fit()).changed() {
                        self.config.widget_position = match pos_idx {
                            1 => WidgetPosition::TopLeft,
                            2 => WidgetPosition::TopRight,
                            _ => WidgetPosition::TopCenter,
                        };
                        self.config.save();
                    }
                });

            ui.separator();

            SettingsRow::new(if is_fa { "اندازه" } else { "Scale" })
                .icon(Icon::Sliders, Color::ORANGE)
                .show(ui, |ui| {
                    if ui
                        .add(Slider::new(&mut widget_scale, 0.75..=1.45).width(180.0))
                        .changed()
                    {
                        self.config.widget_scale = widget_scale;
                        self.config.save();
                    }
                });

            ui.separator();

            SettingsRow::new(if is_fa { "شفافیت" } else { "Opacity" })
                .icon(Icon::Drop, Color::TEAL)
                .show(ui, |ui| {
                    if ui
                        .add(Slider::new(&mut widget_opacity, 0.50..=1.0).width(180.0))
                        .changed()
                    {
                        self.config.widget_opacity = widget_opacity;
                        self.config.save();
                    }
                });
        });
    }

    fn draw_system(&mut self, ui: &mut Ui) {
        let glass = self.config.liquid_glass;
        let is_fa = self.config.ui_language == UiLanguage::Persian;
        ui.heading(if is_fa {
            "سیستم و درباره"
        } else {
            "System & About"
        });
        ui.space(6.0);

        let mut startup = self.config.launch_on_startup;
        let mut quit = false;
        let mut reopen_glass_prompt = false;

        card_or_glass(ui, glass, |ui| {
            SettingsRow::new(if is_fa {
                "اجرا همراه با ویندوز"
            } else {
                "Launch on Windows Startup"
            })
            .icon(Icon::Flash, Color::BLUE)
            .show(ui, |ui| {
                if ui.add(Toggle::new(&mut startup)).changed() {
                    self.config.launch_on_startup = startup;
                    set_launch_on_startup(startup);
                    self.config.save();
                }
            });

            ui.separator();

            ui.caption(&format!(
                "HZFlow v2.0.0  •  TinyASR (offline)  •  rust-glass v0.5.1\nModels dir: {}",
                TinyAsrEngine::models_dir().display()
            ));
            ui.caption(if is_fa {
                "نکته: مدل en-fa.tzf در هر جمله یک زبان را تشخیص می‌دهد (محدودیت TinyASR)."
            } else {
                "Note: TinyASR en-fa.tzf decodes one dominant language per utterance."
            });

            ui.separator();

            ui.horizontal(|ui| {
                if ui
                    .button(if is_fa {
                        "نمایش دوباره انتخاب لیکوئید گلس"
                    } else {
                        "Re-open Liquid Glass Prompt"
                    })
                    .clicked()
                {
                    reopen_glass_prompt = true;
                }
                ui.spacer();
                if ui
                    .add(Button::new(if is_fa { "خروج کامل" } else { "Quit HZFlow" }).tinted(Color::RED))
                    .clicked()
                {
                    quit = true;
                }
            });
        });

        if reopen_glass_prompt {
            self.config.glass_prompt_seen = false;
            self.config.save();
        }
        if quit {
            self.config.save();
            std::process::exit(0);
        }
    }
}

impl App for HZFlowApp {
    fn setup(&mut self, ctx: &mut Context) {
        self.apply_theme(ctx);
        self.ensure_wallpaper(ctx);
    }

    fn images_lost(&mut self, ctx: &mut Context) {
        self.desktop = None;
        self.wallpaper_id = None;
        self.wallpaper_theme = None;
        self.ensure_wallpaper(ctx);
    }

    fn close_requested(&mut self, ctx: &mut Context) -> bool {
        // Minimize cleanly to Windows System Tray so hotkey + floating pill stay alive!
        self.set_cloaked(true);
        false
    }

    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        self.poll_hotkey_recording();
        self.poll_background(ctx);
        self.apply_theme(ctx);
        self.ensure_wallpaper(ctx);

        self.draw_backdrop(ctx);
        self.draw_title_buttons(ctx);

        let pad = 18.0;
        let sidebar_w = 216.0;
        let sidebar_rect = rect(
            ctx.screen.min.x + pad,
            ctx.screen.min.y + TITLE_H,
            sidebar_w,
            (ctx.screen.height() - TITLE_H - pad).max(200.0),
        );
        let main_rect = rect(
            sidebar_rect.max.x + 16.0,
            ctx.screen.min.y + TITLE_H,
            (ctx.screen.max.x - pad - (sidebar_rect.max.x + 16.0)).max(320.0),
            (ctx.screen.height() - TITLE_H - pad).max(200.0),
        );

        let is_fa = self.config.ui_language == UiLanguage::Persian;
        let nav_items: [(Icon, &str); 5] = if is_fa {
            [
                (Icon::Home, "داشبورد"),
                (Icon::Mic, "صدا و مدل"),
                (Icon::Keyboard, "میانبرها"),
                (Icon::Palette, "ظاهر و ویجت"),
                (Icon::Gear, "سیستم و درباره"),
            ]
        } else {
            [
                (Icon::Home, "Dashboard"),
                (Icon::Mic, "Voice & Engine"),
                (Icon::Keyboard, "Shortcuts"),
                (Icon::Palette, "Appearance & Widget"),
                (Icon::Gear, "System & About"),
            ]
        };

        // Sidebar as a true rust-glass Panel
        let mut sel = self.nav_index;
        let sidebar_mat = if self.config.liquid_glass {
            ctx.theme.clear
        } else {
            ctx.theme.regular
        };
        let status_dot = match self.state {
            AppState::Listening => self.config.theme.accent(),
            AppState::Transcribing => Color::ORANGE,
            AppState::Done => Color::GREEN,
            AppState::Error => Color::RED,
            AppState::Idle => {
                if self.engine_available {
                    Color::GREEN
                } else {
                    Color::ORANGE
                }
            }
        };
        let hk_badge = self.config.active_hotkey_label();

        Panel::new("hz_sidebar", sidebar_rect)
            .corner(Corner::Radius(32.0))
            .material(sidebar_mat)
            .padding(14.0)
            .show(ctx, |ui| {
                ui.heading("HZFlow");
                ui.caption("v2.0 • rust-glass");
                ui.space(10.0);
                nav_list(ui, &mut sel, &nav_items);
                ui.spacer();
                ui.separator();
                ui.horizontal(|ui| {
                    let dot = ui.allocate_fixed(vec2(10.0, 10.0));
                    ui.painter().fill(dot, Corner::Capsule, status_dot);
                    ui.caption(if self.engine_available {
                        "Offline Ready"
                    } else {
                        "Loading..."
                    });
                });
                ui.caption(&hk_badge);
            });
        self.nav_index = sel;

        // Main content area
        region(ctx, "hz_main", main_rect, |ui| {
            ScrollArea::new()
                .id("hz_scroll")
                .height(main_rect.height())
                .show(ui, |ui| match self.nav_index {
                    0 => self.draw_dashboard(ui),
                    1 => self.draw_voice(ui),
                    2 => self.draw_shortcuts(ui),
                    3 => self.draw_appearance(ui),
                    _ => self.draw_system(ui),
                });
        });

        // Centered first-run Liquid Glass welcome modal (OFF by default on first install)
        let mut prompt_open = !self.config.glass_prompt_seen;
        if prompt_open {
            let mut enable_glass = false;
            let mut keep_matte = false;
            modal(ctx, Id::new("hz_glass_welcome"), &mut prompt_open, 420.0, |ui| {
                ui.heading(if is_fa {
                    "فعال‌سازی لیکوئید گلس واقعی؟"
                } else {
                    "Enable Real Liquid Glass?"
                });
                ui.label(if is_fa {
                    "HZFlow از موتور GPU واقعی rust-glass برای شکست نور و انحنای شیشه‌ای استفاده می‌کند. آیا می‌خواهید روی کل برنامه فعال شود؟ (پیشنهاد می‌شود)"
                } else {
                    "HZFlow uses the native rust-glass GPU refraction engine for true optical glass across panels, buttons, and controls. Enable it now? (Recommended)"
                });
                ui.space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(Button::new(if is_fa {
                            "بله، فعال کن (توصیه‌شده)"
                        } else {
                            "Enable Liquid Glass (Recommended)"
                        }).prominent())
                        .clicked()
                    {
                        enable_glass = true;
                    }
                    if ui
                        .button(if is_fa {
                            "نه، ساده بماند"
                        } else {
                            "Keep Matte"
                        })
                        .clicked()
                    {
                        keep_matte = true;
                    }
                });
            });
            if enable_glass {
                self.config.liquid_glass = true;
                self.config.glass_prompt_seen = true;
                self.config.save();
            } else if keep_matte || !prompt_open {
                self.config.liquid_glass = false;
                self.config.glass_prompt_seen = true;
                self.config.save();
            }
        }

        // Keep hotkey & tray polling responsive without burning CPU
        let next_ms = if self.state == AppState::Listening {
            33
        } else {
            60
        };
        ctx.request_repaint_after(Duration::from_millis(if self.recording_hotkey.is_some() { 16 } else { next_ms }));
    }
}
