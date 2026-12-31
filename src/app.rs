use crate::audio::AudioCapture;
use crate::config::{
    AppConfig, HotkeyMode, HotkeyPreset, ModelChoice, OutputMode, UiLanguage, WidgetPosition,
};
use crate::engine::TinyAsrEngine;
use crate::glass::{draw_liquid_titlebar, paint_glass_overlay, sync_window_glass, TitlebarAction};
use crate::hotkey::{HotkeyListener, HotkeySignal};
use crate::i18n::strings;
use crate::injector::{copy_to_clipboard, deliver_text, set_launch_on_startup};
use crate::rtl::shape_fa;
use crate::theme::{ThemeId, ThemePalette};
use crate::tray::{SystemTray, TrayAction};
use crate::widget::{
    draw_hz_badge, draw_wave_pill, show_floating_ear_widget, AppState, WidgetParams,
};
use chrono::Local;
use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{
    self, vec2, Align2, Color32, FontData, FontDefinitions, FontFamily, Margin, ProgressBar,
    RichText, Rounding, ScrollArea, Stroke, ViewportCommand,
};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Dashboard,
    VoiceModels,
    Shortcuts,
    ThemesWidget,
    SystemAbout,
}

struct HistoryItem {
    timestamp: String,
    model: &'static str,
    lang: String,
    text: String,
}

enum WorkerEvent {
    EngineStatus {
        available: bool,
        lid_available: bool,
        message: String,
    },
    LiveChunk(String),
    TranscriptionDone(Result<(String, String), String>),
}

pub struct HZFlowApp {
    config: AppConfig,
    tab: NavTab,
    state: AppState,
    done_until: Option<Instant>,
    processing_since: Option<Instant>,
    last_live_tick: Option<Instant>,
    live_in_flight: bool,
    live_emitted: String,
    last_hotkey_tap: Option<Instant>,
    toggle_locked: bool,
    audio: AudioCapture,
    available_mics: Vec<String>,
    hotkey: HotkeyListener,
    tray: SystemTray,
    quitting: bool,
    engine_available: bool,
    lid_available: bool,
    engine_status: String,
    last_detected_lang: Option<String>,
    history: Vec<HistoryItem>,
    last_error: Option<String>,
    worker_rx: Receiver<WorkerEvent>,
    worker_tx: Sender<WorkerEvent>,
    engine_shared: Arc<parking_lot::Mutex<TinyAsrEngine>>,
    last_applied_glass: Option<(bool, bool)>,
    prompt_checkbox: bool,
    is_maximized: bool,
}

/// Loads Windows Unicode/Persian fonts as fallback so Persian glyphs never render as boxes.
fn install_system_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        ("win_segoe", "C:\\Windows\\Fonts\\segoeui.ttf"),
        ("win_tahoma", "C:\\Windows\\Fonts\\tahoma.ttf"),
        ("win_arial", "C:\\Windows\\Fonts\\arial.ttf"),
    ];

    let mut loaded_any = false;
    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), FontData::from_owned(bytes));
            if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                list.push(name.to_string());
            }
            if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
                list.push(name.to_string());
            }
            loaded_any = true;
            if name == "win_tahoma" {
                break;
            }
        }
    }

    if loaded_any {
        ctx.set_fonts(fonts);
    }
}

