use crate::audio::AudioCapture;
use crate::config::{
    AppConfig, HotkeyMode, HotkeyPreset, ModelChoice, OutputMode, UiLanguage, WidgetPosition,
};
use crate::engine::TinyAsrEngine;
use crate::hotkey::{HotkeyListener, HotkeySignal};
use crate::i18n::strings;
use crate::injector::{copy_to_clipboard, deliver_text, set_launch_on_startup};
use crate::theme::{ThemeId, ThemePalette};
use crate::tray::{SystemTray, TrayAction};
use crate::widget::{
    draw_hz_badge, draw_wave_pill, show_floating_ear_widget, AppState, WidgetParams,
};
use chrono::Local;
use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{
    self, vec2, Color32, FontData, FontDefinitions, FontFamily, Margin, ProgressBar, RichText,
    Rounding, ScrollArea, Stroke, ViewportCommand,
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
    TranscriptionDone(Result<(String, String), String>),
}

pub struct HZFlowApp {
    config: AppConfig,
    tab: NavTab,
    state: AppState,
    done_until: Option<Instant>,
    processing_since: Option<Instant>,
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
            // Segoe UI + Tahoma together cover Latin, Persian, Arabic, and symbols cleanly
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
        config.theme.palette().apply(&cc.egui_ctx);

        let audio = AudioCapture::new(config.mic_gain);
        let available_mics = AudioCapture::list_input_devices();
        let hotkey = HotkeyListener::new(config.hotkey);
        let tray = SystemTray::new();

        let (worker_tx, worker_rx) = unbounded();
        let engine_shared = Arc::new(parking_lot::Mutex::new(TinyAsrEngine::new()));

        let app = Self {
            config,
            tab: NavTab::Dashboard,
            state: AppState::Idle,
            done_until: None,
            processing_since: None,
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
        };

