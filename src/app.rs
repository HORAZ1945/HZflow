use crate::audio::AudioCapture;
use crate::config::{
    AppConfig, HotkeyMode, HotkeyPreset, ModelChoice, OutputMode, UiLanguage, WidgetPosition,
};
use crate::engine::TinyAsrEngine;
use crate::hotkey::{HotkeyListener, HotkeySignal};
use crate::i18n::{strings, Strings};
use crate::injector::{copy_to_clipboard, deliver_text, set_launch_on_startup};
use crate::theme::{ThemeId, ThemePalette};
use crate::widget::{draw_ear_icon, draw_ear_pill, show_floating_ear_widget, AppState, WidgetParams};
use chrono::Local;
use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{
    self, vec2, Color32, Margin, ProgressBar, RichText, Rounding, ScrollArea, Stroke,
};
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
    text: String,
}

enum WorkerEvent {
    EngineStatus { available: bool, message: String },
    TranscriptionDone(Result<String, String>),
}

pub struct HZFlowApp {
    config: AppConfig,
    tab: NavTab,
    state: AppState,
    done_until: Option<Instant>,
    audio: AudioCapture,
    available_mics: Vec<String>,
    hotkey: HotkeyListener,
    engine_available: bool,
    engine_status: String,
    history: Vec<HistoryItem>,
    last_error: Option<String>,
    worker_rx: Receiver<WorkerEvent>,
    worker_tx: Sender<WorkerEvent>,
    engine_shared: Arc<parking_lot::Mutex<TinyAsrEngine>>,
}