impl HZFlowApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_system_fonts(&cc.egui_ctx);

        let config = AppConfig::load();
        config
            .theme
            .palette()
            .apply(&cc.egui_ctx, config.liquid_glass_enabled);

        let audio = AudioCapture::new(config.mic_gain);
        let available_mics = AudioCapture::list_input_devices();
        let hotkey = HotkeyListener::new(config.hotkey);
        let tray = SystemTray::new();

        let (worker_tx, worker_rx) = unbounded();
        let engine_shared = Arc::new(parking_lot::Mutex::new(TinyAsrEngine::new()));
        let prompt_checkbox = config.liquid_glass_enabled;

        let app = Self {
            config,
            tab: NavTab::Dashboard,
            state: AppState::Idle,
            done_until: None,
            processing_since: None,
            last_live_tick: None,
            live_in_flight: false,
            live_emitted: String::new(),
            last_hotkey_tap: None,
            toggle_locked: false,
            audio,
            available_mics,
            hotkey,
            tray,
            quitting: false,
            engine_available: false,
            lid_available: false,
            engine_status: "Loading offline engine...".to_string(),
            last_detected_lang: None,
            history: Vec::new(),
            last_error: None,
            worker_rx,
            worker_tx,
            engine_shared,
            last_applied_glass: None,
            prompt_checkbox,
            is_maximized: false,
        };

        app.spawn_model_load(app.config.model);
        app
    }

    fn fmt_ui(&self, text: &str) -> String {
        if self.config.ui_language == UiLanguage::Persian {
            shape_fa(text)
        } else {
            text.to_string()
        }
    }

    fn spawn_model_load(&self, model: ModelChoice) {
        let engine = self.engine_shared.clone();
        let tx = self.worker_tx.clone();
        thread::spawn(move || {
            let mut guard = engine.lock();
            match guard.load(model) {
                Ok(()) => {
                    let _ = tx.send(WorkerEvent::EngineStatus {
                        available: true,
                        lid_available: guard.lid_available,
                        message: guard.last_status.clone(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::EngineStatus {
                        available: false,
                        lid_available: false,
                        message: e,
                    });
                }
            }
        });
    }

    fn start_recording(&mut self) {
        if self.state == AppState::Listening || self.state == AppState::Processing {
            return;
        }
        self.audio.set_gain(self.config.mic_gain);
        match self.audio.start(self.config.mic_device.as_deref()) {
            Ok(()) => {
                self.state = AppState::Listening;
                self.processing_since = None;
                self.last_live_tick = Some(Instant::now());
                self.live_in_flight = false;
                self.live_emitted.clear();
                self.last_error = None;
            }
            Err(e) => {
                self.last_error = Some(e);
            }
        }
    }

    fn maybe_spawn_live_chunk(&mut self) {
        if !self.config.live_typing
            || !self.engine_available
            || self.state != AppState::Listening
            || self.live_in_flight
        {
            return;
        }
        let now = Instant::now();
        let should_run = self
            .last_live_tick
            .map(|t| now.duration_since(t) >= Duration::from_millis(520))
            .unwrap_or(true);
        if !should_run {
            return;
        }

        let samples = self.audio.snapshot(self.config.audio_dsp_enabled);
        // Wait until at least ~0.55s of audio is captured
        if samples.len() < 8_800 {
            return;
        }

        self.last_live_tick = Some(now);
        self.live_in_flight = true;

        let engine = self.engine_shared.clone();
        let tx = self.worker_tx.clone();
        let lang = self.config.recognition_lang.clone();

        thread::spawn(move || {
            let res = catch_unwind(AssertUnwindSafe(|| {
                let guard = engine.lock();
                if !guard.available {
                    return String::new();
                }
                guard
                    .transcribe(&samples, &lang)
                    .map(|o| o.text)
                    .unwrap_or_default()
            }))
            .unwrap_or_default();

            let _ = tx.send(WorkerEvent::LiveChunk(res));
        });
    }

    fn stop_and_transcribe(&mut self) {
        if self.state != AppState::Listening {
            return;
        }
        self.toggle_locked = false;
        let samples = self.audio.stop(self.config.audio_dsp_enabled);
        if samples.len() < 4_000 {
            self.state = AppState::Idle;
            self.processing_since = None;
            return;
        }

        self.state = AppState::Processing;
        self.processing_since = Some(Instant::now());

        let engine = self.engine_shared.clone();
        let tx = self.worker_tx.clone();
        let lang = self.config.recognition_lang.clone();
        let output_mode = self.config.output_mode;
        let already_typed = self.live_emitted.clone();
        let live_typing = self.config.live_typing;

        thread::spawn(move || {
            let res = catch_unwind(AssertUnwindSafe(|| {
                let guard = engine.lock();
                if !guard.available {
                    Err("tinyasr.dll / model not loaded yet".to_string())
                } else {
                    guard
                        .transcribe(&samples, &lang)
                        .map(|o| (o.text, o.detected_lang))
                }
            }))
            .unwrap_or_else(|_| Err("Transcription worker panicked safely; please retry.".to_string()));

            if let Ok((ref text, _)) = res {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    if live_typing && !already_typed.is_empty() {
                        if let Some(delta) = trimmed.strip_prefix(already_typed.trim()) {
                            let rem = delta.trim();
                            if !rem.is_empty() {
                                let _ = deliver_text(&format!(" {rem}"), output_mode);
                            }
                        }
                    } else {
                        let _ = deliver_text(trimmed, output_mode);
                    }
                }
            }

            let _ = tx.send(WorkerEvent::TranscriptionDone(res));
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        while let Some(action) = self.tray.poll() {
            match action {
                TrayAction::OpenWindow => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayAction::ToggleListener => {
                    self.config.listener_enabled = !self.config.listener_enabled;
                    self.config.save();
                }
                TrayAction::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        while let Ok(evt) = self.worker_rx.try_recv() {
            match evt {
                WorkerEvent::EngineStatus {
                    available,
                    lid_available,
                    message,
                } => {
                    self.engine_available = available;
                    self.lid_available = lid_available;
                    self.engine_status = message;
                }
                WorkerEvent::LiveChunk(partial) => {
                    self.live_in_flight = false;
                    let trimmed = partial.trim();
                    if self.state == AppState::Listening && !trimmed.is_empty() {
                        if let Some(delta) = trimmed.strip_prefix(self.live_emitted.trim()) {
                            let to_type = delta.trim();
                            if !to_type.is_empty() {
                                let chunk = if self.live_emitted.is_empty() {
                                    to_type.to_string()
                                } else {
                                    format!(" {to_type}")
                                };
                                let _ = deliver_text(&chunk, self.config.output_mode);
                                self.live_emitted = trimmed.to_string();
                            }
                        } else if self.live_emitted.is_empty() {
                            let _ = deliver_text(trimmed, self.config.output_mode);
                            self.live_emitted = trimmed.to_string();
                        }
                    }
                }
                WorkerEvent::TranscriptionDone(res) => {
                    self.processing_since = None;
                    self.live_in_flight = false;
                    self.live_emitted.clear();
                    match res {
                        Ok((text, detected_lang)) => {
                            if !detected_lang.is_empty() {
                                self.last_detected_lang = Some(detected_lang.to_uppercase());
                            }
                            if !text.trim().is_empty() {
                                self.history.insert(
                                    0,
                                    HistoryItem {
                                        timestamp: Local::now().format("%H:%M:%S").to_string(),
                                        model: self.config.model.filename(),
                                        lang: detected_lang.to_uppercase(),
                                        text,
                                    },
                                );
                                if self.history.len() > 40 {
                                    self.history.truncate(40);
                                }
                                self.last_error = None;
                                self.state = AppState::Done;
                                self.done_until = Some(Instant::now() + Duration::from_millis(1200));
                            } else {
                                self.state = AppState::Idle;
                            }
                        }
                        Err(e) => {
                            self.last_error = Some(e);
                            self.state = AppState::Idle;
                        }
                    }
                }
            }
        }

        // 12-second watchdog so spinner can never get stuck
        if let Some(started) = self.processing_since {
            if Instant::now().duration_since(started) > Duration::from_secs(12) {
                self.processing_since = None;
                self.state = AppState::Idle;
                self.last_error = Some("Transcription timed out (12s). Reset to ready.".to_string());
            }
        }

        if let Some(until) = self.done_until {
            if Instant::now() >= until {
                self.done_until = None;
                self.state = AppState::Idle;
            }
        }

        self.maybe_spawn_live_chunk();

        // Global hotkey handling: Push-to-Talk, Toggle, or Both (hold = PTT, double-tap = Toggle)
        if self.config.listener_enabled {
            while let Some(sig) = self.hotkey.poll() {
                match (self.config.hotkey_mode, sig) {
                    (HotkeyMode::PushToTalk, HotkeySignal::Pressed) => self.start_recording(),
                    (HotkeyMode::PushToTalk, HotkeySignal::Released) => self.stop_and_transcribe(),
                    (HotkeyMode::Toggle, HotkeySignal::Pressed) => {
                        if self.state == AppState::Listening {
                            self.stop_and_transcribe();
                        } else {
                            self.start_recording();
                        }
                    }
                    (HotkeyMode::Toggle, HotkeySignal::Released) => {}
                    (HotkeyMode::Both, HotkeySignal::Pressed) => {
                        let now = Instant::now();
                        let is_double = self
                            .last_hotkey_tap
                            .map(|prev| now.duration_since(prev) <= Duration::from_millis(380))
                            .unwrap_or(false);
                        self.last_hotkey_tap = Some(now);

                        if self.state == AppState::Listening && self.toggle_locked {
                            self.toggle_locked = false;
                            self.stop_and_transcribe();
                        } else if is_double {
                            self.toggle_locked = true;
                            if self.state != AppState::Listening {
                                self.start_recording();
                            }
                        } else {
                            self.toggle_locked = false;
                            self.start_recording();
                        }
                    }
                    (HotkeyMode::Both, HotkeySignal::Released) => {
                        if !self.toggle_locked && self.state == AppState::Listening {
                            self.stop_and_transcribe();
                        }
                    }
                }
            }
        }
    }

    fn keycap(ui: &mut egui::Ui, palette: &ThemePalette, glass: bool, label: &str) {
        egui::Frame::none()
            .fill(palette.surface_bg(glass))
            .stroke(Stroke::new(1.0, palette.surface_border(glass)))
            .rounding(Rounding::same(5.0))
            .inner_margin(Margin::symmetric(8.0, 3.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(label)
                        .size(11.5)
                        .color(palette.text)
                        .strong(),
                );
            });
    }

    fn card_frame(palette: &ThemePalette, glass: bool) -> egui::Frame {
        egui::Frame::none()
            .fill(palette.surface_card(glass))
            .stroke(Stroke::new(1.0, palette.surface_border(glass)))
            .rounding(Rounding::same(11.0))
            .inner_margin(Margin::same(16.0))
    }

    fn show_glass_card<R>(
        palette: &ThemePalette,
        glass: bool,
        ui: &mut egui::Ui,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        let resp = Self::card_frame(palette, glass).show(ui, add_contents);
        if glass {
            paint_glass_overlay(
                ui.painter(),
                resp.response.rect,
                Rounding::same(11.0),
                palette.is_dark,
                palette.accent,
            );
        }
        resp.inner
    }

    fn render_first_run_glass_prompt(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        if self.config.liquid_glass_prompt_seen {
            return;
        }

        let is_fa = self.config.ui_language == UiLanguage::Persian;
        let title = if is_fa {
            shape_fa("فعال‌سازی Liquid Glass (پیشنهادی)")
        } else {
            "Enable Liquid Glass? (Recommended)".to_string()
        };
        let desc = if is_fa {
            shape_fa("برای حفظ سرعت و سازگاری روی همه سیستم‌ها، این گزینه در اولین اجرا خاموش است. آیا می‌خواهید ظاهر شیشه‌ای شفاف (روی پنجره اصلی، نوار بالایی – □ × و کپسول) فعال شود؟")
        } else {
            "Liquid Glass starts off on first launch. Turn it on to apply real Windows frosted refraction across the entire app, the borderless top titlebar (– □ ×), and the Dot Scope pill.".to_string()
        };
        let check_lbl = if is_fa {
            shape_fa("روشن کردن Liquid Glass  [Recommended]")
        } else {
            "Turn on Liquid Glass  [Recommended]".to_string()
        };

        // Dim backdrop
        let screen = ctx.screen_rect();
        let bg_layer = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("glass_prompt_backdrop"),
        ));
        bg_layer.rect_filled(screen, Rounding::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 130));

        egui::Window::new("liquid_glass_first_run")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(440.0, 210.0))
            .frame(
                egui::Frame::none()
                    .fill(palette.surface_card(true))
                    .stroke(Stroke::new(1.2, palette.surface_border(true)))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::same(22.0)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("✦  RECOMMENDED")
                            .size(10.5)
                            .strong()
                            .color(palette.accent_glow),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).size(18.0).strong().color(palette.text));
                });
                ui.add_space(10.0);
                ui.label(RichText::new(desc).size(12.5).color(palette.muted));
                ui.add_space(14.0);

                ui.checkbox(&mut self.prompt_checkbox, check_lbl);
                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Not Now").color(palette.muted))
                                .min_size(vec2(110.0, 32.0))
                                .rounding(Rounding::same(8.0)),
                        )
                        .clicked()
                    {
                        self.config.liquid_glass_enabled = false;
                        self.config.liquid_glass_prompt_seen = true;
                        self.config.save();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let apply_lbl = if self.prompt_checkbox {
                            "Apply Liquid Glass"
                        } else {
                            "Continue Standard"
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(apply_lbl)
                                        .strong()
                                        .color(if palette.is_dark { Color32::from_rgb(12, 12, 14) } else { Color32::WHITE }),
                                )
                                .fill(palette.accent)
                                .min_size(vec2(160.0, 32.0))
                                .rounding(Rounding::same(8.0)),
                            )
                            .clicked()
                        {
                            self.config.liquid_glass_enabled = self.prompt_checkbox;
                            self.config.liquid_glass_prompt_seen = true;
                            self.config.save();
                        }
                    });
                });
            });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, glass: bool) {
        let t = strings(self.config.ui_language);

        ui.vertical(|ui| {
            ui.add_space(14.0);

            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, Rounding::same(9.0), palette.card_hover);
                ui.painter().rect_stroke(
                    rect,
                    Rounding::same(9.0),
                    Stroke::new(1.0, palette.surface_border(glass)),
                );
                draw_hz_badge(ui.painter(), rect.center(), 9.0, palette.text, 1.0);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("HZFlow").size(16.5).strong().color(palette.text));
                    ui.label(
                        RichText::new("G2 Liquid Glass v1.2")
                            .size(10.0)
                            .color(palette.muted),
                    );
                });
            });

            ui.add_space(18.0);

            let items = [
                (NavTab::Dashboard, self.fmt_ui(t.nav_dashboard)),
                (NavTab::VoiceModels, self.fmt_ui(t.nav_voice)),
                (NavTab::Shortcuts, self.fmt_ui(t.nav_shortcuts)),
                (NavTab::ThemesWidget, self.fmt_ui(t.nav_themes)),
                (NavTab::SystemAbout, self.fmt_ui(t.nav_system)),
            ];

            for (tab, label) in items {
                let selected = self.tab == tab;
                let fill = if selected {
                    if glass {
                        Color32::from_rgba_unmultiplied(255, 255, 255, if palette.is_dark { 30 } else { 150 })
                    } else {
                        palette.card_hover
                    }
                } else {
                    Color32::TRANSPARENT
                };
                let fg = if selected { palette.text } else { palette.muted };
                let btn = egui::Button::new(RichText::new(label).size(13.0).color(fg))
                    .fill(fill)
                    .stroke(if selected {
                        Stroke::new(1.0, palette.surface_border(glass))
                    } else {
                        Stroke::NONE
                    })
                    .rounding(Rounding::same(8.0))
                    .min_size(vec2(ui.available_width() - 16.0, 34.0));

                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    if ui.add(btn).clicked() {
                        self.tab = tab;
                    }
                });
                ui.add_space(3.0);
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    let (dot_color, dot_text) = if self.engine_available {
                        (palette.success, "Offline Ready")
                    } else {
                        (palette.warning, "Engine Pending")
                    };
                    egui::Frame::none()
                        .fill(palette.surface_card(glass))
                        .stroke(Stroke::new(1.0, palette.surface_border(glass)))
                        .rounding(Rounding::same(99.0))
                        .inner_margin(Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                                ui.painter().circle_filled(r.center(), 3.8, dot_color);
                                ui.label(RichText::new(dot_text).size(11.0).color(palette.text));
                            });
                        });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    if let Some(ref lang) = self.last_detected_lang {
                        ui.label(
                            RichText::new(format!("Last detected: {lang}"))
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                });
            });
        });
    }

    fn render_dashboard(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, glass: bool) {
        let t = strings(self.config.ui_language);

        ui.label(
            RichText::new(self.fmt_ui(t.nav_dashboard))
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        let status_color = match self.state {
            AppState::Idle => {
                if !self.config.listener_enabled {
                    palette.muted
                } else if self.engine_available {
                    palette.success
                } else {
                    palette.warning
                }
            }
            AppState::Listening => palette.text,
            AppState::Processing => palette.warning,
            AppState::Done => palette.success,
        };
        let status_title = match self.state {
            AppState::Idle => {
                if !self.config.listener_enabled {
                    self.fmt_ui(t.status_paused)
                } else if self.engine_available {
                    "Enabled".to_string()
                } else {
                    self.fmt_ui(t.status_demo)
                }
            }
            AppState::Listening => self.fmt_ui(t.status_listening),
            AppState::Processing => self.fmt_ui(t.status_processing),
            AppState::Done => "Done".to_string(),
        };
        let rec_lbl = if self.state == AppState::Listening {
            self.fmt_ui(t.btn_stop_test)
        } else {
            self.fmt_ui(t.btn_start_test)
        };
        let mut toggle_listener = false;
        let mut toggle_rec = false;

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 4.5, status_color);

                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(status_title)
                            .size(14.5)
                            .strong()
                            .color(palette.text),
                    );
                    let subtitle = format!(
                        "{} · {} · Live Typing: {}",
                        self.config.hotkey.label(),
                        if glass { "Liquid Glass ON" } else { "Standard UI" },
                        if self.config.live_typing { "ON" } else { "OFF" }
                    );
                    ui.label(RichText::new(subtitle).size(11.5).color(palette.muted));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let lbl = if self.config.listener_enabled { "Disable" } else { "Enable" };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(lbl).size(12.0).color(palette.text))
                                .fill(palette.card_hover)
                                .stroke(Stroke::new(1.0, palette.surface_border(glass)))
                                .rounding(Rounding::same(7.0)),
                        )
                        .clicked()
                    {
                        toggle_listener = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new(rec_lbl).size(12.0))
                                .fill(if self.state == AppState::Listening {
                                    palette.danger
                                } else {
                                    palette.card_hover
                                })
                                .stroke(Stroke::new(1.0, palette.surface_border(glass)))
                                .rounding(Rounding::same(7.0)),
                        )
                        .clicked()
                    {
                        toggle_rec = true;
                    }
                });
            });
        });

        if toggle_listener {
            self.config.listener_enabled = !self.config.listener_enabled;
            self.config.save();
        }
        if toggle_rec {
            if self.state == AppState::Listening {
                self.stop_and_transcribe();
            } else {
                self.start_recording();
            }
        }

        ui.add_space(10.0);

        let lbl_hotkey = self.fmt_ui(t.lbl_hotkey);
        let lbl_model = self.fmt_ui(t.lbl_model);
        let lbl_mic_level = self.fmt_ui(t.lbl_mic_level);
        let hk_label = self.config.hotkey.label();
        let model_name = self.config.model.filename();
        let lang_badge = match self.config.recognition_lang.as_str() {
            "auto" => {
                if self.lid_available {
                    "Auto (FA / EN · TinyLID)"
                } else {
                    "Auto (FA / EN)"
                }
            }
            "en" => "English",
            _ => "Persian",
        };
        let lvl = self.audio.live_level();
        let listening = self.state == AppState::Listening;

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(lbl_hotkey).size(12.5).color(palette.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for part in hk_label.split('+').rev() {
                        Self::keycap(ui, palette, glass, part.trim());
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(lbl_model).size(12.5).color(palette.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{model_name}  ·  {lang_badge}"))
                            .size(12.5)
                            .color(palette.text),
                    );
                });
            });
            ui.add_space(10.0);
            ui.label(RichText::new(lbl_mic_level).size(11.5).color(palette.muted));
            ui.add_space(4.0);
            ui.add(
                ProgressBar::new(lvl)
                    .fill(if listening { Color32::WHITE } else { palette.border })
                    .animate(listening)
                    .desired_height(6.0),
            );
        });

        if let Some(err) = self.last_error.clone() {
            ui.add_space(8.0);
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 28))
                .stroke(Stroke::new(1.0, palette.danger))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(err).size(12.0).color(palette.danger));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Dismiss").clicked() {
                                self.last_error = None;
                            }
                        });
                    });
                });
        }

        ui.add_space(14.0);
        let lbl_history = self.fmt_ui(t.lbl_history);
        let btn_clear = self.fmt_ui(t.btn_clear);
        let empty_hist = self.fmt_ui(t.lbl_empty_history);
        let btn_copy = self.fmt_ui(t.btn_copy);

        ui.horizontal(|ui| {
            ui.label(RichText::new(lbl_history).size(14.5).strong().color(palette.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.history.is_empty() && ui.button(btn_clear).clicked() {
                    self.history.clear();
                }
            });
        });
        ui.add_space(6.0);

        ScrollArea::vertical().show(ui, |ui| {
            if self.history.is_empty() {
                Self::show_glass_card(palette, glass, ui, |ui| {
                    ui.label(RichText::new(empty_hist).size(12.5).color(palette.muted));
                });
            } else {
                for item in &self.history {
                    let shaped = shape_fa(&item.text);
                    Self::show_glass_card(palette, glass, ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {}",
                                    item.timestamp, item.model, item.lang
                                ))
                                .size(11.0)
                                .color(palette.muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button(&btn_copy).clicked() {
                                    copy_to_clipboard(&item.text);
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(shaped).size(13.5).color(palette.text));
                    });
                    ui.add_space(6.0);
                }
            }
        });
    }

    fn render_voice_models(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, glass: bool) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(self.fmt_ui(t.nav_voice))
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        let sec_model = self.fmt_ui(t.sec_model);
        let lbl_rec_lang = self.fmt_ui(t.lbl_rec_lang);
        let mut model_changed = false;
        let mut config_changed = false;
        let fa_ui = self.config.ui_language == UiLanguage::Persian;

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_model).size(14.5).strong().color(palette.text));
            ui.add_space(8.0);
            for model in [ModelChoice::EnFa, ModelChoice::Fa] {
                let lbl = if fa_ui {
                    shape_fa(model.label_fa())
                } else {
                    model.label_en().to_string()
                };
                if ui.radio_value(&mut self.config.model, model, lbl).changed() {
                    model_changed = true;
                }
            }

            ui.add_space(10.0);
            ui.label(RichText::new(lbl_rec_lang).size(12.5).color(palette.muted));
            ui.horizontal(|ui| {
                config_changed |= ui
                    .selectable_value(
                        &mut self.config.recognition_lang,
                        "auto".to_string(),
                        "Auto-Detect (FA / EN)",
                    )
                    .changed();
                config_changed |= ui
                    .selectable_value(
                        &mut self.config.recognition_lang,
                        "fa".to_string(),
                        "Persian (fa)",
                    )
                    .changed();
                config_changed |= ui
                    .selectable_value(
                        &mut self.config.recognition_lang,
                        "en".to_string(),
                        "English (en)",
                    )
                    .changed();
            });
            ui.add_space(8.0);
            config_changed |= ui
                .checkbox(
                    &mut self.config.live_typing,
                    "Live Typing (stream recognized words while holding hotkey)",
                )
                .changed();
            config_changed |= ui
                .checkbox(
                    &mut self.config.audio_dsp_enabled,
                    "Audio Clarity Filter (80 Hz high-pass + presence boost + auto gain)",
                )
                .changed();
        });

        if model_changed {
            self.config.save();
            self.spawn_model_load(self.config.model);
        }

        ui.add_space(10.0);

        let sec_mic = self.fmt_ui(t.sec_mic);
        let lbl_default_mic = self.fmt_ui(t.lbl_default_mic);
        let lbl_mic_gain = self.fmt_ui(t.lbl_mic_gain);
        let lbl_vad = self.fmt_ui(t.lbl_vad);
        let mut gain_changed = false;

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_mic).size(14.5).strong().color(palette.text));
            ui.add_space(8.0);
            let selected_label = self
                .config
                .mic_device
                .clone()
                .unwrap_or_else(|| lbl_default_mic.clone());
            egui::ComboBox::from_id_salt("mic_selector")
                .selected_text(selected_label)
                .width(340.0)
                .show_ui(ui, |ui| {
                    config_changed |= ui
                        .selectable_value(&mut self.config.mic_device, None, lbl_default_mic)
                        .changed();
                    for mic in &self.available_mics {
                        config_changed |= ui
                            .selectable_value(
                                &mut self.config.mic_device,
                                Some(mic.clone()),
                                mic.as_str(),
                            )
                            .changed();
                    }
                });
            ui.add_space(8.0);
            if ui
                .add(egui::Slider::new(&mut self.config.mic_gain, 0.3..=3.0).text(lbl_mic_gain))
                .changed()
            {
                gain_changed = true;
                config_changed = true;
            }
            config_changed |= ui
                .add(egui::Slider::new(&mut self.config.vad_threshold, 0.1..=0.9).text(lbl_vad))
                .changed();
        });

        if gain_changed {
            self.audio.set_gain(self.config.mic_gain);
        }

        ui.add_space(10.0);

        let sec_output = self.fmt_ui(t.sec_output);
        let out_preserve = self.fmt_ui(t.out_paste_preserve);
        let out_paste = self.fmt_ui(t.out_paste);
        let out_copy = self.fmt_ui(t.out_copy);

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_output).size(14.5).strong().color(palette.text));
            ui.add_space(6.0);
            config_changed |= ui
                .radio_value(
                    &mut self.config.output_mode,
                    OutputMode::AutoPastePreserveClipboard,
                    out_preserve,
                )
                .changed();
            config_changed |= ui
                .radio_value(&mut self.config.output_mode, OutputMode::AutoPaste, out_paste)
                .changed();
            config_changed |= ui
                .radio_value(&mut self.config.output_mode, OutputMode::CopyOnly, out_copy)
                .changed();
        });

        if config_changed {
            self.config.save();
        }
    }

    fn render_shortcuts(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, glass: bool) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(self.fmt_ui(t.nav_shortcuts))
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        let sec_hotkey = self.fmt_ui(t.sec_hotkey);
        let mode_ptt = self.fmt_ui(t.mode_ptt);
        let mode_toggle = self.fmt_ui(t.mode_toggle);
        let mut reg_preset = None;
        let mut mode_changed = false;

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_hotkey).size(14.5).strong().color(palette.text));
            ui.add_space(8.0);
            for preset in HotkeyPreset::ALL {
                if ui
                    .radio_value(&mut self.config.hotkey, *preset, preset.label())
                    .changed()
                {
                    reg_preset = Some(*preset);
                }
            }
            ui.add_space(12.0);
            mode_changed |= ui
                .radio_value(
                    &mut self.config.hotkey_mode,
                    HotkeyMode::Both,
                    "Both (hold = Push-to-Talk, double-tap = Toggle)  [Recommended]",
                )
                .changed();
            mode_changed |= ui
                .radio_value(&mut self.config.hotkey_mode, HotkeyMode::PushToTalk, mode_ptt)
                .changed();
            mode_changed |= ui
                .radio_value(&mut self.config.hotkey_mode, HotkeyMode::Toggle, mode_toggle)
                .changed();
        });

        if let Some(p) = reg_preset {
            if let Err(e) = self.hotkey.register(p) {
                self.last_error = Some(e);
            }
            self.config.save();
        }
        if mode_changed {
            self.config.save();
        }
    }

    fn render_themes_widget(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        glass: bool,
        time: f64,
    ) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(self.fmt_ui(t.nav_themes))
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        let mut save = false;
        let fa_ui = self.config.ui_language == UiLanguage::Persian;

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Liquid Glass  ·  Real Windows Refraction")
                        .size(14.5)
                        .strong()
                        .color(palette.text),
                );
                ui.label(
                    RichText::new("RECOMMENDED")
                        .size(10.0)
                        .strong()
                        .color(palette.accent_glow),
                );
            });
            ui.add_space(6.0);
            save |= ui
                .checkbox(
                    &mut self.config.liquid_glass_enabled,
                    "Apply Liquid Glass across window, borderless titlebar (– □ ×), and Dot Scope pill",
                )
                .changed();
        });

        ui.add_space(10.0);

        let sec_themes = self.fmt_ui(t.sec_themes);
        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_themes).size(14.5).strong().color(palette.text));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for theme_id in ThemeId::ALL {
                    let tp = theme_id.palette();
                    let label = if fa_ui {
                        shape_fa(theme_id.name_fa())
                    } else {
                        theme_id.name_en().to_string()
                    };
                    let selected = self.config.theme == *theme_id;
                    let frame = egui::Frame::none()
                        .fill(tp.surface_card(glass))
                        .stroke(Stroke::new(
                            if selected { 2.0 } else { 1.0 },
                            if selected { tp.accent } else { tp.surface_border(glass) },
                        ))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(12.0, 9.0));
                    let resp = frame
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
                                ui.painter().circle_filled(r.center(), 5.5, tp.accent);
                                ui.label(RichText::new(label).size(12.5).color(tp.text));
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        self.config.theme = *theme_id;
                        save = true;
                    }
                }
            });
        });

        ui.add_space(10.0);

        let sec_widget = self.fmt_ui(t.sec_widget);
        let widget_always = self.fmt_ui(t.widget_always);
        let widget_pos = self.fmt_ui(t.widget_pos);
        let pos_center = self.fmt_ui(t.pos_center);
        let pos_left = self.fmt_ui(t.pos_left);
        let pos_right = self.fmt_ui(t.pos_right);
        let widget_scale = self.fmt_ui(t.widget_scale);
        let widget_opacity = self.fmt_ui(t.widget_opacity);
        let hk_label = self.config.hotkey.label();

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_widget).size(14.5).strong().color(palette.text));
            ui.add_space(8.0);
            save |= ui
                .checkbox(&mut self.config.widget_always_visible, widget_always)
                .changed();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(widget_pos);
                save |= ui
                    .selectable_value(
                        &mut self.config.widget_position,
                        WidgetPosition::TopCenter,
                        pos_center,
                    )
                    .changed();
                save |= ui
                    .selectable_value(
                        &mut self.config.widget_position,
                        WidgetPosition::TopLeft,
                        pos_left,
                    )
                    .changed();
                save |= ui
                    .selectable_value(
                        &mut self.config.widget_position,
                        WidgetPosition::TopRight,
                        pos_right,
                    )
                    .changed();
            });
            ui.add_space(6.0);
            save |= ui
                .add(
                    egui::Slider::new(&mut self.config.widget_scale, 0.75..=1.5)
                        .text(widget_scale),
                )
                .changed();
            save |= ui
                .add(
                    egui::Slider::new(&mut self.config.widget_opacity, 0.55..=1.0)
                        .text(widget_opacity),
                )
                .changed();

            ui.add_space(12.0);
            ui.label(
                RichText::new("Live Dot Scope Liquid Glass Preview")
                    .size(11.5)
                    .color(palette.muted),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (st, lvl) in [
                    (AppState::Idle, 0.0),
                    (AppState::Listening, 0.85),
                    (AppState::Processing, 0.0),
                    (AppState::Done, 0.0),
                ] {
                    let w = if st == AppState::Listening { 196.0 } else { 158.0 };
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 40.0), egui::Sense::hover());
                    let wp = WidgetParams {
                        state: st,
                        audio_level: lvl,
                        time,
                        position: self.config.widget_position,
                        scale: 0.9,
                        opacity: self.config.widget_opacity,
                        always_visible: true,
                        hotkey_label: hk_label,
                        glass_enabled: glass,
                    };
                    draw_wave_pill(ui.painter(), rect, palette, &wp, 0.9);
                }
            });
        });

        if save {
            self.config.save();
        }
    }

    fn render_system_about(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, glass: bool) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(self.fmt_ui(t.nav_system))
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        let sec_general = self.fmt_ui(t.sec_general);
        let lbl_ui_lang = self.fmt_ui(t.lbl_ui_lang);
        let lbl_sound_cues = self.fmt_ui(t.lbl_sound_cues);
        let lbl_startup = self.fmt_ui(t.lbl_startup);
        let lbl_saved = self.fmt_ui(t.lbl_saved);
        let mut save = false;
        let mut startup_changed = false;

        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_general).size(14.5).strong().color(palette.text));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(lbl_ui_lang);
                save |= ui
                    .selectable_value(&mut self.config.ui_language, UiLanguage::English, "English")
                    .changed();
                save |= ui
                    .selectable_value(
                        &mut self.config.ui_language,
                        UiLanguage::Persian,
                        shape_fa("فارسی"),
                    )
                    .changed();
            });
            ui.add_space(6.0);
            save |= ui
                .checkbox(&mut self.config.sound_cues, lbl_sound_cues)
                .changed();
            if ui
                .checkbox(&mut self.config.launch_on_startup, lbl_startup)
                .changed()
            {
                startup_changed = true;
                save = true;
            }
            ui.add_space(6.0);
            if ui.button("Re-show Liquid Glass Welcome Prompt").clicked() {
                self.prompt_checkbox = self.config.liquid_glass_enabled;
                self.config.liquid_glass_prompt_seen = false;
                save = true;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(lbl_saved).size(11.5).color(palette.success));
        });

        if startup_changed {
            set_launch_on_startup(self.config.launch_on_startup);
        }
        if save {
            self.config.save();
        }

        ui.add_space(10.0);
        let sec_about = self.fmt_ui(t.sec_about);
        Self::show_glass_card(palette, glass, ui, |ui| {
            ui.label(RichText::new(sec_about).size(14.5).strong().color(palette.text));
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "HZFlow v1.2.0 (G2 Liquid Glass Edition) — Offline Windows speech-to-text powered by TinyASR + TinyLID.",
                )
                .size(12.5)
                .color(palette.muted),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("Models folder: {}", TinyAsrEngine::models_dir().display()))
                    .size(11.5)
                    .color(palette.muted),
            );
            ui.add_space(10.0);
            if ui
                .button(RichText::new("Quit HZFlow Completely").color(palette.danger))
                .clicked()
            {
                self.quitting = true;
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
        });
    }
}

