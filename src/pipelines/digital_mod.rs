use crate::channel::ChannelEffectsState;
use crate::config::AppConfig;
use crate::sdr::SdrTransmissionController;
use crate::theme::AppTheme;
use crate::ui::channel_effects::render_channel_effects_tab;
use crate::ui::components::{accordion_section, dip_switch_8bit, info_card, step_bar, AccordionOptions};
use crate::ui::transmission::{render_transmission_tab, TransmissionTabState};
use ask_modulator::{modulate_ask, modulate_ook, AskConfig, AskMode};
use fsk_modulator::{modulate_2fsk, modulate_4fsk, FskConfig, FskMode};
use psk_modulator::{map_bits_to_bpsk, map_bits_to_qpsk};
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
    pub target_duration_secs: f32,
    // Paso 2: Modulación
    pub scheme: DigitalModScheme,
    pub baud_rate: f32,
    pub sdr_sample_rate: u32,
    pub fsk_deviation: f32,
    pub rrc_alpha: f32,
    pub use_rrc_filter: bool,
    pub pulse_filter: crate::ui::virtual_sink::PulseFilterType,
    pub if_offset_hz: f32,
    pub iq_samples: Vec<(f32, f32)>,
    pub status_message: String,
    pub spectrogram_state: crate::ui::spectrogram::SpectrogramState,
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
            target_duration_secs: 3.0,
            scheme: DigitalModScheme::Bpsk,
            baud_rate: 1200.0,
            sdr_sample_rate: 48_000,
            fsk_deviation: 1000.0,
            rrc_alpha: 0.35,
            use_rrc_filter: true,
            pulse_filter: crate::ui::virtual_sink::PulseFilterType::RootRaisedCosine,
            if_offset_hz: 0.0,
            iq_samples: Vec::new(),
            status_message: "Listo para modular datos digitales.".to_string(),
            spectrogram_state: crate::ui::spectrogram::SpectrogramState::default(),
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
                let is_psk = matches!(self.scheme, DigitalModScheme::Bpsk | DigitalModScheme::Qpsk);
                let digital_preset = crate::ui::virtual_sink::VsaSignalPreset {
                    sps: expected_sps.max(1),
                    filter_type: self.pulse_filter,
                    rrc_alpha: self.rrc_alpha,
                    filter_span: 6,
                    costas_pll_enabled: is_psk,
                    oqpsk_deoffset: false,
                    is_qpsk: matches!(self.scheme, DigitalModScheme::Qpsk),
                    name: match self.scheme {
                        DigitalModScheme::Bpsk => "BPSK",
                        DigitalModScheme::Qpsk => "QPSK",
                        DigitalModScheme::Fsk2 => "2-FSK",
                        DigitalModScheme::Fsk4 => "4-FSK",
                        DigitalModScheme::Ask4 => "4-ASK",
                        DigitalModScheme::Ook => "OOK",
                    },
                };
                self.transmission_state.virtual_sink.set_signal_preset(Some(digital_preset));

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
                            let bps = self.bits_per_symbol();
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Duración de emisión (s):");
                                if ui.add(egui::Slider::new(&mut self.target_duration_secs, 0.5..=30.0).step_by(0.5).suffix(" s")).changed() {
                                    let needed_bits = (self.target_duration_secs * self.baud_rate * bps as f32).round() as usize;
                                    self.repeat_count = (needed_bits / 8).max(1);
                                }
                                ui.add_space(8.0);
                                ui.label("Repeticiones:");
                                if ui.add(egui::Slider::new(&mut self.repeat_count, 1..=4096).logarithmic(true)).changed() {
                                    self.target_duration_secs = (self.repeat_count * 8) as f32 / (self.baud_rate * bps as f32);
                                }
                            });
                            let actual_dur = (self.repeat_count * 8) as f32 / (self.baud_rate * bps as f32);
                            ui.label(
                                RichText::new(format!(
                                    "Duración estimada: {:.2} s ({} bits / {} bytes a {:.0} baud)",
                                    actual_dur,
                                    self.repeat_count * 8,
                                    self.repeat_count,
                                    self.baud_rate
                                ))
                                .size(11.5)
                                .color(theme.text_secondary()),
                            );
                        }
                        DigitalSourceMode::Text => {
                            ui.label("Ingrese texto a transmitir:");
                            ui.text_edit_singleline(&mut self.text_input);
                            ui.add_space(6.0);
                            let bps = self.bits_per_symbol();
                            ui.horizontal(|ui| {
                                ui.label("Duración de emisión (s):");
                                ui.add(egui::Slider::new(&mut self.target_duration_secs, 0.5..=30.0).step_by(0.5).suffix(" s"));
                            });
                            let text_len = if self.text_input.is_empty() { 9 } else { self.text_input.len() };
                            let bits_per_text = text_len * 8;
                            let needed_bits = (self.target_duration_secs * self.baud_rate * bps as f32).round() as usize;
                            let reps = (needed_bits / bits_per_text.max(1)).max(1);
                            let actual_dur = (reps * bits_per_text) as f32 / (self.baud_rate * bps as f32);
                            ui.label(
                                RichText::new(format!(
                                    "Duración estimada: {:.2} s ({} repeticiones del texto en bucle, {} bits a {:.0} baud)",
                                    actual_dur,
                                    reps,
                                    reps * bits_per_text,
                                    self.baud_rate
                                ))
                                .size(11.5)
                                .color(theme.text_secondary()),
                            );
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
                                ui.add(egui::Slider::new(&mut self.synthetic_freq, 1.0..=500.0).suffix(" Hz"));
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Duración de emisión (s):");
                                ui.add(egui::Slider::new(&mut self.target_duration_secs, 0.5..=30.0).step_by(0.5).suffix(" s"));
                            });
                            let bps = self.bits_per_symbol();
                            let num_samples = (self.target_duration_secs * self.baud_rate * bps as f32).round() as usize;
                            ui.label(
                                RichText::new(format!(
                                    "Duración estimada: {:.2} s ({} bits generados a {:.0} baud)",
                                    self.target_duration_secs,
                                    num_samples,
                                    self.baud_rate
                                ))
                                .size(11.5)
                                .color(theme.text_secondary()),
                            );
                        }
                    }
                });

            ui.add_space(10.0);
            if crate::ui::components::button_primary(ui, theme, format!("Continuar a Parámetros de Modulación {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).clicked() {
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
                    let baud_resp = crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Velocidad de Símbolos (Baudios):",
                        egui::Slider::new(&mut self.baud_rate, 100.0..=19200.0).logarithmic(true),
                        None,
                    );
                    if baud_resp.changed() {
                        self.modulate_signal();
                    }

                    match self.scheme {
                        DigitalModScheme::Fsk2 | DigitalModScheme::Fsk4 => {
                            ui.add_space(6.0);
                            let fsk_resp = crate::ui::components::responsive_slider(
                                ui,
                                theme,
                                "Desviación de Frecuencia (Hz):",
                                egui::Slider::new(&mut self.fsk_deviation, 100.0..=10000.0),
                                None,
                            );
                            if fsk_resp.changed() {
                                self.modulate_signal();
                            }
                        }
                        DigitalModScheme::Bpsk | DigitalModScheme::Qpsk => {
                            ui.add_space(6.0);
                            let mut filter_changed = false;
                            crate::ui::components::responsive_field(ui, "Filtro Conformador:", theme, 420.0, |ui| {
                                egui::ComboBox::from_id_salt("digital_mod_pulse_filter_sel")
                                    .selected_text(self.pulse_filter.name())
                                    .show_ui(ui, |ui| {
                                        filter_changed |= ui.selectable_value(&mut self.pulse_filter, crate::ui::virtual_sink::PulseFilterType::RootRaisedCosine, crate::ui::virtual_sink::PulseFilterType::RootRaisedCosine.name()).changed();
                                        filter_changed |= ui.selectable_value(&mut self.pulse_filter, crate::ui::virtual_sink::PulseFilterType::RaisedCosine, crate::ui::virtual_sink::PulseFilterType::RaisedCosine.name()).changed();
                                        filter_changed |= ui.selectable_value(&mut self.pulse_filter, crate::ui::virtual_sink::PulseFilterType::HalfSine, crate::ui::virtual_sink::PulseFilterType::HalfSine.name()).changed();
                                        filter_changed |= ui.selectable_value(&mut self.pulse_filter, crate::ui::virtual_sink::PulseFilterType::Rectangular, crate::ui::virtual_sink::PulseFilterType::Rectangular.name()).changed();
                                        filter_changed |= ui.selectable_value(&mut self.pulse_filter, crate::ui::virtual_sink::PulseFilterType::None, crate::ui::virtual_sink::PulseFilterType::None.name()).changed();
                                    });
                            });

                            if filter_changed {
                                self.modulate_signal();
                            }

                            if self.pulse_filter == crate::ui::virtual_sink::PulseFilterType::RootRaisedCosine || self.pulse_filter == crate::ui::virtual_sink::PulseFilterType::RaisedCosine {
                                ui.add_space(6.0);
                                let rrc_resp = crate::ui::components::responsive_slider(
                                    ui,
                                    theme,
                                    "Roll-off Alpha (α):",
                                    egui::Slider::new(&mut self.rrc_alpha, 0.05..=1.0).step_by(0.05),
                                    None,
                                );
                                if rrc_resp.changed() {
                                    self.modulate_signal();
                                }
                            }
                        }
                        _ => {}
                    }

                    ui.add_space(4.0);
                    let bps = self.bits_per_symbol();
                    let bit_rate = self.baud_rate * bps as f32;
                    let bw_hz = match self.scheme {
                        DigitalModScheme::Fsk2 | DigitalModScheme::Fsk4 => {
                            2.0 * (self.fsk_deviation + self.baud_rate * 0.5)
                        }
                        _ => self.baud_rate * (1.0 + self.rrc_alpha),
                    };
                    ui.label(
                        RichText::new(format!("Tasa: {:.0} bps ({} bits/símb.) | BW ocupado aprox.: {:.0} Hz", bit_rate, bps, bw_hz))
                            .size(11.5)
                            .color(theme.text_secondary()),
                    );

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
                accordion_section(
                    ui,
                    theme,
                    "digital_mod_osc",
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
                    "digital_mod_spec",
                    AccordionOptions::new("Espectrograma / Cascada RF").default_open(false),
                    |ui| {
                        crate::ui::spectrogram::render_spectrogram_widget(
                            ui,
                            theme,
                            &mut self.spectrogram_state,
                            &self.iq_samples,
                            self.sdr_sample_rate,
                            "digital_mod",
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

    fn shape_psk_symbols(&self, symbols: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let sps = ((self.sdr_sample_rate as f32 / self.baud_rate as f32).round() as usize).max(1);
        let mut upsampled = Vec::with_capacity(symbols.len() * sps);
        for &(i, q) in symbols {
            upsampled.push((i, q));
            for _ in 1..sps {
                upsampled.push((0.0, 0.0));
            }
        }

        let filtered = if self.pulse_filter != crate::ui::virtual_sink::PulseFilterType::None {
            let taps = crate::ui::virtual_sink::design_pulse_filter(self.pulse_filter, sps, self.rrc_alpha, 6);
            crate::ui::virtual_sink::apply_fir_filter(&upsampled, &taps)
        } else {
            upsampled
        };

        if self.if_offset_hz.abs() > 1e-3 {
            let dt = 1.0 / self.sdr_sample_rate as f32;
            let omega = 2.0 * std::f32::consts::PI * self.if_offset_hz;
            filtered
                .into_iter()
                .enumerate()
                .map(|(n, (i, q))| {
                    let phase = omega * (n as f32) * dt;
                    let cos_p = phase.cos();
                    let sin_p = phase.sin();
                    (i * cos_p - q * sin_p, i * sin_p + q * cos_p)
                })
                .collect()
        } else {
            filtered
        }
    }

    pub fn bits_per_symbol(&self) -> usize {
        match self.scheme {
            DigitalModScheme::Ook | DigitalModScheme::Fsk2 | DigitalModScheme::Bpsk => 1,
            DigitalModScheme::Ask4 | DigitalModScheme::Fsk4 | DigitalModScheme::Qpsk => 2,
        }
    }

    pub fn modulate_signal(&mut self) {
        let bps = self.bits_per_symbol();
        let needed_bits = (self.target_duration_secs * self.baud_rate * bps as f32).round() as usize;

        let bits: Vec<u8> = match self.source_mode {
            DigitalSourceMode::DipSwitch => {
                let reps = (needed_bits / 8).max(self.repeat_count).max(1);
                let mut b = Vec::with_capacity(8 * reps);
                for _ in 0..reps {
                    for bit_idx in (0..8).rev() {
                        b.push((self.dip_byte >> bit_idx) & 1);
                    }
                }
                b
            }
            DigitalSourceMode::Text => {
                let text_bytes = if self.text_input.is_empty() {
                    "HELLO SDR ".as_bytes()
                } else {
                    self.text_input.as_bytes()
                };
                let bits_per_text = text_bytes.len() * 8;
                let reps = (needed_bits / bits_per_text.max(1)).max(1);
                let mut b = Vec::with_capacity(reps * bits_per_text);
                for _ in 0..reps {
                    for &byte in text_bytes {
                        for bit_idx in (0..8).rev() {
                            b.push((byte >> bit_idx) & 1);
                        }
                    }
                }
                b
            }
            DigitalSourceMode::SyntheticWaveform => {
                let duration = self.target_duration_secs.clamp(0.5, 30.0);
                let bit_rate = (self.baud_rate * bps as f32).max(1.0);
                let cfg = WaveformConfig {
                    frequency: self.synthetic_freq,
                    sample_rate: bit_rate as u32,
                    duration_secs: duration,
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
                let symbols = map_bits_to_bpsk(&bits);
                self.shape_psk_symbols(&symbols)
            }
            DigitalModScheme::Qpsk => {
                let symbols = map_bits_to_qpsk(&bits);
                self.shape_psk_symbols(&symbols)
            }
        };

        let duration = self.iq_samples.len() as f32 / self.sdr_sample_rate as f32;
        self.status_message = format!(
            "Modulada señal digital ({:?}, {:.0} baud, {:.2} s, {} muestras I/Q).",
            self.scheme, self.baud_rate, duration, self.iq_samples.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_digital_mod_multi_second_duration_synth() {
        let mut pipeline = DigitalModPipeline::default();
        pipeline.source_mode = DigitalSourceMode::SyntheticWaveform;
        pipeline.target_duration_secs = 4.0;
        pipeline.baud_rate = 1200.0;
        pipeline.sdr_sample_rate = 48_000;
        pipeline.scheme = DigitalModScheme::Bpsk;

        pipeline.modulate_signal();
        let expected_samples = (4.0 * 48_000.0) as usize;
        let diff = (pipeline.iq_samples.len() as isize - expected_samples as isize).abs();
        assert!(diff <= 40, "Expected ~{} samples for 4.0s, got {}", expected_samples, pipeline.iq_samples.len());
    }

    #[test]
    fn test_digital_mod_multi_second_duration_text() {
        let mut pipeline = DigitalModPipeline::default();
        pipeline.source_mode = DigitalSourceMode::Text;
        pipeline.text_input = "TEST".to_string();
        pipeline.target_duration_secs = 3.0;
        pipeline.baud_rate = 1200.0;
        pipeline.sdr_sample_rate = 48_000;
        pipeline.scheme = DigitalModScheme::Qpsk;

        pipeline.modulate_signal();
        assert!(!pipeline.iq_samples.is_empty());
        let duration = pipeline.iq_samples.len() as f32 / pipeline.sdr_sample_rate as f32;
        assert!(duration >= 2.5, "Duration should be at least 2.5s, got {:.2}s", duration);
    }

    #[test]
    fn test_digital_mod_multi_second_duration_dip() {
        let mut pipeline = DigitalModPipeline::default();
        pipeline.source_mode = DigitalSourceMode::DipSwitch;
        pipeline.target_duration_secs = 5.0;
        pipeline.baud_rate = 1200.0;
        pipeline.sdr_sample_rate = 48_000;
        pipeline.scheme = DigitalModScheme::Bpsk;

        pipeline.modulate_signal();
        let duration = pipeline.iq_samples.len() as f32 / pipeline.sdr_sample_rate as f32;
        assert!(duration >= 4.5, "DIP switch duration should be at least 4.5s, got {:.2}s", duration);
    }
}