impl HZFlowApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        config.theme.palette().apply(&cc.egui_ctx);

        let audio = AudioCapture::new(config.mic_gain);
        let available_mics = AudioCapture::list_input_devices();
        let hotkey = HotkeyListener::new(config.hotkey);

        let (worker_tx, worker_rx) = unbounded();
        let engine_shared = Arc::new(parking_lot::Mutex::new(TinyAsrEngine::new()));

        let app = Self {
            config,
            tab: NavTab::Dashboard,
            state: AppState::Idle,
            done_until: None,
            audio,
            available_mics,
            hotkey,
            engine_available: false,
            engine_status: "Loading offline engine...".to_string(),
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
                        message: guard.last_status.clone(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::EngineStatus {
                        available: false,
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
        self.state = AppState::Processing;

        let engine = self.engine_shared.clone();
        let tx = self.worker_tx.clone();
        let lang = self.config.recognition_lang.clone();
        let output_mode = self.config.output_mode;

        thread::spawn(move || {
            let res = {
                let guard = engine.lock();
                if !guard.available {
                    Err("tinyasr.dll / model not loaded yet".to_string())
                } else {
                    guard.transcribe(&samples, &lang)
                }
            };

            if let Ok(ref text) = res {
                if !text.trim().is_empty() {
                    let _ = deliver_text(text, output_mode);
                }
            }

            let _ = tx.send(WorkerEvent::TranscriptionDone(res));
        });
    }

    fn poll_background(&mut self) {
        while let Ok(evt) = self.worker_rx.try_recv() {
            match evt {
                WorkerEvent::EngineStatus { available, message } => {
                    self.engine_available = available;
                    self.engine_status = message;
                }
                WorkerEvent::TranscriptionDone(res) => match res {
                    Ok(text) => {
                        if !text.trim().is_empty() {
                            self.history.insert(
                                0,
                                HistoryItem {
                                    timestamp: Local::now().format("%H:%M:%S").to_string(),
                                    model: self.config.model.filename(),
                                    text,
                                },
                            );
                            if self.history.len() > 30 {
                                self.history.truncate(30);
                            }
                        }
                        self.state = AppState::Done;
                        self.done_until = Some(Instant::now() + Duration::from_millis(1200));
                    }
                    Err(e) => {
                        self.last_error = Some(e);
                        self.state = AppState::Idle;
                    }
                },
            }
        }

        if let Some(until) = self.done_until {
            if Instant::now() >= until {
                self.done_until = None;
                self.state = AppState::Idle;
            }
        }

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
}

impl eframe::App for HZFlowApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background();

        let palette = self.config.theme.palette();
        palette.apply(ctx);
        let t = strings(self.config.ui_language);
        let time = ctx.input(|i| i.time);
        let live_level = self.audio.live_level();

        // Keep smooth animation while active
        if matches!(
            self.state,
            AppState::Listening | AppState::Processing | AppState::Done
        ) || self.config.widget_always_visible
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        }

        // Always-on-Top floating ear pill viewport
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

        // Left Sidebar
        egui::SidePanel::left("hzflow_sidebar")
            .exact_width(220.0)
            .frame(
                egui::Frame::none()
                    .fill(palette.sidebar)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(Margin::symmetric(14.0, 18.0)),
            )
            .show(ctx, |ui| {
                // Brand header with mini ear badge
                ui.horizontal(|ui| {
                    let (badge_rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(badge_rect.center(), 19.0, palette.accent);
                    draw_ear_icon(ui.painter(), badge_rect.center(), 10.5, Color32::WHITE, 1.0);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("HZFlow").size(19.0).strong().color(palette.text));
                        ui.label(
                            RichText::new("Offline Voice v1.0")
                                .size(11.0)
                                .color(palette.muted),
                        );
                    });
                });

                ui.add_space(22.0);

                // Navigation buttons
                let nav_items = [
                    (NavTab::Dashboard, t.nav_dashboard),
                    (NavTab::VoiceModels, t.nav_voice),
                    (NavTab::Shortcuts, t.nav_shortcuts),
                    (NavTab::ThemesWidget, t.nav_themes),
                    (NavTab::SystemAbout, t.nav_system),
                ];

                for (id, label) in nav_items {
                    let selected = self.tab == id;
                    let fill = if selected {
                        Color32::from_rgba_unmultiplied(
                            palette.accent.r(),
                            palette.accent.g(),
                            palette.accent.b(),
                            42,
                        )
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text_col = if selected { palette.accent_glow } else { palette.text };
                    let stroke = if selected {
                        Stroke::new(1.0, palette.accent)
                    } else {
                        Stroke::NONE
                    };

                    let btn = egui::Button::new(RichText::new(label).size(13.5).color(text_col))
                        .fill(fill)
                        .stroke(stroke)
                        .rounding(Rounding::same(10.0))
                        .min_size(vec2(190.0, 38.0));

                    if ui.add(btn).clicked() {
                        self.tab = id;
                    }
                    ui.add_space(6.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let dot_col = if self.engine_available {
                        palette.success
                    } else {
                        palette.warning
                    };
                    let pill = egui::Frame::none()
                        .fill(palette.card)
                        .stroke(Stroke::new(1.0, palette.border))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(10.0, 8.0));

                    pill.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.5, dot_col);
                            ui.label(
                                RichText::new(if self.engine_available {
                                    "Offline Ready"
                                } else {
                                    "Setup Needed"
                                })
                                .size(11.5)
                                .color(palette.text),
                            );
                        });
                    });
                });
            });

        // Main content
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(palette.bg)
                    .inner_margin(Margin::symmetric(26.0, 22.0)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    match self.tab {
                        NavTab::Dashboard => self.render_dashboard(ui, &palette, &t, live_level),
                        NavTab::VoiceModels => self.render_voice_models(ui, &palette, &t),
                        NavTab::Shortcuts => self.render_shortcuts(ui, &palette, &t),
                        NavTab::ThemesWidget => {
                            self.render_themes_widget(ui, &palette, &t, &widget_params)
                        }
                        NavTab::SystemAbout => self.render_system_about(ui, &palette, &t),
                    }
                });
            });
    }
}

