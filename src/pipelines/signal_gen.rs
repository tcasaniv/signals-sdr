use crate::channel::ChannelEffectsState;
use crate::config::AppConfig;
use crate::sdr::SdrTransmissionController;
use crate::theme::AppTheme;
use crate::ui::channel_effects::render_channel_effects_tab;
use crate::ui::components::{accordion_section, info_card, step_bar, AccordionOptions};
use crate::ui::transmission::{render_transmission_tab, TransmissionTabState};
use signal_generator::{
    generate_chirp_iq, generate_gaussian_noise, generate_sawtooth_iq,
    generate_sine_iq, generate_square_iq, generate_triangle_iq, generate_uniform_noise,
    WaveformConfig,
};
use egui::{Frame, RichText, Stroke, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalGenType {
    Sine,
    Square,
    Triangle,
    Sawtooth,
    Chirp,
    GaussianNoise,
    UniformNoise,
}

pub struct SignalGenPipeline {
    pub current_step: usize,
    pub wf_type: SignalGenType,
    pub frequency: f32,
    pub f_end: f32,
    pub amplitude: f32,
    pub duty_cycle: f32,
    pub duration_secs: f32,
    pub sdr_sample_rate: u32,
    pub if_offset_hz: f32,
    pub iq_samples: Vec<(f32, f32)>,
    pub status_message: String,
    pub spectrogram_state: crate::ui::spectrogram::SpectrogramState,
    pub channel_effects_state: ChannelEffectsState,
    pub transmission_state: TransmissionTabState,
}

impl Default for SignalGenPipeline {
    fn default() -> Self {
        Self {
            current_step: 0,
            wf_type: SignalGenType::Sine,
            frequency: 1000.0,
            f_end: 5000.0,
            amplitude: 0.9,
            duty_cycle: 0.5,
            duration_secs: 1.0,
            sdr_sample_rate: 48_000,
            if_offset_hz: 0.0,
            iq_samples: Vec::new(),
            status_message: "Listo para sintetizar formas de onda de laboratorio.".to_string(),
            spectrogram_state: crate::ui::spectrogram::SpectrogramState::default(),
            channel_effects_state: ChannelEffectsState::new_for_pipeline("signal_gen", 144.5),
            transmission_state: TransmissionTabState::default(),
        }
    }
}

impl SignalGenPipeline {
    pub fn release_heavy_memory(&mut self) {
        self.iq_samples.clear();
        self.iq_samples.shrink_to_fit();
        self.channel_effects_state.release_memory();
        self.transmission_state.release_memory();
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
            "Generador de Señales Sintéticas (Laboratorio RF)",
            "Instrumento de síntesis de precisión: genera formas de onda senoidales, cuadradas con ciclo de trabajo ajustable, \
             triangulares, dientes de sierra, barridos chirp y ruido para pruebas de receptores y calibración SDR.",
        );

        ui.add_space(8.0);
        step_bar(ui, theme, &mut self.current_step, "2. Acondicionar");

        match self.current_step {
            0 => self.render_step_source(ui, theme),
            1 => self.render_step_condition(ui, theme),
            2 => {
                let default_freq = 144_500_000.0; // 144.5 MHz VHF
                let mut next_step = false;
                render_channel_effects_tab(
                    ui,
                    theme,
                    config,
                    "signal_gen",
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
                let default_freq = 144_500_000.0;
                let effective_iq = crate::channel::select_effective_iq(
                    self.channel_effects_state.active_tab,
                    &self.iq_samples,
                    &self.channel_effects_state.processed_iq,
                );

                render_transmission_tab(
                    ui,
                    theme,
                    config,
                    "signal_gen",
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
                    ui.label(RichText::new("Seleccionar Forma de Onda y Parámetros").strong().size(14.0).color(theme.accent_blue()));
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        let shapes = [
                            (SignalGenType::Sine, "Senoidal"),
                            (SignalGenType::Square, "Cuadrada"),
                            (SignalGenType::Triangle, "Triangular"),
                            (SignalGenType::Sawtooth, "Diente de Sierra"),
                            (SignalGenType::Chirp, "Barrido Chirp"),
                            (SignalGenType::GaussianNoise, "Ruido AWGN"),
                            (SignalGenType::UniformNoise, "Ruido Uniforme"),
                        ];
                        for (st, label) in shapes {
                            let is_active = self.wf_type == st;
                            let text_color = if is_active {
                                theme.on_accent_primary()
                            } else {
                                theme.text_primary()
                            };
                            if ui
                                .selectable_label(
                                    is_active,
                                    RichText::new(label).size(11.5).color(text_color),
                                )
                                .clicked()
                            {
                                self.wf_type = st;
                            }
                        }
                    });

                    ui.add_space(8.0);
                    if self.wf_type != SignalGenType::GaussianNoise && self.wf_type != SignalGenType::UniformNoise {
                        crate::ui::components::responsive_slider(
                            ui,
                            theme,
                            "Frecuencia (Hz):",
                            egui::Slider::new(&mut self.frequency, 10.0..=20000.0).logarithmic(true),
                            None,
                        );
                        ui.add_space(4.0);
                    }

                    if self.wf_type == SignalGenType::Chirp {
                        crate::ui::components::responsive_slider(
                            ui,
                            theme,
                            "Frecuencia Final (Hz):",
                            egui::Slider::new(&mut self.f_end, 100.0..=24000.0).logarithmic(true),
                            None,
                        );
                        ui.add_space(4.0);
                    }

                    if self.wf_type == SignalGenType::Square {
                        crate::ui::components::responsive_slider(
                            ui,
                            theme,
                            "Ciclo de Trabajo (Duty Cycle):",
                            egui::Slider::new(&mut self.duty_cycle, 0.05..=0.95),
                            None,
                        );
                        ui.add_space(4.0);
                    }

                    crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Amplitud:",
                        egui::Slider::new(&mut self.amplitude, 0.05..=1.0),
                        None,
                    );

                    ui.add_space(4.0);
                    crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Duración (segundos):",
                        egui::Slider::new(&mut self.duration_secs, 0.1..=5.0),
                        None,
                    );
                });

            ui.add_space(10.0);
            let gen_btn = egui::Button::new(
                RichText::new(format!("Generar Señal y Continuar {}", crate::icons::ICON_ARROW_FORWARD.codepoint))
                    .strong()
                    .color(theme.on_accent_primary()),
            )
            .fill(theme.accent_blue())
            .corner_radius(6.0);

            if ui.add(gen_btn).clicked() {
                self.synthesize_signal();
                self.current_step = 1;
            }
        });
    }

    fn render_step_condition(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            accordion_section(
                ui,
                theme,
                "sig_gen_condition",
                AccordionOptions::new("Acondicionamiento y Desplazamiento IF").default_open(true),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Desplazamiento Portadora IF (Hz):");
                        if ui.add(egui::Slider::new(&mut self.if_offset_hz, -10000.0..=10000.0)).changed() {
                            self.synthesize_signal();
                        }
                    });

                    ui.add_space(6.0);
                    if ui.button(RichText::new("Re-sintetizar Señal").strong()).clicked() {
                        self.synthesize_signal();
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
                        ui.label(RichText::new(format!("Forma de Onda Sintetizada ({} muestras)", self.iq_samples.len())).strong().size(13.0).color(theme.accent_blue()));
                        ui.add_space(6.0);
                        let real_part: Vec<f32> = self.iq_samples.iter().map(|&(i, _)| i).collect();
                        crate::ui::spectrum::render_audio_waveform(
                            ui,
                            theme,
                            &real_part,
                            self.sdr_sample_rate,
                            "Osciloscopio de la Señal Sintética",
                        );
                    });

                ui.add_space(10.0);
                accordion_section(
                    ui,
                    theme,
                    "signal_gen_osc",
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
                    "signal_gen_spec",
                    AccordionOptions::new("Espectrograma / Cascada RF").default_open(false),
                    |ui| {
                        crate::ui::spectrogram::render_spectrogram_widget(
                            ui,
                            theme,
                            &mut self.spectrogram_state,
                            &self.iq_samples,
                            self.sdr_sample_rate,
                            "signal_gen",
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

    pub fn synthesize_signal(&mut self) {
        let cfg = WaveformConfig {
            frequency: self.frequency,
            sample_rate: self.sdr_sample_rate,
            duration_secs: self.duration_secs,
            amplitude: self.amplitude,
            offset: 0.0,
            phase_rad: 0.0,
            duty_cycle: self.duty_cycle,
        };

        self.iq_samples = match self.wf_type {
            SignalGenType::Sine => generate_sine_iq(&cfg),
            SignalGenType::Square => generate_square_iq(&cfg),
            SignalGenType::Triangle => generate_triangle_iq(&cfg),
            SignalGenType::Sawtooth => generate_sawtooth_iq(&cfg),
            SignalGenType::Chirp => {
                generate_chirp_iq(self.frequency, self.f_end, self.duration_secs, self.sdr_sample_rate, self.amplitude)
            }
            SignalGenType::GaussianNoise => {
                let n = generate_gaussian_noise(self.duration_secs, self.sdr_sample_rate, self.amplitude, 42);
                n.into_iter().map(|s| (s, 0.0)).collect()
            }
            SignalGenType::UniformNoise => {
                let n = generate_uniform_noise(self.duration_secs, self.sdr_sample_rate, self.amplitude, 42);
                n.into_iter().map(|s| (s, 0.0)).collect()
            }
        };

        // Desplazamiento IF si se requiere
        if self.if_offset_hz.abs() > 1e-4 {
            let two_pi_over_fs = 2.0 * std::f32::consts::PI / (self.sdr_sample_rate as f32);
            for (idx, (i, q)) in self.iq_samples.iter_mut().enumerate() {
                let phase = (idx as f32) * self.if_offset_hz * two_pi_over_fs;
                let cos_p = phase.cos();
                let sin_p = phase.sin();
                let rot_i = *i * cos_p - *q * sin_p;
                let rot_q = *i * sin_p + *q * cos_p;
                *i = rot_i;
                *q = rot_q;
            }
        }
    }
}
