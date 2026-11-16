use crate::channel::ChannelEffectsState;
use crate::config::AppConfig;
use crate::sdr::SdrTransmissionController;
use crate::theme::AppTheme;
use crate::ui::channel_effects::render_channel_effects_tab;
use crate::ui::components::{accordion_section, dip_switch_8bit, info_card, step_bar, AccordionOptions};
use crate::ui::transmission::{render_transmission_tab, TransmissionTabState};
use ask_modulator::{modulate_ask, modulate_ook, AskConfig, AskMode};
use fsk_modulator::{modulate_2fsk, modulate_4fsk, FskConfig, FskMode};
use psk_modulator::{modulate_bpsk, modulate_qpsk, PskConfig, PskMode, PulseShapingFilter};
use signal_generator::{generate_sawtooth, generate_sine, generate_square, generate_triangle, WaveformConfig, WaveformType};
use egui::{Frame, RichText, Stroke, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigitalSourceMode {
    DipSwitch,
    Text,
    SyntheticWaveform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigitalModScheme {
    Ook,
    Ask4,
    Fsk2,
    Fsk4,
    Bpsk,
    Qpsk,
}

impl DigitalModScheme {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Ook => "OOK (On-Off Keying)",
            Self::Ask4 => "4-ASK (Multinivel)",
            Self::Fsk2 => "2-FSK (CPFSK)",
            Self::Fsk4 => "4-FSK (Gray)",
            Self::Bpsk => "BPSK (Fase Antipodal)",
            Self::Qpsk => "QPSK (4 Fases)",
        }
    }
}

pub struct DigitalModPipeline {
    pub current_step: usize,
    // Paso 1: Fuente
    pub source_mode: DigitalSourceMode,
    pub dip_byte: u8,
    pub repeat_count: usize,
    pub text_input: String,
    pub synthetic_wf: WaveformType,
    pub synthetic_freq: f32,
    // Paso 2: Modulación
    pub scheme: DigitalModScheme,
    pub baud_rate: f32,
    pub sdr_sample_rate: u32,
    pub fsk_deviation: f32,
    pub rrc_alpha: f32,
    pub use_rrc_filter: bool,
    pub if_offset_hz: f32,
    pub iq_samples: Vec<(f32, f32)>,
    pub status_message: String,
    // Paso 3 y 4
    pub channel_effects_state: ChannelEffectsState,
    pub transmission_state: TransmissionTabState,
}

impl Default for DigitalModPipeline {
    fn default() -> Self {
        Self {
            current_step: 0,
            source_mode: DigitalSourceMode::DipSwitch,
            dip_byte: 0b10101010,
            repeat_count: 32,
            text_input: "HELLO SDR".to_string(),
            synthetic_wf: WaveformType::Square,
            synthetic_freq: 50.0,
            scheme: DigitalModScheme::Bpsk,
            baud_rate: 1200.0,
            sdr_sample_rate: 48_000,
            fsk_deviation: 1000.0,
            rrc_alpha: 0.35,
            use_rrc_filter: true,
            if_offset_hz: 0.0,
            iq_samples: Vec::new(),
            status_message: "Listo para modular datos digitales.".to_string(),
            channel_effects_state: ChannelEffectsState::new_for_pipeline("digital_mod", 433.92),
            transmission_state: TransmissionTabState::default(),
        }
    }
}