impl HZFlowApp {
    fn card_frame(palette: &ThemePalette) -> egui::Frame {
        egui::Frame::none()
            .fill(palette.card)
            .stroke(Stroke::new(1.0, palette.border))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(18.0))
    }

    fn render_dashboard(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        t: &Strings,
        live_level: f32,
    ) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("HZFlow").size(26.0).strong().color(palette.text));
            ui.add_space(8.0);
            let status_txt = if !self.config.listener_enabled {
                t.status_paused
            } else if self.state == AppState::Listening {
                t.status_listening
            } else if self.state == AppState::Processing {
                t.status_processing
            } else if self.engine_available {
                t.status_ready
            } else {
                t.status_demo
            };
            ui.label(RichText::new(status_txt).size(13.0).color(palette.muted));
        });

        ui.add_space(16.0);

        // Quick status cards row
        ui.columns(3, |cols| {
            Self::card_frame(palette).show(&mut cols[0], |ui| {
                ui.label(RichText::new(t.lbl_engine).size(11.5).color(palette.muted));
                ui.add_space(4.0);
                ui.label(
                    RichText::new("TinyASR (Rust)")
                        .size(16.0)
                        .strong()
                        .color(palette.accent_glow),
                );
            });
            Self::card_frame(palette).show(&mut cols[1], |ui| {
                ui.label(RichText::new(t.lbl_model).size(11.5).color(palette.muted));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(self.config.model.filename())
                        .size(16.0)
                        .strong()
                        .color(palette.text),
                );
            });
            Self::card_frame(palette).show(&mut cols[2], |ui| {
                ui.label(RichText::new(t.lbl_hotkey).size(11.5).color(palette.muted));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(self.config.hotkey.label())
                        .size(16.0)
                        .strong()
                        .color(palette.success),
                );
            });
        });

        ui.add_space(14.0);

        // Live control card
        Self::card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut enabled = self.config.listener_enabled;
                if ui.checkbox(&mut enabled, t.btn_toggle_listener).changed() {
                    self.config.listener_enabled = enabled;
                    self.config.save();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.state == AppState::Listening {
                        let btn = egui::Button::new(
                            RichText::new(t.btn_stop_test).color(Color32::WHITE),
                        )
                        .fill(palette.danger)
                        .rounding(Rounding::same(10.0))
                        .min_size(vec2(140.0, 34.0));
                        if ui.add(btn).clicked() {
                            self.stop_and_transcribe();
                        }
                    } else {
                        let btn = egui::Button::new(
                            RichText::new(t.btn_start_test).color(Color32::WHITE),
                        )
                        .fill(palette.accent)
                        .rounding(Rounding::same(10.0))
                        .min_size(vec2(140.0, 34.0));
                        if ui.add(btn).clicked() {
                            self.start_recording();
                        }
                    }
                });
            });

            ui.add_space(12.0);
            ui.label(RichText::new(t.lbl_mic_level).size(12.0).color(palette.muted));
            ui.add_space(4.0);
            ui.add(
                ProgressBar::new(live_level)
                    .fill(if self.state == AppState::Listening {
                        palette.accent_glow
                    } else {
                        palette.accent
                    })
                    .desired_height(8.0),
            );

            if let Some(ref err) = self.last_error {
                ui.add_space(8.0);
                ui.label(RichText::new(err).size(12.0).color(palette.danger));
            }
        });

        ui.add_space(16.0);

        // History section
        ui.horizontal(|ui| {
            ui.label(RichText::new(t.lbl_history).size(16.0).strong().color(palette.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.history.is_empty() && ui.button(t.btn_clear).clicked() {
                    self.history.clear();
                }
            });
        });
        ui.add_space(8.0);

        if self.history.is_empty() {
            Self::card_frame(palette).show(ui, |ui| {
                ui.label(RichText::new(t.lbl_empty_history).color(palette.muted));
            });
        } else {
            for item in &self.history {
                Self::card_frame(palette).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{}  •  {}", item.timestamp, item.model))
                                .size(11.0)
                                .color(palette.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(t.btn_copy).clicked() {
                                copy_to_clipboard(&item.text);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(&item.text).size(14.0).color(palette.text));
                });
                ui.add_space(8.0);
            }
        }
    }

    fn render_voice_models(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, t: &Strings) {
        ui.label(RichText::new(t.sec_model).size(20.0).strong().color(palette.text));
        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            let mut changed_model = false;
            let fa_ui = self.config.ui_language == UiLanguage::Persian;

            for choice in [ModelChoice::EnFa, ModelChoice::Fa] {
                let lbl = if fa_ui {
                    choice.label_fa()
                } else {
                    choice.label_en()
                };
                if ui.radio_value(&mut self.config.model, choice, lbl).changed() {
                    changed_model = true;
                }
            }

            if changed_model {
                self.config.save();
                self.spawn_model_load(self.config.model);
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.lbl_rec_lang).color(palette.muted));
                if ui
                    .radio_value(&mut self.config.recognition_lang, "fa".to_string(), "Persian (fa)")
                    .changed()
                {
                    self.config.save();
                }
                if self.config.model == ModelChoice::EnFa
                    && ui
                        .radio_value(
                            &mut self.config.recognition_lang,
                            "en".to_string(),
                            "English (en)",
                        )
                        .changed()
                {
                    self.config.save();
                }
            });
        });

        ui.add_space(14.0);
        ui.label(RichText::new(t.sec_mic).size(18.0).strong().color(palette.text));
        ui.add_space(8.0);

        Self::card_frame(palette).show(ui, |ui| {
            let current_name = self
                .config
                .mic_device
                .clone()
                .unwrap_or_else(|| t.lbl_default_mic.to_string());

            ui.horizontal(|ui| {
                ui.label(RichText::new(t.lbl_mic_device).color(palette.muted));
                egui::ComboBox::from_id_salt("mic_combo")
                    .selected_text(current_name)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.config.mic_device, None, t.lbl_default_mic)
                            .changed()
                        {
                            self.config.save();
                        }
                        for dev in &self.available_mics {
                            if ui
                                .selectable_value(
                                    &mut self.config.mic_device,
                                    Some(dev.clone()),
                                    dev,
                                )
                                .changed()
                            {
                                self.config.save();
                            }
                        }
                    });
            });

            ui.add_space(10.0);
            ui.label(RichText::new(t.lbl_mic_gain).color(palette.muted));
            if ui
                .add(egui::Slider::new(&mut self.config.mic_gain, 0.4..=3.0).suffix("x"))
                .changed()
            {
                self.audio.set_gain(self.config.mic_gain);
                self.config.save();
            }

            ui.add_space(8.0);
            ui.label(RichText::new(t.lbl_vad).color(palette.muted));
            if ui
                .add(egui::Slider::new(&mut self.config.vad_threshold, 0.1..=0.9))
                .changed()
            {
                self.config.save();
            }
        });

        ui.add_space(14.0);
        ui.label(RichText::new(t.sec_output).size(18.0).strong().color(palette.text));
        ui.add_space(8.0);

        Self::card_frame(palette).show(ui, |ui| {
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

    fn render_shortcuts(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, t: &Strings) {
        ui.label(RichText::new(t.sec_hotkey).size(20.0).strong().color(palette.text));
        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            let mut changed = false;
            for preset in HotkeyPreset::ALL {
                if ui
                    .radio_value(&mut self.config.hotkey, *preset, preset.label())
                    .changed()
                {
                    changed = true;
                }
            }
            if changed {
                self.config.save();
                if let Err(e) = self.hotkey.register(self.config.hotkey) {
                    self.last_error = Some(e);
                }
            }

            ui.add_space(14.0);
            if ui
                .radio_value(
                    &mut self.config.hotkey_mode,
                    HotkeyMode::PushToTalk,
                    t.mode_ptt,
                )
                .changed()
                || ui
                    .radio_value(
                        &mut self.config.hotkey_mode,
                        HotkeyMode::Toggle,
                        t.mode_toggle,
                    )
                    .changed()
            {
                self.config.save();
            }
        });
    }

    fn render_themes_widget(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        t: &Strings,
        widget_params: &WidgetParams,
    ) {
        ui.label(RichText::new(t.sec_themes).size(20.0).strong().color(palette.text));
        ui.add_space(10.0);

        let fa_ui = self.config.ui_language == UiLanguage::Persian;
        ui.horizontal_wrapped(|ui| {
            for theme_id in ThemeId::ALL {
                let p = theme_id.palette();
                let selected = self.config.theme == *theme_id;
                let frame = egui::Frame::none()
                    .fill(p.card)
                    .stroke(Stroke::new(
                        if selected { 2.2 } else { 1.0 },
                        if selected { p.accent } else { p.border },
                    ))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(12.0));

                let resp = frame
                    .show(ui, |ui| {
                        ui.set_min_size(vec2(142.0, 62.0));
                        ui.horizontal(|ui| {
                            let (c1, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                            ui.painter().circle_filled(c1.center(), 8.5, p.accent);
                            let (c2, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                            ui.painter().circle_filled(c2.center(), 8.5, p.accent_glow);
                        });
                        ui.add_space(6.0);
                        let name = if fa_ui {
                            theme_id.name_fa()
                        } else {
                            theme_id.name_en()
                        };
                        ui.label(RichText::new(name).size(12.5).strong().color(p.text));
                    })
                    .response
                    .interact(egui::Sense::click());

                if resp.clicked() {
                    self.config.theme = *theme_id;
                    self.config.save();
                }
            }
        });

        ui.add_space(18.0);
        ui.label(RichText::new(t.sec_widget).size(18.0).strong().color(palette.text));
        ui.add_space(8.0);

        Self::card_frame(palette).show(ui, |ui| {
            // Live embedded preview of the animated floating ear pill
            let (preview_rect, _) = ui.allocate_exact_size(vec2(260.0, 62.0), egui::Sense::hover());
            let demo_params = WidgetParams {
                state: if self.state == AppState::Idle {
                    AppState::Listening
                } else {
                    self.state
                },
                audio_level: 0.65,
                time: widget_params.time,
                position: widget_params.position,
                scale: 1.08,
                opacity: self.config.widget_opacity,
                always_visible: true,
                hotkey_label: self.config.hotkey.label(),
            };
            let pill_rect = egui::Rect::from_center_size(preview_rect.center(), vec2(190.0, 50.0));
            draw_ear_pill(ui.painter(), pill_rect, palette, &demo_params, 1.08);

            ui.add_space(10.0);
            if ui
                .checkbox(&mut self.config.widget_always_visible, t.widget_always)
                .changed()
            {
                self.config.save();
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.widget_pos).color(palette.muted));
                let mut ch = false;
                ch |= ui
                    .radio_value(&mut self.config.widget_position, WidgetPosition::TopCenter, t.pos_center)
                    .changed();
                ch |= ui
                    .radio_value(&mut self.config.widget_position, WidgetPosition::TopLeft, t.pos_left)
                    .changed();
                ch |= ui
                    .radio_value(&mut self.config.widget_position, WidgetPosition::TopRight, t.pos_right)
                    .changed();
                if ch {
                    self.config.save();
                }
            });

            ui.add_space(8.0);
            ui.label(RichText::new(t.widget_scale).color(palette.muted));
            if ui
                .add(egui::Slider::new(&mut self.config.widget_scale, 0.8..=1.4).suffix("x"))
                .changed()
            {
                self.config.save();
            }

            ui.add_space(8.0);
            ui.label(RichText::new(t.widget_opacity).color(palette.muted));
            if ui
                .add(egui::Slider::new(&mut self.config.widget_opacity, 0.55..=1.0))
                .changed()
            {
                self.config.save();
            }
        });
    }

    fn render_system_about(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, t: &Strings) {
        ui.label(RichText::new(t.sec_general).size(20.0).strong().color(palette.text));
        ui.add_space(10.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.lbl_ui_lang).color(palette.muted));
                if ui
                    .radio_value(&mut self.config.ui_language, UiLanguage::Persian, "فارسی")
                    .changed()
                    || ui
                        .radio_value(&mut self.config.ui_language, UiLanguage::English, "English")
                        .changed()
                {
                    self.config.save();
                }
            });

            ui.add_space(8.0);
            if ui
                .checkbox(&mut self.config.sound_cues, t.lbl_sound_cues)
                .changed()
            {
                self.config.save();
            }

            ui.add_space(6.0);
            if ui
                .checkbox(&mut self.config.launch_on_startup, t.lbl_startup)
                .changed()
            {
                set_launch_on_startup(self.config.launch_on_startup);
                self.config.save();
            }

            ui.add_space(10.0);
            ui.label(RichText::new(t.lbl_saved).size(11.5).color(palette.success));
        });

        ui.add_space(16.0);
        ui.label(RichText::new(t.sec_about).size(18.0).strong().color(palette.text));
        ui.add_space(8.0);

        Self::card_frame(palette).show(ui, |ui| {
            ui.label(
                RichText::new("HZFlow v1.0.0 — Offline Persian & English Voice Studio")
                    .size(14.5)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Powered by TinyASR (Zipformer2 RNN-T INT4) + Silero VAD • Built in Rust")
                    .size(12.5)
                    .color(palette.muted),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Engine status: {}", self.engine_status))
                    .size(11.5)
                    .color(palette.muted),
            );
            ui.add_space(10.0);
            if ui.button("Open TinyASR on GitHub").clicked() {
                let _ = open::that("https://github.com/dkaraush/tinyasr");
            }
        });
    }
}