        app.spawn_model_load(app.config.model);
        app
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
                self.last_error = None;
            }
            Err(e) => {
                self.last_error = Some(e);
            }
        }
    }

    fn stop_and_transcribe(&mut self) {
        if self.state != AppState::Listening {
            return;
        }
        let samples = self.audio.stop();
        // Skip accidental ultra-short taps (< 0.25s at 16 kHz)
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

        thread::spawn(move || {
            let res = catch_unwind(AssertUnwindSafe(|| {
                let guard = engine.lock();
                if !guard.available {
                    Err("tinyasr.dll / model not loaded yet".to_string())
                } else {
                    guard.transcribe(&samples, &lang).map(|o| (o.text, o.detected_lang))
                }
            }))
            .unwrap_or_else(|_| Err("Transcription worker panicked safely; please retry.".to_string()));

            if let Ok((ref text, _)) = res {
                if !text.trim().is_empty() {
                    let _ = deliver_text(text, output_mode);
                }
            }

            let _ = tx.send(WorkerEvent::TranscriptionDone(res));
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        // System Tray events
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

        // Background worker events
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
                WorkerEvent::TranscriptionDone(res) => {
                    self.processing_since = None;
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

        // 12-second watchdog so the yellow spinner can never get stuck forever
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

        // Global hotkey events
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
                }
            }
        }
    }

    fn keycap(ui: &mut egui::Ui, palette: &ThemePalette, label: &str) {
        egui::Frame::none()
            .fill(palette.bg)
            .stroke(Stroke::new(1.0, palette.border))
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

    fn render_sidebar(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let t = strings(self.config.ui_language);

        ui.vertical(|ui| {
            ui.add_space(16.0);

            // Brand header
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, Rounding::same(9.0), palette.card_hover);
                ui.painter().rect_stroke(
                    rect,
                    Rounding::same(9.0),
                    Stroke::new(1.0, palette.border),
                );
                draw_hz_badge(ui.painter(), rect.center(), 9.0, palette.text, 1.0);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("HZFlow").size(16.5).strong().color(palette.text));
                    ui.label(
                        RichText::new("Offline Voice v1.1")
                            .size(10.5)
                            .color(palette.muted),
                    );
                });
            });

            ui.add_space(20.0);

            let items = [
                (NavTab::Dashboard, t.nav_dashboard),
                (NavTab::VoiceModels, t.nav_voice),
                (NavTab::Shortcuts, t.nav_shortcuts),
                (NavTab::ThemesWidget, t.nav_themes),
                (NavTab::SystemAbout, t.nav_system),
            ];

            for (tab, label) in items {
                let selected = self.tab == tab;
                let fill = if selected {
                    palette.card_hover
                } else {
                    Color32::TRANSPARENT
                };
                let fg = if selected { palette.text } else { palette.muted };
                let btn = egui::Button::new(RichText::new(label).size(13.0).color(fg))
                    .fill(fill)
                    .stroke(if selected {
                        Stroke::new(1.0, palette.border)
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
                    let pill = egui::Frame::none()
                        .fill(palette.card)
                        .stroke(Stroke::new(1.0, palette.border))
                        .rounding(Rounding::same(99.0))
                        .inner_margin(Margin::symmetric(10.0, 5.0));
                    pill.show(ui, |ui| {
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

    fn card_frame(palette: &ThemePalette) -> egui::Frame {
        egui::Frame::none()
            .fill(palette.card)
            .stroke(Stroke::new(1.0, palette.border))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::same(16.0))
    }

    fn render_dashboard(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let t = strings(self.config.ui_language);

        ui.label(
            RichText::new(t.nav_dashboard)
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        // Hex-style Status Card
        Self::card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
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
                let (dot_r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 4.5, status_color);

                ui.vertical(|ui| {
                    let status_title = match self.state {
                        AppState::Idle => {
                            if !self.config.listener_enabled {
                                t.status_paused
                            } else if self.engine_available {
                                "Enabled"
                            } else {
                                t.status_demo
                            }
                        }
                        AppState::Listening => t.status_listening,
                        AppState::Processing => t.status_processing,
                        AppState::Done => "Done",
                    };
                    ui.label(
                        RichText::new(status_title)
                            .size(14.5)
                            .strong()
                            .color(palette.text),
                    );
                    let subtitle = format!(
                        "Ready anywhere · {} · {}",
                        self.config.hotkey.label(),
                        self.engine_status
                    );
                    ui.label(RichText::new(subtitle).size(11.5).color(palette.muted));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let toggle_lbl = if self.config.listener_enabled {
                        "Disable"
                    } else {
                        "Enable"
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(toggle_lbl).size(12.0).color(palette.text),
                            )
                            .fill(palette.card_hover)
                            .stroke(Stroke::new(1.0, palette.border))
                            .rounding(Rounding::same(7.0)),
                        )
                        .clicked()
                    {
                        self.config.listener_enabled = !self.config.listener_enabled;
                        self.config.save();
                    }

                    let rec_lbl = if self.state == AppState::Listening {
                        t.btn_stop_test
                    } else {
                        t.btn_start_test
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(rec_lbl).size(12.0))
                                .fill(if self.state == AppState::Listening {
                                    palette.danger
                                } else {
                                    palette.card_hover
                                })
                                .stroke(Stroke::new(1.0, palette.border))
                                .rounding(Rounding::same(7.0)),
                        )
                        .clicked()
                    {
                        if self.state == AppState::Listening {
                            self.stop_and_transcribe();
                        } else {
                            self.start_recording();
                        }
                    }
                });
            });
        });

        ui.add_space(10.0);

        // Quick info row (Hex-style keycaps + model + auto-detect)
        Self::card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t.lbl_hotkey)
                        .size(12.5)
                        .color(palette.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for part in self.config.hotkey.label().split('+').rev() {
                        Self::keycap(ui, palette, part.trim());
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.lbl_model).size(12.5).color(palette.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                    ui.label(
                        RichText::new(format!("{}  ·  {}", self.config.model.filename(), lang_badge))
                            .size(12.5)
                            .color(palette.text),
                    );
                });
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new(t.lbl_mic_level)
                    .size(11.5)
                    .color(palette.muted),
            );
            ui.add_space(4.0);
            let lvl = self.audio.live_level();
            ui.add(
                ProgressBar::new(lvl)
                    .fill(if self.state == AppState::Listening {
                        Color32::WHITE
                    } else {
                        palette.border
                    })
                    .animate(self.state == AppState::Listening)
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
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t.lbl_history)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.history.is_empty() && ui.button(t.btn_clear).clicked() {
                    self.history.clear();
                }
            });
        });
        ui.add_space(6.0);

        ScrollArea::vertical().show(ui, |ui| {
            if self.history.is_empty() {
                Self::card_frame(palette).show(ui, |ui| {
                    ui.label(
                        RichText::new(t.lbl_empty_history)
                            .size(12.5)
                            .color(palette.muted),
                    );
                });
            } else {
                for item in &self.history {
                    Self::card_frame(palette).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {}",
                                    item.timestamp, item.model, item.lang
                                ))
                                .size(11.0)
                                .color(palette.muted),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button(t.btn_copy).clicked() {
                                        copy_to_clipboard(&item.text);
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(&item.text).size(13.5).color(palette.text));
                    });
                    ui.add_space(6.0);
                }
            }
        });
    }

    fn render_voice_models(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(t.nav_voice)
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_model)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(8.0);
            let mut changed = false;
            for model in [ModelChoice::EnFa, ModelChoice::Fa] {
                let lbl = if self.config.ui_language == UiLanguage::Persian {
                    model.label_fa()
                } else {
                    model.label_en()
                };
                if ui
                    .radio_value(&mut self.config.model, model, lbl)
                    .changed()
                {
                    changed = true;
                }
            }
            if changed {
                self.config.save();
                self.spawn_model_load(self.config.model);
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new(t.lbl_rec_lang)
                    .size(12.5)
                    .color(palette.muted),
            );
            ui.horizontal(|ui| {
                let r1 = ui.selectable_value(
                    &mut self.config.recognition_lang,
                    "auto".to_string(),
                    "Auto-Detect (FA / EN)",
                );
                let r2 = ui.selectable_value(
                    &mut self.config.recognition_lang,
                    "fa".to_string(),
                    "Persian (fa)",
                );
                let r3 = ui.selectable_value(
                    &mut self.config.recognition_lang,
                    "en".to_string(),
                    "English (en)",
                );
                if r1.changed() || r2.changed() || r3.changed() {
                    self.config.save();
                }
            });
            ui.add_space(4.0);
            let lid_note = if self.lid_available {
                "TinyLID loaded — automatically locks onto Persian or English for each utterance."
            } else {
                "Optional tinylid.bin not found in models/. Put tinylid.bin there for automatic FA/EN detection."
            };
            ui.label(RichText::new(lid_note).size(11.0).color(palette.muted));
        });

        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_mic)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(t.lbl_mic_device)
                    .size(12.0)
                    .color(palette.muted),
            );
            let selected_label = self
                .config
                .mic_device
                .clone()
                .unwrap_or_else(|| t.lbl_default_mic.to_string());
            egui::ComboBox::from_id_salt("mic_selector")
                .selected_text(selected_label)
                .width(340.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut self.config.mic_device, None, t.lbl_default_mic)
                        .changed()
                    {
                        self.config.save();
                    }
                    for mic in &self.available_mics {
                        if ui
                            .selectable_value(
                                &mut self.config.mic_device,
                                Some(mic.clone()),
                                mic.as_str(),
                            )
                            .changed()
                        {
                            self.config.save();
                        }
                    }
                });

            ui.add_space(10.0);
            if ui
                .add(
                    egui::Slider::new(&mut self.config.mic_gain, 0.3..=3.0)
                        .text(t.lbl_mic_gain),
                )
                .changed()
            {
                self.audio.set_gain(self.config.mic_gain);
                self.config.save();
            }
            if ui
                .add(
                    egui::Slider::new(&mut self.config.vad_threshold, 0.1..=0.9)
                        .text(t.lbl_vad),
                )
                .changed()
            {
                self.config.save();
            }
        });

        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_output)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(6.0);
            let mut changed = false;
            changed |= ui
                .radio_value(
                    &mut self.config.output_mode,
                    OutputMode::AutoPastePreserveClipboard,
                    t.out_paste_preserve,
                )
                .changed();
            changed |= ui
                .radio_value(&mut self.config.output_mode, OutputMode::AutoPaste, t.out_paste)
                .changed();
            changed |= ui
                .radio_value(&mut self.config.output_mode, OutputMode::CopyOnly, t.out_copy)
                .changed();
            if changed {
                self.config.save();
            }
        });
    }

    fn render_shortcuts(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(t.nav_shortcuts)
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_hotkey)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(8.0);
            for preset in HotkeyPreset::ALL {
                if ui
                    .radio_value(&mut self.config.hotkey, *preset, preset.label())
                    .changed()
                {
                    if let Err(e) = self.hotkey.register(*preset) {
                        self.last_error = Some(e);
                    }
                    self.config.save();
                }
            }
            ui.add_space(12.0);
            let mut mode_changed = false;
            mode_changed |= ui
                .radio_value(
                    &mut self.config.hotkey_mode,
                    HotkeyMode::PushToTalk,
                    t.mode_ptt,
                )
                .changed();
            mode_changed |= ui
                .radio_value(
                    &mut self.config.hotkey_mode,
                    HotkeyMode::Toggle,
                    t.mode_toggle,
                )
                .changed();
            if mode_changed {
                self.config.save();
            }
        });
    }

    fn render_themes_widget(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, time: f64) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(t.nav_themes)
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_themes)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for theme_id in ThemeId::ALL {
                    let tp = theme_id.palette();
                    let label = if self.config.ui_language == UiLanguage::Persian {
                        theme_id.name_fa()
                    } else {
                        theme_id.name_en()
                    };
                    let selected = self.config.theme == *theme_id;
                    let frame = egui::Frame::none()
                        .fill(tp.card)
                        .stroke(Stroke::new(
                            if selected { 2.0 } else { 1.0 },
                            if selected { tp.accent } else { tp.border },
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
                        self.config.save();
                    }
                }
            });
        });

        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_widget)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(8.0);
            if ui
                .checkbox(&mut self.config.widget_always_visible, t.widget_always)
                .changed()
            {
                self.config.save();
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(t.widget_pos);
                let mut ch = false;
                ch |= ui
                    .selectable_value(
                        &mut self.config.widget_position,
                        WidgetPosition::TopCenter,
                        t.pos_center,
                    )
                    .changed();
                ch |= ui
                    .selectable_value(
                        &mut self.config.widget_position,
                        WidgetPosition::TopLeft,
                        t.pos_left,
                    )
                    .changed();
                ch |= ui
                    .selectable_value(
                        &mut self.config.widget_position,
                        WidgetPosition::TopRight,
                        t.pos_right,
                    )
                    .changed();
                if ch {
                    self.config.save();
                }
            });
            ui.add_space(6.0);
            if ui
                .add(
                    egui::Slider::new(&mut self.config.widget_scale, 0.75..=1.5)
                        .text(t.widget_scale),
                )
                .changed()
            {
                self.config.save();
            }
            if ui
                .add(
                    egui::Slider::new(&mut self.config.widget_opacity, 0.55..=1.0)
                        .text(t.widget_opacity),
                )
                .changed()
            {
                self.config.save();
            }

            ui.add_space(14.0);
            ui.label(
                RichText::new("Live Dynamic-Island Pill Preview")
                    .size(11.5)
                    .color(palette.muted),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let preview_states = [
                    (AppState::Idle, 0.0),
                    (AppState::Listening, 0.85),
                    (AppState::Processing, 0.0),
                    (AppState::Done, 0.0),
                ];
                for (st, lvl) in preview_states {
                    let w = if st == AppState::Listening { 196.0 } else { 158.0 };
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 40.0), egui::Sense::hover());
                    let wp = WidgetParams {
                        state: st,
                        audio_level: lvl,
                        time,
                        position: self.config.widget_position,
                        scale: 0.92,
                        opacity: self.config.widget_opacity,
                        always_visible: true,
                        hotkey_label: self.config.hotkey.label(),
                    };
                    draw_wave_pill(ui.painter(), rect, palette, &wp, 0.92);
                }
            });
        });
    }

    fn render_system_about(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        let t = strings(self.config.ui_language);
        ui.label(
            RichText::new(t.nav_system)
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_general)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(t.lbl_ui_lang);
                if ui
                    .selectable_value(
                        &mut self.config.ui_language,
                        UiLanguage::English,
                        "English",
                    )
                    .changed()
                {
                    self.config.save();
                }
                if ui
                    .selectable_value(
                        &mut self.config.ui_language,
                        UiLanguage::Persian,
                        "فارسی",
                    )
                    .changed()
                {
                    self.config.save();
                }
            });
            ui.add_space(6.0);
            if ui
                .checkbox(&mut self.config.sound_cues, t.lbl_sound_cues)
                .changed()
            {
                self.config.save();
            }
            if ui
                .checkbox(&mut self.config.launch_on_startup, t.lbl_startup)
                .changed()
            {
                set_launch_on_startup(self.config.launch_on_startup);
                self.config.save();
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new("Closing this window minimizes HZFlow to the System Tray (bottom-right) so the top pill stays active.")
                    .size(11.5)
                    .color(palette.muted),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(t.lbl_saved)
                    .size(11.5)
                    .color(palette.success),
            );
        });

        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new(t.sec_about)
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "HZFlow v1.1.0 — 100% offline Windows Push-to-Talk speech-to-text studio built in native Rust on Telegram's TinyASR + TinyLID.",
                )
                .size(12.5)
                .color(palette.muted),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Models folder: {}",
                    TinyAsrEngine::models_dir().display()
                ))
                .size(11.5)
                .color(palette.muted),
            );
            ui.label(
                RichText::new("License: GPL-3.0-or-later")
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Minimize to System Tray when user clicks X instead of killing the pill/listener
        if !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        self.poll_background(ctx);

        let palette = self.config.theme.palette();
        palette.apply(ctx);
        let time = ctx.input(|i| i.time);
        let live_level = self.audio.live_level();

        // Higher frame cadence during Listening for fast gritty Hz oscilloscope animation
        if self.state == AppState::Listening {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if matches!(self.state, AppState::Processing | AppState::Done)
            || self.config.widget_always_visible
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        // Always-on-Top glassy Dynamic-Island pill viewport centered on monitor
        let widget_params = WidgetParams {
            state: self.state,
            audio_level: live_level,
            time,
            position: self.config.widget_position,
            scale: self.config.widget_scale,
            opacity: self.config.widget_opacity,
            always_visible: self.config.widget_always_visible,
            hotkey_label: self.config.hotkey.label(),
        };
        show_floating_ear_widget(ctx, &palette, &widget_params);

        // Sidebar
        egui::SidePanel::left("hzflow_sidebar")
            .exact_width(214.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(palette.sidebar))
            .show(ctx, |ui| {
                self.render_sidebar(ui, &palette);
            });

        // Main content area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.bg)
                    .inner_margin(Margin::same(22.0)),
            )
            .show(ctx, |ui| match self.tab {
                NavTab::Dashboard => self.render_dashboard(ui, &palette),
                NavTab::VoiceModels => self.render_voice_models(ui, &palette),
                NavTab::Shortcuts => self.render_shortcuts(ui, &palette),
                NavTab::ThemesWidget => self.render_themes_widget(ui, &palette, time),
                NavTab::SystemAbout => self.render_system_about(ui, &palette),
            });
    }
}