impl DigitalModPipeline {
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
            "Modulación Digital (OOK / ASK / FSK / BPSK / QPSK)",
            "Laboratorio didáctico de telecomunicaciones digitales: genera trenes binarios interactivos \
             mediante DIP-switches de 8 bits, texto o formas de onda sintéticas, y modúlalos sobre el plano complejo I/Q.",
        );

        ui.add_space(8.0);
        step_bar(ui, theme, &mut self.current_step, "2. Modular");

        match self.current_step {
            0 => self.render_step_source(ui, theme),
            1 => self.render_step_modulate(ui, theme),
            2 => {
                let default_freq = 433_920_000.0; // 433.92 MHz ISM Band
                let mut next_step = false;
                render_channel_effects_tab(
                    ui,
                    theme,
                    config,
                    "digital_mod",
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
                let default_freq = 433_920_000.0;
                let effective_iq = crate::channel::select_effective_iq(
                    self.channel_effects_state.active_tab,
                    &self.iq_samples,
                    &self.channel_effects_state.processed_iq,
                );

                let expected_sps = (self.sdr_sample_rate as f32 / self.baud_rate as f32).round() as usize;
                self.transmission_state.virtual_sink.auto_detected_sps = Some(expected_sps.max(1));

                render_transmission_tab(
                    ui,
                    theme,
                    config,
                    "digital_mod",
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
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.label(RichText::new("Seleccionar Tipo de Fuente de Datos").strong().size(14.0).color(theme.accent_blue()));
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.source_mode, DigitalSourceMode::DipSwitch, "DIP Switch 8-Bit");
                        ui.selectable_value(&mut self.source_mode, DigitalSourceMode::Text, "Texto ASCII");
                        ui.selectable_value(&mut self.source_mode, DigitalSourceMode::SyntheticWaveform, "Generador Sintético");
                    });

                    ui.add_space(10.0);

                    match self.source_mode {
                        DigitalSourceMode::DipSwitch => {
                            dip_switch_8bit(ui, theme, &mut self.dip_byte);
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label("Repeticiones de la trama:");
                                ui.add(egui::Slider::new(&mut self.repeat_count, 1..=256).logarithmic(true));
                            });
                        }
                        DigitalSourceMode::Text => {
                            ui.label("Ingrese texto a transmitir:");
                            ui.text_edit_singleline(&mut self.text_input);
                        }
                        DigitalSourceMode::SyntheticWaveform => {
                            ui.horizontal(|ui| {
                                ui.label("Forma de onda:");
                                ui.selectable_value(&mut self.synthetic_wf, WaveformType::Square, "Cuadrada (Tren de Pulsos)");
                                ui.selectable_value(&mut self.synthetic_wf, WaveformType::Sine, "Senoidal");
                                ui.selectable_value(&mut self.synthetic_wf, WaveformType::Triangle, "Triangular");
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Frecuencia (Hz):");
                                ui.add(egui::Slider::new(&mut self.synthetic_freq, 1.0..=500.0));
                            });
                        }
                    }
                });

            ui.add_space(10.0);
            if ui.button(RichText::new(format!("Continuar a Parámetros de Modulación {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).strong()).clicked() {
                self.modulate_signal();
                self.current_step = 1;
            }
        });
    }

    fn render_step_modulate(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            accordion_section(
                ui,
                theme,
                "digital_mod_settings",
                AccordionOptions::new("Parámetros del Modulador Digital").default_open(true),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut self.scheme, DigitalModScheme::Ook, "OOK");
                        ui.selectable_value(&mut self.scheme, DigitalModScheme::Ask4, "4-ASK");
                        ui.selectable_value(&mut self.scheme, DigitalModScheme::Fsk2, "2-FSK");
                        ui.selectable_value(&mut self.scheme, DigitalModScheme::Fsk4, "4-FSK");
                        ui.selectable_value(&mut self.scheme, DigitalModScheme::Bpsk, "BPSK");
                        ui.selectable_value(&mut self.scheme, DigitalModScheme::Qpsk, "QPSK");
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Velocidad de Símbolos (Baudios):");
                        if ui.add(egui::Slider::new(&mut self.baud_rate, 100.0..=19200.0).logarithmic(true)).changed() {
                            self.modulate_signal();
                        }
                    });

                    match self.scheme {
                        DigitalModScheme::Fsk2 | DigitalModScheme::Fsk4 => {
                            ui.horizontal(|ui| {
                                ui.label("Desviación de Frecuencia (Hz):");
                                if ui.add(egui::Slider::new(&mut self.fsk_deviation, 100.0..=10000.0)).changed() {
                                    self.modulate_signal();
                                }
                            });
                        }
                        DigitalModScheme::Bpsk | DigitalModScheme::Qpsk => {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut self.use_rrc_filter, "Filtro Conformador RRC").changed() {
                                    self.modulate_signal();
                                }
                                if self.use_rrc_filter {
                                    ui.label("Roll-off Alpha (α):");
                                    if ui.add(egui::Slider::new(&mut self.rrc_alpha, 0.1..=1.0)).changed() {
                                        self.modulate_signal();
                                    }
                                }
                            });
                        }
                        _ => {}
                    }

                    ui.add_space(6.0);
                    if ui.button(RichText::new("Re-sintetizar Modulación").strong()).clicked() {
                        self.modulate_signal();
                    }
                },
            );

            ui.add_space(10.0);

            // Visualizador del plano complejo (Constelación I/Q)
            if !self.iq_samples.is_empty() {
                Frame::new()
                    .fill(theme.card_bg())
                    .stroke(Stroke::new(1.0, theme.card_border()))
                    .corner_radius(8.0)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Diagrama de Constelación I/Q y Espacio de Estados").strong().size(13.0).color(theme.accent_blue()));
                        ui.add_space(6.0);
                        self.render_constellation_plot(ui, theme);
                    });

                ui.add_space(10.0);
                if ui.button(RichText::new(format!("Continuar a Efectos de Canal {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).strong()).clicked() {
                    self.current_step = 2;
                }
            }
        });
    }

    fn render_constellation_plot(&self, ui: &mut Ui, theme: &AppTheme) {
        let plot_size = Vec2::new(ui.available_width().min(360.0), 240.0);
        let (rect, _) = ui.allocate_exact_size(plot_size, egui::Sense::hover());
        let center = rect.center();
        let scale = plot_size.y * 0.42;

        ui.painter().rect(rect, 6.0, theme.surface_subtle(), Stroke::new(1.0, theme.card_border()), egui::StrokeKind::Inside);

        // Ejes I y Q
        let axis_stroke = Stroke::new(1.0, theme.card_border());
        ui.painter().line_segment([egui::pos2(rect.min.x, center.y), egui::pos2(rect.max.x, center.y)], axis_stroke);
        ui.painter().line_segment([egui::pos2(center.x, rect.min.y), egui::pos2(center.x, rect.max.y)], axis_stroke);

        // Muestreo estroboscópico de símbolos en los instantes óptimos de decisión
        let dot_color = theme.accent_blue();
        let sps = ((self.sdr_sample_rate as f32 / self.baud_rate as f32).round() as usize).max(1);
        let n_symbols = (self.iq_samples.len() / sps).min(600);
        
        // Fase de muestreo del ojo óptimo
        let eye_phase = crate::ui::virtual_sink::find_best_eye_phase(&self.iq_samples, 0, sps, 0);

        for sym_idx in 0..n_symbols {
            let sample_idx = sym_idx * sps + eye_phase;
            if sample_idx < self.iq_samples.len() {
                let (i, q) = self.iq_samples[sample_idx];
                let px = center.x + i * scale;
                let py = center.y - q * scale;
                if rect.contains(egui::pos2(px, py)) {
                    ui.painter().circle_filled(egui::pos2(px, py), 2.2, dot_color);
                }
            }
        }
    }

    pub fn modulate_signal(&mut self) {
        let bits: Vec<u8> = match self.source_mode {
            DigitalSourceMode::DipSwitch => {
                let mut b = Vec::with_capacity(8 * self.repeat_count);
                for _ in 0..self.repeat_count {
                    for bit_idx in (0..8).rev() {
                        b.push((self.dip_byte >> bit_idx) & 1);
                    }
                }
                b
            }
            DigitalSourceMode::Text => {
                let mut b = Vec::new();
                for &byte in self.text_input.as_bytes() {
                    for bit_idx in (0..8).rev() {
                        b.push((byte >> bit_idx) & 1);
                    }
                }
                b
            }
            DigitalSourceMode::SyntheticWaveform => {
                let cfg = WaveformConfig {
                    frequency: self.synthetic_freq,
                    sample_rate: self.baud_rate as u32,
                    duration_secs: 1.0,
                    amplitude: 1.0,
                    offset: 0.0,
                    phase_rad: 0.0,
                    duty_cycle: 0.5,
                };
                let samples = match self.synthetic_wf {
                    WaveformType::Sine => generate_sine(&cfg),
                    WaveformType::Square => generate_square(&cfg),
                    WaveformType::Triangle => generate_triangle(&cfg),
                    WaveformType::Sawtooth => generate_sawtooth(&cfg),
                };
                samples.into_iter().map(|s| if s > 0.0 { 1 } else { 0 }).collect()
            }
        };

        self.iq_samples = match self.scheme {
            DigitalModScheme::Ook => {
                let cfg = AskConfig {
                    baud_rate: self.baud_rate,
                    sample_rate: self.sdr_sample_rate,
                    high_level: 1.0,
                    low_level: 0.0,
                    mode: AskMode::Ook,
                    carrier_freq_hz: self.if_offset_hz,
                };
                modulate_ook(&bits, &cfg)
            }
            DigitalModScheme::Ask4 => {
                let cfg = AskConfig {
                    baud_rate: self.baud_rate,
                    sample_rate: self.sdr_sample_rate,
                    high_level: 1.0,
                    low_level: 0.1,
                    mode: AskMode::Ask4,
                    carrier_freq_hz: self.if_offset_hz,
                };
                modulate_ask(&bits, &cfg)
            }
            DigitalModScheme::Fsk2 => {
                let cfg = FskConfig {
                    baud_rate: self.baud_rate,
                    sample_rate: self.sdr_sample_rate,
                    freq_deviation_hz: self.fsk_deviation,
                    mode: FskMode::Fsk2,
                    center_freq_hz: self.if_offset_hz,
                };
                modulate_2fsk(&bits, &cfg)
            }
            DigitalModScheme::Fsk4 => {
                let cfg = FskConfig {
                    baud_rate: self.baud_rate,
                    sample_rate: self.sdr_sample_rate,
                    freq_deviation_hz: self.fsk_deviation,
                    mode: FskMode::Fsk4,
                    center_freq_hz: self.if_offset_hz,
                };
                modulate_4fsk(&bits, &cfg)
            }
            DigitalModScheme::Bpsk => {
                let filter = if self.use_rrc_filter {
                    PulseShapingFilter::RootRaisedCosine {
                        alpha: self.rrc_alpha,
                        filter_span_symbols: 6,
                    }
                } else {
                    PulseShapingFilter::None
                };
                let cfg = PskConfig {
                    baud_rate: self.baud_rate,
                    sample_rate: self.sdr_sample_rate,
                    mode: PskMode::Bpsk,
                    filter,
                    center_freq_hz: self.if_offset_hz,
                };
                modulate_bpsk(&bits, &cfg)
            }
            DigitalModScheme::Qpsk => {
                let filter = if self.use_rrc_filter {
                    PulseShapingFilter::RootRaisedCosine {
                        alpha: self.rrc_alpha,
                        filter_span_symbols: 6,
                    }
                } else {
                    PulseShapingFilter::None
                };
                let cfg = PskConfig {
                    baud_rate: self.baud_rate,
                    sample_rate: self.sdr_sample_rate,
                    mode: PskMode::Qpsk,
                    filter,
                    center_freq_hz: self.if_offset_hz,
                };
                modulate_qpsk(&bits, &cfg)
            }
        };
    }
}