impl eframe::App for HZFlowApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Transparent clear so Windows Acrylic/Blur shows straight through the entire frame
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        self.poll_background(ctx);

        let palette = self.config.theme.palette();
        let glass = self.config.liquid_glass_enabled;
        palette.apply(ctx, glass);

        let desired_glass = (glass, palette.is_dark);
        if self.last_applied_glass != Some(desired_glass) {
            sync_window_glass(frame, glass, palette.is_dark);
            self.last_applied_glass = Some(desired_glass);
        }

        let time = ctx.input(|i| i.time);
        let live_level = self.audio.live_level();

        if self.state == AppState::Listening {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if matches!(self.state, AppState::Processing | AppState::Done)
            || self.config.widget_always_visible
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        let widget_params = WidgetParams {
            state: self.state,
            audio_level: live_level,
            time,
            position: self.config.widget_position,
            scale: self.config.widget_scale,
            opacity: self.config.widget_opacity,
            always_visible: self.config.widget_always_visible,
            hotkey_label: self.config.hotkey.label(),
            glass_enabled: glass,
        };
        show_floating_ear_widget(ctx, &palette, &widget_params);

        // Unified borderless Liquid Glass titlebar (– □ ×)
        egui::TopBottomPanel::top("hzflow_liquid_titlebar")
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
            .show_separator_line(false)
            .show(ctx, |ui| {
                match draw_liquid_titlebar(
                    ctx,
                    ui,
                    palette.is_dark,
                    glass,
                    palette.text,
                    palette.muted,
                    palette.accent,
                ) {
                    TitlebarAction::Minimize => {
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                    }
                    TitlebarAction::ToggleMaximize => {
                        self.is_maximized = !self.is_maximized;
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                    }
                    TitlebarAction::CloseToTray => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    }
                    TitlebarAction::None => {}
                }
            });

        // Translucent Glass Sidebar
        egui::SidePanel::left("hzflow_sidebar")
            .exact_width(214.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(palette.surface_sidebar(glass)))
            .show(ctx, |ui| {
                self.render_sidebar(ui, &palette, glass);
            });

        // Main content panel
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.surface_bg(glass))
                    .inner_margin(Margin::same(22.0)),
            )
            .show(ctx, |ui| match self.tab {
                NavTab::Dashboard => self.render_dashboard(ui, &palette, glass),
                NavTab::VoiceModels => self.render_voice_models(ui, &palette, glass),
                NavTab::Shortcuts => self.render_shortcuts(ui, &palette, glass),
                NavTab::ThemesWidget => self.render_themes_widget(ui, &palette, glass, time),
                NavTab::SystemAbout => self.render_system_about(ui, &palette, glass),
            });

        // First-run centered Liquid Glass prompt (default OFF, with Recommended badge)
        self.render_first_run_glass_prompt(ctx, &palette);
    }
}
