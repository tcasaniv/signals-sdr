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
    pub audio_path: Option<String>,
    pub audio_samples: Vec<f32>,
    pub iq_samples: Vec<(f32, f32)>,
    pub status_message: String,
    pub spectrogram_state: crate::ui::spectrogram::SpectrogramState,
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
            audio_path: None,
            audio_samples: Vec::new(),
            iq_samples: Vec::new(),
            status_message: "Listo para codificar texto a código Morse CW.".to_string(),
            spectrogram_state: crate::ui::spectrogram::SpectrogramState::default(),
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
            0 => self.render_step_source(ui, theme, config),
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

    fn render_step_source(&mut self, ui: &mut Ui, theme: &AppTheme, config: &AppConfig) {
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
                    ui.label(
                        RichText::new("Traducción a Código ITU (. -):")
                            .strong()
                            .size(12.0)
                            .color(theme.text_secondary()),
                    );
                    ui.label(RichText::new(&self.morse_preview).monospace().size(13.0).color(theme.trace_i()));

                    ui.add_space(10.0);
                    crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Velocidad de Transmisión (WPM):",
                        egui::Slider::new(&mut self.wpm, 5.0..=45.0),
                        None,
                    );
                    let dot_ms = 1200.0 / self.wpm.max(1.0);
                    ui.label(
                        RichText::new(format!("Temporización PARIS: punto = {:.1} ms | raya = {:.1} ms", dot_ms, dot_ms * 3.0))
                            .size(11.5)
                            .color(theme.text_secondary()),
                    );

                    ui.add_space(4.0);
                    crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Frecuencia Sidetone (Hz):",
                        egui::Slider::new(&mut self.tone_freq_hz, 400.0..=1200.0),
                        None,
                    );

                    ui.add_space(4.0);
                    crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Rampa Anti-clicks (ms):",
                        egui::Slider::new(&mut self.rise_fall_ms, 1.0..=10.0),
                        None,
                    );

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let synth_label = format!(
                            "{} Generar Audio Sidetone",
                            crate::icons::ICON_TUNE.codepoint
                        );
                        let synth_btn = egui::Button::new(RichText::new(synth_label).strong().size(12.0).color(theme.on_accent_primary()))
                            .fill(theme.accent_blue())
                            .corner_radius(5.0);
                        if ui.add(synth_btn).clicked() {
                            self.generate_and_load_sidetone(config);
                        }
                    });

                    if !self.audio_samples.is_empty() {
                        ui.add_space(8.0);
                        self.audio_player.render(ui, theme, self.audio_path.as_deref());

                        ui.add_space(6.0);
                        let dur = self.audio_samples.len() as f32 / self.sdr_sample_rate as f32;
                        ui.label(
                            RichText::new(format!(
                                "Tasa de muestreo original: {} Hz | Canales: 1 | Muestras cargadas: {} ({:.2} s)",
                                self.sdr_sample_rate, self.audio_samples.len(), dur
                            ))
                            .size(12.0)
                            .color(theme.accent_green()),
                        );

                        ui.add_space(8.0);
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
            if crate::ui::components::button_primary(ui, theme, format!("Continuar a Modulación y Portadora RF {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).clicked() {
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
                accordion_section(
                    ui,
                    theme,
                    "morse_cw_osc",
                    AccordionOptions::new("Osciloscopio I/Q (Dominio del Tiempo)").default_open(false),
                    |ui| {
                        crate::ui::spectrum::render_signal_visualizer(
                            ui,
                            theme,
                            &self.iq_samples,
                            self.sdr_sample_rate,
                        );
                    },
                );

                ui.add_space(8.0);
                accordion_section(
                    ui,
                    theme,
                    "morse_cw_spec",
                    AccordionOptions::new("Espectrograma / Cascada RF").default_open(false),
                    |ui| {
                        crate::ui::spectrogram::render_spectrogram_widget(
                            ui,
                            theme,
                            &mut self.spectrogram_state,
                            &self.iq_samples,
                            self.sdr_sample_rate,
                            "morse_cw",
                            None,
                        );
                    },
                );

                ui.add_space(10.0);
                if crate::ui::components::button_primary(ui, theme, format!("Continuar a Efectos de Canal {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).clicked() {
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

    pub fn generate_and_load_sidetone(&mut self, config: &AppConfig) {
        let cfg = CwConfig {
            wpm: self.wpm,
            sample_rate: self.sdr_sample_rate,
            tone_freq_hz: self.tone_freq_hz,
            rise_fall_ms: self.rise_fall_ms,
            carrier_freq_hz: 0.0,
        };

        let samples = generate_cw_audio(&self.text_input, &cfg);
        if samples.is_empty() {
            return;
        }

        let num_samples = samples.len();
        let mut i16_samples = Vec::with_capacity(num_samples);
        for &s in &samples {
            i16_samples.push((s.clamp(-1.0, 1.0) * 32767.0) as i16);
        }

        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: self.sdr_sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        let mut cursor = std::io::Cursor::new(Vec::new());
        if let Ok(mut writer) = hound::WavWriter::new(&mut cursor, spec) {
            for &s in &i16_samples {
                let _ = writer.write_sample(s);
            }
            let _ = writer.finalize();
        }
        let wav_bytes = cursor.into_inner();
        let fname = format!("sidetone_morse_{:.0}hz.wav", self.tone_freq_hz);

        #[cfg(not(target_arch = "wasm32"))]
        {
            let out_dir = config.get_pipeline_dir("morse_cw");
            let wav_path = out_dir.join(&fname);
            let _ = std::fs::write(&wav_path, &wav_bytes);
            self.audio_path = Some(wav_path.to_string_lossy().to_string());
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = config;
            self.audio_path = Some(fname.clone());
        }

        let duration_sec = num_samples as f32 / self.sdr_sample_rate as f32;
        self.audio_player.load_bytes(&fname, wav_bytes);
        self.audio_player.total_duration_sec = duration_sec;
        self.audio_player.current_time_sec = 0.0;
        self.status_message = format!("Audio sidetone generado exitosamente: {:.2} s ({} muestras).", duration_sec, num_samples);
        self.audio_samples = samples;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_morse_cw_audio_generation_and_player() {
        let mut pipeline = MorseCwPipeline::default();
        pipeline.text_input = "SOS".to_string();
        pipeline.tone_freq_hz = 800.0;
        pipeline.wpm = 25.0;
        let config = AppConfig::default();

        pipeline.generate_and_load_sidetone(&config);

        assert!(!pipeline.audio_samples.is_empty());
        assert!(pipeline.audio_player.has_audio());
        assert!(pipeline.audio_player.total_duration_sec > 0.0);
        assert_eq!(pipeline.audio_player.loaded_name, Some("sidetone_morse_800hz.wav".to_string()));
    }
}
