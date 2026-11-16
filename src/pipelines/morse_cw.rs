use crate::channel::ChannelEffectsState;
use crate::config::AppConfig;
use crate::sdr::SdrTransmissionController;
use crate::theme::AppTheme;
use crate::ui::audio_player::AudioPlayerWidget;
use crate::ui::channel_effects::render_channel_effects_tab;
use crate::ui::components::{accordion_section, info_card, step_bar, AccordionOptions};
use crate::ui::transmission::{render_transmission_tab, TransmissionTabState};
use cw_modulator::{generate_cw_audio, generate_cw_iq, text_to_morse, CwConfig};
use egui::{Frame, RichText, Stroke, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CwModMode {
    PureCarrierCw,
    McwAudio,
}

pub struct MorseCwPipeline {
    pub current_step: usize,
    pub text_input: String,
    pub morse_preview: String,
    pub wpm: f32,
    pub tone_freq_hz: f32,
    pub rise_fall_ms: f32,
    pub mod_mode: CwModMode,
    pub sdr_sample_rate: u32,
    pub audio_player: AudioPlayerWidget,
    pub audio_samples: Vec<f32>,
    pub iq_samples: Vec<(f32, f32)>,
    pub status_message: String,
    pub channel_effects_state: ChannelEffectsState,
    pub transmission_state: TransmissionTabState,
}

impl Default for MorseCwPipeline {
    fn default() -> Self {
        let text_input = "CQ CQ CQ DE SIGNALS SDR K".to_string();
        let morse_preview = text_to_morse(&text_input);
        Self {
            current_step: 0,
            text_input,
            morse_preview,
            wpm: 20.0,
            tone_freq_hz: 700.0,
            rise_fall_ms: 5.0,
            mod_mode: CwModMode::PureCarrierCw,
            sdr_sample_rate: 48_000,
            audio_player: AudioPlayerWidget::new(),
            audio_samples: Vec::new(),
            iq_samples: Vec::new(),
            status_message: "Listo para codificar texto a código Morse CW.".to_string(),
            channel_effects_state: ChannelEffectsState::new_for_pipeline("morse_cw", 7.030), // 7.030 MHz QRP CW
            transmission_state: TransmissionTabState::default(),
        }
    }
}

impl MorseCwPipeline {
    pub fn release_heavy_memory(&mut self) {
        self.iq_samples.clear();
        self.iq_samples.shrink_to_fit();
        self.audio_samples.clear();
        self.audio_samples.shrink_to_fit();
        self.channel_effects_state.release_memory();
        self.transmission_state.release_memory();
        self.audio_player.stop();
    }

    pub fn get_effective_iq(&self) -> &[(f32, f32)] {
        crate::channel::select_effective_iq(
            self.channel_effects_state.active_tab,
            &self.iq_samples,
            &self.channel_effects_state.processed_iq,
        )
    }

    pub fn render(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        config: &AppConfig,
        sdr_controller: &mut SdrTransmissionController,
    ) {
        info_card(
            ui,
            theme,
            "Código Morse (CW - Continuous Wave)",
            "Transmisor telegráfico de alta pureza espectral: convierte texto libre a código Morse internacional (ITU) \
             con rampa coseno alzado anti-clicks (evitando chasquidos de RF) y modulación de portadora CW directa o MCW.",
        );

        ui.add_space(8.0);
        step_bar(ui, theme, &mut self.current_step, "2. Modular");

        match self.current_step {
            0 => self.render_step_source(ui, theme),
            1 => self.render_step_modulate(ui, theme),
            2 => {
                let default_freq = 7_030_000.0; // 7.030 MHz Banda HF 40m CW
                let mut next_step = false;
                render_channel_effects_tab(
                    ui,
                    theme,
                    config,
                    "morse_cw",
                    self.sdr_sample_rate,
                    default_freq,
                    &self.iq_samples,
                    &mut self.channel_effects_state,
                    || next_step = true,
                );
                if next_step {
                    self.current_step = 3;
                }
            }
            3 => {
                let default_freq = 7_030_000.0;
                let effective_iq = crate::channel::select_effective_iq(
                    self.channel_effects_state.active_tab,
                    &self.iq_samples,
                    &self.channel_effects_state.processed_iq,
                );

                render_transmission_tab(
                    ui,
                    theme,
                    config,
                    "morse_cw",
                    default_freq,
                    &mut self.transmission_state,
                    sdr_controller,
                    effective_iq,
                    self.sdr_sample_rate,
                );
            }
            _ => {}
        }
    }

    fn render_step_source(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.label(RichText::new("Entrada de Texto y Parámetros Telegráficos").strong().size(14.0).color(theme.accent_blue()));
                    ui.add_space(6.0);

                    ui.label("Mensaje a transmitir:");
                    if ui.text_edit_singleline(&mut self.text_input).changed() {
                        self.morse_preview = text_to_morse(&self.text_input);
                    }

                    ui.add_space(6.0);
                    ui.label(RichText::new("Traducción a Código ITU (. -):").strong().size(12.0));
                    ui.label(RichText::new(&self.morse_preview).monospace().size(13.0).color(theme.accent_green()));

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label("Velocidad de Transmisión (WPM):");
                        ui.add(egui::Slider::new(&mut self.wpm, 5.0..=45.0));
                    });

                    ui.horizontal(|ui| {
                        ui.label("Frecuencia Sidetone (Hz):");
                        ui.add(egui::Slider::new(&mut self.tone_freq_hz, 400.0..=1200.0));
                    });

                    ui.horizontal(|ui| {
                        ui.label("Rampa Anti-clicks (ms):");
                        ui.add(egui::Slider::new(&mut self.rise_fall_ms, 1.0..=10.0));
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new("Generar Audio Sidetone").strong()).clicked() {
                            let cfg = CwConfig {
                                wpm: self.wpm,
                                sample_rate: self.sdr_sample_rate,
                                tone_freq_hz: self.tone_freq_hz,
                                rise_fall_ms: self.rise_fall_ms,
                                carrier_freq_hz: 0.0,
                            };
                            self.audio_samples = generate_cw_audio(&self.text_input, &cfg);
                        }
                    });

                    if !self.audio_samples.is_empty() {
                        ui.add_space(6.0);
                        crate::ui::spectrum::render_audio_waveform(
                            ui,
                            theme,
                            &self.audio_samples,
                            self.sdr_sample_rate,
                            "Osciloscopio de Envolvente CW (Dominio del Tiempo)",
                        );
                    }
                });

            ui.add_space(10.0);
            if ui.button(RichText::new(format!("Continuar a Modulación y Portadora RF {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).strong()).clicked() {
                self.modulate_cw();
                self.current_step = 1;
            }
        });
    }

    fn render_step_modulate(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            accordion_section(
                ui,
                theme,
                "cw_mod_settings",
                AccordionOptions::new("Modulador CW RF").default_open(true),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.mod_mode, CwModMode::PureCarrierCw, "Portadora CW Directa (OOK RF)");
                        ui.selectable_value(&mut self.mod_mode, CwModMode::McwAudio, "MCW (Modulated CW con Tono)");
                    });

                    ui.add_space(8.0);
                    if ui.button(RichText::new("Sintetizar Muestras I/Q").strong()).clicked() {
                        self.modulate_cw();
                    }
                },
            );

            ui.add_space(10.0);
            if !self.iq_samples.is_empty() {
                Frame::new()
                    .fill(theme.card_bg())
                    .stroke(Stroke::new(1.0, theme.card_border()))
                    .corner_radius(8.0)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(format!("Señal CW Generada ({} muestras I/Q)", self.iq_samples.len())).strong().size(13.0).color(theme.accent_blue()));
                        ui.add_space(6.0);
                        let real_part: Vec<f32> = self.iq_samples.iter().map(|&(i, _)| i).collect();
                        crate::ui::spectrum::render_audio_waveform(
                            ui,
                            theme,
                            &real_part,
                            self.sdr_sample_rate,
                            "Envolvente RF de Portadora CW (Suavizado Anti-Clicks)",
                        );
                    });

                ui.add_space(10.0);
                if ui.button(RichText::new(format!("Continuar a Efectos de Canal {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).strong()).clicked() {
                    self.current_step = 2;
                }
            }
        });
    }

    pub fn modulate_cw(&mut self) {
        let cfg = CwConfig {
            wpm: self.wpm,
            sample_rate: self.sdr_sample_rate,
            tone_freq_hz: self.tone_freq_hz,
            rise_fall_ms: self.rise_fall_ms,
            carrier_freq_hz: match self.mod_mode {
                CwModMode::PureCarrierCw => 0.0,
                CwModMode::McwAudio => self.tone_freq_hz,
            },
        };

        self.iq_samples = generate_cw_iq(&self.text_input, &cfg);
        self.audio_samples = generate_cw_audio(&self.text_input, &cfg);
    }
}
