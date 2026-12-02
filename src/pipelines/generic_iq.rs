use crate::channel::ChannelEffectsState;
use crate::config::AppConfig;
use crate::export::formats::{read_iq_file, IqExportFormat};
use crate::sdr::SdrTransmissionController;
use crate::theme::AppTheme;
use crate::ui::channel_effects::render_channel_effects_tab;
use crate::ui::components::{accordion_section, info_card, step_bar, AccordionOptions};
use crate::ui::transmission::{render_transmission_tab, TransmissionTabState};
use egui::{Frame, RichText, Sense, Stroke, Ui, Vec2};
use std::sync::{Arc, Mutex};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenericIqProcessingMode {
    #[default]
    WithoutProcessing, // Sin procesamiento
    WithProcessing,    // Con procesamiento
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenericIqSourceTab {
    #[default]
    IqFile,
    GenerateSynthetic,
    ExternalSoftware,
}

pub struct GenericIqPipeline {
    pub current_step: usize,
    pub source_tab: GenericIqSourceTab,
    pub input_file_path: Option<PathBuf>,
    pub input_format: IqExportFormat,
    pub sample_rate: u32,
    pub raw_iq_samples: Vec<(f32, f32)>,
    pub processed_iq_samples: Vec<(f32, f32)>,
    pub processing_mode: GenericIqProcessingMode,
    pub async_file_receiver: Option<Arc<Mutex<Option<(String, Vec<u8>)>>>>,
    pub cached_file_bytes: Option<Vec<u8>>,
    pub synth_tone_freq_hz: f32,
    pub synth_duration_secs: f32,
    pub external_tool: crate::ui::iq_format_card::ExternalSoftwareTool,
    // Ajustes de procesamiento y limpieza I/Q
    pub gain_factor: f32,
    pub freq_shift_hz: f32,
    pub remove_dc: bool,
    pub invert_iq: bool,
    pub iq_balance_correction: bool,
    pub lpf_enabled: bool,
    pub lpf_cutoff_hz: f32,
    pub agc_enabled: bool,
    pub agc_target_level: f32,
    pub squelch_enabled: bool,
    pub squelch_threshold_db: f32,
    pub status_message: String,
    pub spectrogram_state: crate::ui::spectrogram::SpectrogramState,
    pub channel_effects_state: ChannelEffectsState,
    pub transmission_state: TransmissionTabState,
}

impl Default for GenericIqPipeline {
    fn default() -> Self {
        Self {
            current_step: 0,
            source_tab: GenericIqSourceTab::IqFile,
            input_file_path: None,
            input_format: IqExportFormat::WavIq16,
            sample_rate: 288_000,
            raw_iq_samples: Vec::new(),
            processed_iq_samples: Vec::new(),
            processing_mode: GenericIqProcessingMode::WithoutProcessing,
            async_file_receiver: None,
            cached_file_bytes: None,
            synth_tone_freq_hz: 10_000.0,
            synth_duration_secs: 2.0,
            external_tool: crate::ui::iq_format_card::ExternalSoftwareTool::Matlab,
            gain_factor: 1.0,
            freq_shift_hz: 0.0,
            remove_dc: true,
            invert_iq: false,
            iq_balance_correction: false,
            lpf_enabled: false,
            lpf_cutoff_hz: 75_000.0,
            agc_enabled: false,
            agc_target_level: 0.8,
            squelch_enabled: false,
            squelch_threshold_db: -55.0,
            status_message: "Listo para cargar archivo de muestras I/Q pregrabadas.".to_string(),
            spectrogram_state: crate::ui::spectrogram::SpectrogramState::default(),
            channel_effects_state: ChannelEffectsState::new_for_pipeline("generic_iq", 144.8),
            transmission_state: TransmissionTabState::default(),
        }
    }
}

impl GenericIqPipeline {
    pub fn release_heavy_memory(&mut self) {
        self.processed_iq_samples.clear();
        self.processed_iq_samples.shrink_to_fit();
        self.spectrogram_state.release_memory();
        self.channel_effects_state.release_memory();
        self.transmission_state.release_memory();
    }

    pub fn get_effective_iq(&self) -> &[(f32, f32)] {
        let base = if self.processing_mode == GenericIqProcessingMode::WithProcessing && !self.processed_iq_samples.is_empty() {
            &self.processed_iq_samples
        } else {
            &self.raw_iq_samples
        };
        crate::channel::select_effective_iq(
            self.channel_effects_state.active_tab,
            base,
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
            "Generic IQ (Gestor y Transmisor de Archivos I/Q)",
            "Permite cargar archivos de señal I/Q existentes en formatos estándar (WAV I/Q estéreo, RAW SC16 bladeRF, \
             RAW int8 HackRF, RAW float32), inspeccionar la envolvente en el osciloscopio y analizador de espectro, \
             aplicar corrección de DC/frecuencia, y transmitirlos directamente con SDR o convertirlos a otro formato.",
        );

        ui.add_space(8.0);
        step_bar(ui, theme, &mut self.current_step, "2. Procesamiento");

        match self.current_step {
            0 => self.render_step_source(ui, theme),
            1 => self.render_step_processing(ui, theme, config),
            2 => {
                let base = if self.processing_mode == GenericIqProcessingMode::WithProcessing && !self.processed_iq_samples.is_empty() {
                    &self.processed_iq_samples
                } else {
                    &self.raw_iq_samples
                };
                let mut next_step = false;
                render_channel_effects_tab(
                    ui,
                    theme,
                    config,
                    "generic_iq",
                    self.sample_rate,
                    144_800_000.0,
                    base,
                    &mut self.channel_effects_state,
                    || next_step = true,
                );
                if next_step {
                    self.current_step = 3;
                }
            }
            3 => {
                let base = if self.processing_mode == GenericIqProcessingMode::WithProcessing && !self.processed_iq_samples.is_empty() {
                    &self.processed_iq_samples
                } else {
                    &self.raw_iq_samples
                };
                let effective_iq = crate::channel::select_effective_iq(
                    self.channel_effects_state.active_tab,
                    base,
                    &self.channel_effects_state.processed_iq,
                );

                render_transmission_tab(
                    ui,
                    theme,
                    config,
                    "generic_iq",
                    144_800_000.0,
                    &mut self.transmission_state,
                    sdr_controller,
                    effective_iq,
                    self.sample_rate,
                );
            }
            _ => {}
        }
    }

    pub fn load_iq_bytes(&mut self, filename: &str, bytes: Vec<u8>) {
        self.cached_file_bytes = Some(bytes.clone());
        self.input_file_path = Some(PathBuf::from(filename));
        
        // Detección heurística por contenido / cabecera primero
        if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
            self.input_format = IqExportFormat::WavIq16;
        } else if bytes.len() >= 12 && &bytes[0..4] == b"RF64" && &bytes[8..12] == b"WAVE" {
            self.input_format = IqExportFormat::WavRf64;
        } else if let Some(ext) = std::path::Path::new(filename).extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("wav") {
                self.input_format = IqExportFormat::WavIq16;
            } else if ext.eq_ignore_ascii_case("rf64") {
                self.input_format = IqExportFormat::WavRf64;
            } else if ext.eq_ignore_ascii_case("sigmf-meta") || ext.eq_ignore_ascii_case("sigmf-data") {
                self.input_format = IqExportFormat::SigMf;
            } else if ext.eq_ignore_ascii_case("cu8") || ext.eq_ignore_ascii_case("u8") {
                self.input_format = IqExportFormat::RawCu8;
            } else if ext.eq_ignore_ascii_case("u16") || ext.eq_ignore_ascii_case("cu16") {
                self.input_format = IqExportFormat::RawCu16;
            } else if ext.eq_ignore_ascii_case("cs12") {
                self.input_format = IqExportFormat::RawCs12Packed;
            } else if ext.eq_ignore_ascii_case("sc16q11") {
                self.input_format = IqExportFormat::RawSc16Q11;
            } else if ext.eq_ignore_ascii_case("sc16") || ext.eq_ignore_ascii_case("cs16") {
                self.input_format = IqExportFormat::RawSc16Full;
            } else if ext.eq_ignore_ascii_case("cs24") {
                self.input_format = IqExportFormat::RawCs24;
            } else if ext.eq_ignore_ascii_case("cs32") {
                self.input_format = IqExportFormat::RawCs32;
            } else if ext.eq_ignore_ascii_case("cf16") {
                self.input_format = IqExportFormat::RawCf16;
            } else if ext.eq_ignore_ascii_case("grcomplex") || ext.eq_ignore_ascii_case("cfile") || ext.eq_ignore_ascii_case("fc32") {
                self.input_format = IqExportFormat::RawFloat32;
            } else if ext.eq_ignore_ascii_case("cf64") {
                self.input_format = IqExportFormat::RawCf64;
            } else if ext.eq_ignore_ascii_case("csv") {
                self.input_format = IqExportFormat::CsvIq;
            }
        }
        self.decode_cached_bytes();
    }

    pub fn decode_cached_bytes(&mut self) {
        let bytes = match &self.cached_file_bytes {
            Some(b) => b.as_slice(),
            None => return,
        };
        match crate::export::formats::read_iq_from_memory(bytes, self.input_format) {
            Ok((samples, detected_sr)) => {
                self.sample_rate = detected_sr;
                let count = samples.len();
                self.raw_iq_samples = samples;
                self.process_samples();
                self.status_message = format!(
                    "Archivo cargado exitosamente: {} muestras a {} Hz ({:.2} seg).",
                    count,
                    self.sample_rate,
                    count as f32 / self.sample_rate as f32
                );
            }
            Err(e) => {
                self.status_message = format!("Error al decodificar muestras I/Q como {}: {}", self.input_format.short_name(), e);
            }
        }
    }

    fn render_step_source(&mut self, ui: &mut Ui, theme: &AppTheme) {
        // Sondeo de archivo I/Q cargado asíncronamente
        let loaded_async = if let Some(ref rx) = self.async_file_receiver {
            rx.lock().ok().and_then(|mut guard| guard.take())
        } else {
            None
        };
        if let Some((name, bytes)) = loaded_async {
            self.async_file_receiver = None;
            self.load_iq_bytes(&name, bytes);
        }

        ui.vertical(|ui| {
            // 3 Subpestañas del Paso 1: Archivo I/Q, Generar I/Q Sintético, Generar en software externo
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Modo de Origen I/Q:").strong().size(13.5).color(theme.text_primary()));
                ui.add_space(8.0);

                let is_file = self.source_tab == GenericIqSourceTab::IqFile;
                let is_synth = self.source_tab == GenericIqSourceTab::GenerateSynthetic;
                let is_ext = self.source_tab == GenericIqSourceTab::ExternalSoftware;

                let file_label = format!("{} Archivo I/Q", crate::icons::ICON_FOLDER_OPEN.codepoint);
                let file_btn = egui::Button::new(
                    RichText::new(file_label)
                        .strong()
                        .color(if is_file { theme.on_accent_primary() } else { theme.text_primary() }),
                )
                .fill(if is_file { theme.accent_primary() } else { theme.active_pill() })
                .stroke(if is_file { Stroke::NONE } else { Stroke::new(1.0, theme.card_border()) })
                .corner_radius(14.0);
                if ui.add(file_btn).clicked() {
                    self.source_tab = GenericIqSourceTab::IqFile;
                }

                let synth_label = format!("{} Generar I/Q Sintético", crate::icons::ICON_TUNE.codepoint);
                let synth_btn = egui::Button::new(
                    RichText::new(synth_label)
                        .strong()
                        .color(if is_synth { theme.on_accent_primary() } else { theme.text_primary() }),
                )
                .fill(if is_synth { theme.accent_primary() } else { theme.active_pill() })
                .stroke(if is_synth { Stroke::NONE } else { Stroke::new(1.0, theme.card_border()) })
                .corner_radius(14.0);
                if ui.add(synth_btn).clicked() {
                    self.source_tab = GenericIqSourceTab::GenerateSynthetic;
                }

                let ext_label = format!("{} Generar en software externo", crate::icons::ICON_OPEN_IN_NEW.codepoint);
                let ext_btn = egui::Button::new(
                    RichText::new(ext_label)
                        .strong()
                        .color(if is_ext { theme.on_accent_primary() } else { theme.text_primary() }),
                )
                .fill(if is_ext { theme.accent_primary() } else { theme.active_pill() })
                .stroke(if is_ext { Stroke::NONE } else { Stroke::new(1.0, theme.card_border()) })
                .corner_radius(14.0);
                if ui.add(ext_btn).clicked() {
                    self.source_tab = GenericIqSourceTab::ExternalSoftware;
                }
            });

            ui.add_space(8.0);

            match self.source_tab {
                GenericIqSourceTab::IqFile => {
                    Frame::new()
                        .fill(theme.card_bg())
                        .stroke(Stroke::new(1.0_f32, theme.card_border()))
                        .corner_radius(8.0)
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Cargar Archivo de Muestras I/Q").strong().size(14.0).color(theme.accent_blue()));
                                ui.add_space(6.0);

                                ui.horizontal_wrapped(|ui| {
                                    let pick_label = format!(
                                        "{} Examinar Archivo I/Q...",
                                        crate::icons::ICON_FOLDER_OPEN.codepoint
                                    );
                                    let pick_btn = egui::Button::new(
                                        RichText::new(pick_label)
                                            .size(12.5)
                                            .strong()
                                            .color(theme.on_accent_primary()),
                                    )
                                    .fill(theme.accent_primary())
                                    .corner_radius(5.0);

                                    if ui.add(pick_btn).clicked() {
                                        let slot = Arc::new(Mutex::new(None));
                                        self.async_file_receiver = Some(slot.clone());
                                        crate::file_dialog::pick_file_with_filters_async(
                                            crate::file_dialog::IQ_FILE_FILTERS,
                                            move |res| {
                                                if let Ok(mut guard) = slot.lock() {
                                                    *guard = res;
                                                }
                                            },
                                        );
                                    }
                                });

                                ui.add_space(8.0);
                                if let Some(path) = &self.input_file_path {
                                    ui.label(RichText::new(format!("Archivo: {}", path.display())).monospace().size(12.0).color(theme.accent_green()));
                                }

                                ui.add_space(6.0);
                                crate::ui::iq_format_card::render_quick_origin_selector(ui, theme, &mut self.input_format);

                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Formato de origen:");
                                    egui::ComboBox::from_id_salt("iq_input_format_combo")
                                        .selected_text(self.input_format.short_name())
                                        .show_ui(ui, |ui| {
                                            for fmt in IqExportFormat::all() {
                                                if ui.selectable_value(&mut self.input_format, *fmt, fmt.short_name()).clicked() {
                                                    self.decode_cached_bytes();
                                                }
                                            }
                                        });

                                    ui.add_space(10.0);
                                    ui.label("Tasa de muestreo (Hz):");
                                    ui.add(egui::DragValue::new(&mut self.sample_rate).speed(1000).range(8_000..=20_000_000));
                                });

                                ui.add_space(8.0);
                                crate::ui::iq_format_card::render_iq_format_spec_card(ui, theme, self.input_format);

                                ui.add_space(8.0);
                                ui.label(RichText::new(&self.status_message).size(12.0).color(theme.text_secondary()));
                            });
                        });
                }
                GenericIqSourceTab::GenerateSynthetic => {
                    Frame::new()
                        .fill(theme.card_bg())
                        .stroke(Stroke::new(1.0_f32, theme.card_border()))
                        .corner_radius(8.0)
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Generar Tono Complejo I/Q Sintético").strong().size(14.0).color(theme.accent_blue()));
                                ui.label(RichText::new("Sintetiza una portadora compleja en cuadratura (e^{j 2pi f t}) para pruebas de laboratorio.").size(12.0).color(theme.text_secondary()));
                                ui.add_space(8.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Desplazamiento del Tono:");
                                    ui.add(egui::Slider::new(&mut self.synth_tone_freq_hz, -100_000.0..=100_000.0).step_by(1000.0).suffix(" Hz"));

                                    ui.add_space(10.0);
                                    ui.label("Duración:");
                                    ui.add(egui::Slider::new(&mut self.synth_duration_secs, 0.5..=10.0).step_by(0.5).suffix(" s"));

                                    ui.add_space(10.0);
                                    let gen_btn = egui::Button::new(
                                        RichText::new(format!("{} Generar Tono I/Q", crate::icons::ICON_TUNE.codepoint))
                                            .strong()
                                            .color(theme.on_accent_primary()),
                                    )
                                    .fill(theme.accent_primary())
                                    .corner_radius(5.0);
                                    if ui.add(gen_btn).clicked() {
                                        self.generate_synthetic_iq();
                                    }
                                });

                                ui.add_space(8.0);
                                ui.label(RichText::new(&self.status_message).size(12.0).color(theme.text_secondary()));
                            });
                        });
                }
                GenericIqSourceTab::ExternalSoftware => {
                    crate::ui::iq_format_card::render_external_software_guide(ui, theme, &mut self.external_tool);
                }
            }

            ui.add_space(10.0);
            if !self.raw_iq_samples.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    let next_label = format!(
                        "Continuar a Procesamiento (Opcional) {}",
                        crate::icons::ICON_ARROW_FORWARD.codepoint
                    );
                    if ui.button(RichText::new(next_label).strong()).clicked() {
                        self.process_samples();
                        self.current_step = 1;
                    }

                    let direct_label = format!(
                        "Ir Directo a Transmisión {}",
                        crate::icons::ICON_SETTINGS_INPUT_ANTENNA.codepoint
                    );
                    if ui.button(RichText::new(direct_label)).on_hover_text("Transmite el archivo I/Q original sin aplicar filtros ni efectos adicionales.").clicked() {
                        self.current_step = 3;
                    }
                });
            }
        });
    }

    fn render_step_processing(&mut self, ui: &mut Ui, theme: &AppTheme, config: &AppConfig) {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());

            // Selector segmentado de modo: Sin procesamiento vs Con procesamiento (Paridad visual con Paso 3)
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Modo de Procesamiento:")
                        .strong()
                        .size(13.5)
                        .color(theme.text_primary()),
                );
                ui.add_space(8.0);

                let is_without = self.processing_mode == GenericIqProcessingMode::WithoutProcessing;
                let is_with = self.processing_mode == GenericIqProcessingMode::WithProcessing;

                let without_btn = egui::Button::new(
                    RichText::new("  Sin procesamiento  ")
                        .size(13.0)
                        .strong()
                        .color(if is_without { theme.on_accent_primary() } else { theme.text_secondary() }),
                )
                .fill(if is_without { theme.accent_primary() } else { theme.card_bg() })
                .stroke(if is_without { Stroke::NONE } else { Stroke::new(1.0, theme.card_border()) })
                .corner_radius(16.0);

                if ui.add(without_btn).clicked() {
                    self.processing_mode = GenericIqProcessingMode::WithoutProcessing;
                }

                let with_btn = egui::Button::new(
                    RichText::new("  Con procesamiento  ")
                        .size(13.0)
                        .strong()
                        .color(if is_with { theme.on_accent_primary() } else { theme.text_secondary() }),
                )
                .fill(if is_with { theme.accent_primary() } else { theme.card_bg() })
                .stroke(if is_with { Stroke::NONE } else { Stroke::new(1.0, theme.card_border()) })
                .corner_radius(16.0);

                if ui.add(with_btn).clicked() {
                    self.processing_mode = GenericIqProcessingMode::WithProcessing;
                    if self.processed_iq_samples.is_empty() && !self.raw_iq_samples.is_empty() {
                        self.process_samples();
                    }
                }
            });

            ui.add_space(10.0);

            if self.processing_mode == GenericIqProcessingMode::WithoutProcessing {
                // Modo Sin Procesamiento (Transmisión Directa)
                Frame::new()
                    .fill(theme.card_bg())
                    .stroke(Stroke::new(1.0_f32, theme.card_border()))
                    .corner_radius(8.0)
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 5.0, theme.accent_blue());
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Modo Sin Procesamiento DSP (Transmisión Directa)")
                                        .strong()
                                        .size(14.0)
                                        .color(theme.text_primary()),
                                );
                            });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "Las muestras I/Q cargadas del archivo se transmiten o pasan a efectos de canal de forma directa en su formato original, sin alterar amplitud, frecuencia, ni aplicar filtros.",
                                )
                                .size(12.5)
                                .color(theme.text_secondary()),
                            );
                            ui.add_space(8.0);
                            ui.label(RichText::new("¿Cuándo utilizar este modo?").strong().size(12.0));
                            ui.label(RichText::new("• Archivos I/Q ya pre-filtrados o calibrados en software externo (SDR#, GNU Radio, GQRX).").size(11.5).color(theme.text_secondary()));
                            ui.label(RichText::new("• Inspección pura y transmisión de capturas sin alterar el espectro ni las decisiones de símbolo.").size(11.5).color(theme.text_secondary()));
                            ui.label(RichText::new("• Máximo rendimiento computacional y fidelidad a la señal grabada al omitir etapas de filtrado.").size(11.5).color(theme.text_secondary()));
                        });
                    });

                ui.add_space(12.0);
                if !self.raw_iq_samples.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        let next_label = format!("Continuar a Efectos de Canal {}", crate::icons::ICON_ARROW_FORWARD.codepoint);
                        if ui.button(RichText::new(next_label).strong()).clicked() {
                            self.current_step = 2;
                        }

                        let skip_label = format!("Omitir a Transmisión {}", crate::icons::ICON_SETTINGS_INPUT_ANTENNA.codepoint);
                        if ui.button(RichText::new(skip_label)).on_hover_text("Pasa directamente a la transmisión con SDR sin aplicar efectos de canal.").clicked() {
                            self.current_step = 3;
                        }
                    });
                }
            } else {
                // Modo Con Procesamiento DSP
                info_card(
                    ui,
                    theme,
                    "Acondicionamiento y Procesamiento DSP de Señales I/Q",
                    "Permite limpiar el ruido de canal, compensar imperfecciones analógicas del receptor SDR \
                     (como la fuga del oscilador local / pico DC y desbalance en cuadratura) y ajustar la frecuencia \
                     para analizar la constelación digital (BPSK, QPSK, OQPSK, QAM) y mediciones RF en el instrumento virtual.",
                );

                ui.add_space(10.0);

            // ========================================================
            // SECCIÓN 1: ACONDICIONAMIENTO BÁSICO, FRECUENCIA Y GANANCIA
            // ========================================================
            accordion_section(
                ui,
                theme,
                "generic_iq_params_basic",
                AccordionOptions::new("1. Acondicionamiento Básico, Frecuencia y Ganancia").default_open(true),
                |ui| {
                    ui.label(
                        RichText::new(
                            "Ajusta el rango dinámico de las muestras complejas I/Q, traslada portadoras desplazadas al centro en 0 Hz \
                             y corrige defectos habituales al capturar con receptores SDR de conversión directa.",
                        )
                        .size(11.5)
                        .color(theme.text_secondary()),
                    );
                    ui.add_space(8.0);

                    // Factor de escala
                    let gain_resp = crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Factor de Escala / Ganancia:",
                        egui::Slider::new(&mut self.gain_factor, 0.1..=5.0).text("x"),
                        None,
                    );
                    if gain_resp.changed() {
                        self.process_samples();
                    }
                    ui.label(
                        RichText::new("Multiplica la amplitud I/Q. Útil para normalizar grabaciones atenuadas (ej. enteros int8 de HackRF) sin alterar la fase.")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );

                    ui.add_space(6.0);

                    // Desplazamiento de Frecuencia
                    let shift_resp = crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Desplazamiento de Frecuencia (Shift Hz):",
                        egui::Slider::new(&mut self.freq_shift_hz, -100_000.0..=100_000.0).suffix(" Hz"),
                        None,
                    );
                    if shift_resp.changed() {
                        self.process_samples();
                    }
                    ui.label(
                        RichText::new("Aplica una mezcla compleja s(t)·e^(j2πΔft) para centrar portadoras fuera de sintonía o trasladar una FI a 0 Hz (DC).")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );

                    ui.add_space(6.0);

                    // Tasa de Muestreo SDR
                    crate::ui::components::responsive_field(ui, "Tasa de Muestreo SDR I/Q:", theme, 430.0, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            egui::ComboBox::from_id_salt("generic_iq_sdr_rate_combo")
                                .selected_text(format!("{} Sps ({} kHz)", self.sample_rate, self.sample_rate / 1000))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.sample_rate, 100_000, "100 kHz");
                                    ui.selectable_value(&mut self.sample_rate, 250_000, "250 kHz");
                                    ui.selectable_value(&mut self.sample_rate, 288_000, "288 kHz (Meteor LRPT)");
                                    ui.selectable_value(&mut self.sample_rate, 500_000, "500 kHz");
                                    ui.selectable_value(&mut self.sample_rate, 1_000_000, "1.0 MHz");
                                    ui.selectable_value(&mut self.sample_rate, 2_000_000, "2.0 MHz");
                                    ui.selectable_value(&mut self.sample_rate, 2_400_000, "2.4 MHz");
                                    ui.selectable_value(&mut self.sample_rate, 8_000_000, "8.0 MHz");
                                });
                            ui.add(egui::DragValue::new(&mut self.sample_rate).speed(1000).range(8_000..=20_000_000).suffix(" Hz"));
                        });
                    });
                    let nyquist_khz = (self.sample_rate / 2) as f32 / 1000.0;
                    ui.label(
                        RichText::new(format!("Base temporal Fs: determina la escala del osciloscopio y el ancho de banda analizable (Criterio de Nyquist: ±{:.1} kHz).", nyquist_khz))
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );

                    ui.add_space(8.0);

                    // DC Offset e Inversión Espectral
                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut self.remove_dc, RichText::new("Eliminar componente continua (DC Offset)").strong()).changed() {
                            self.process_samples();
                        }
                    });
                    ui.label(
                        RichText::new("Resta la media μ_I y μ_Q. Suprime el pico central en 0 Hz provocado por la fuga del Oscilador Local (LO Leakage) del SDR.")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );

                    ui.add_space(4.0);

                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut self.invert_iq, RichText::new("Invertir Espectro (Invert I/Q / Conjugate: I - jQ)").strong()).changed() {
                            self.process_samples();
                        }
                    });
                    ui.label(
                        RichText::new("Invierte el signo del canal Q. Corrige grabaciones capturadas con inyección de oscilador local alta o cableado en cuadratura invertido.")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );
                },
            );

            ui.add_space(8.0);

            // ========================================================
            // SECCIÓN 2: FILTROS Y SUPRESIÓN DE RUIDO (DENOISING)
            // ========================================================
            accordion_section(
                ui,
                theme,
                "generic_iq_params_filtering",
                AccordionOptions::new("2. Filtros y Supresión de Ruido (Denoising)").default_open(true),
                |ui| {
                    ui.label(
                        RichText::new(
                            "Elimina el ruido térmico fuera de la banda útil y silencia pausas en la transmisión para obtener nubes de constelación \
                             nítidas y mediciones precisas de SNR.",
                        )
                        .size(11.5)
                        .color(theme.text_secondary()),
                    );
                    ui.add_space(8.0);

                    // Filtro Pasa-Bajos FIR
                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut self.lpf_enabled, RichText::new("Activar Filtro Pasa-Bajos FIR (Ventana de Hann)").strong()).changed() {
                            self.process_samples();
                        }
                        if self.lpf_enabled {
                            ui.label("Frecuencia de Corte:");
                            let max_cutoff = (self.sample_rate / 2).saturating_sub(1000) as f32;
                            if ui.add(egui::Slider::new(&mut self.lpf_cutoff_hz, 1_000.0..=max_cutoff).suffix(" Hz")).changed() {
                                self.process_samples();
                            }
                        }
                    });
                    ui.label(
                        RichText::new("Filtro digital FIR de fase lineal (31 coeficientes). Atenúa el ruido térmico y las emisiones adyacentes sin distorsionar la fase.")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );

                    ui.add_space(6.0);

                    // Squelch / Supresor de Ruido
                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut self.squelch_enabled, RichText::new("Activar Squelch / Supresor de Ruido").strong()).changed() {
                            self.process_samples();
                        }
                        if self.squelch_enabled {
                            ui.label("Umbral de Silencio:");
                            if ui.add(egui::Slider::new(&mut self.squelch_threshold_db, -80.0..=-20.0).suffix(" dBFS")).changed() {
                                self.process_samples();
                            }
                        }
                    });
                    ui.label(
                        RichText::new("Pone a cero (0, 0) las muestras cuya potencia instantánea cae por debajo del umbral, silenciando el canal durante pausas.")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );
                },
            );

            ui.add_space(8.0);

            // ========================================================
            // SECCIÓN 3: CORRECCIÓN DE HARDWARE Y BALANCE I/Q
            // ========================================================
            accordion_section(
                ui,
                theme,
                "generic_iq_params_balance",
                AccordionOptions::new("3. Corrección de Hardware y Balance I/Q").default_open(true),
                |ui| {
                    ui.label(
                        RichText::new(
                            "Calibra y compensa imperfecciones físicas de los demoduladores de cuadratura analógicos del receptor SDR.",
                        )
                        .size(11.5)
                        .color(theme.text_secondary()),
                    );
                    ui.add_space(8.0);

                    // Gram-Schmidt Balance Correction
                    if ui.checkbox(&mut self.iq_balance_correction, RichText::new("Corrección de Desbalance de Ganancia y Ortogonalidad I/Q (Gram-Schmidt)").strong()).changed() {
                        self.process_samples();
                    }
                    ui.label(
                        RichText::new("Estima la diferencia de ganancia y el error de desfase entre los canales I y Q. Restaura la simetría circular de la constelación y suprime señales imagen.")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );

                    ui.add_space(6.0);

                    // AGC
                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut self.agc_enabled, RichText::new("Control Automático de Ganancia (AGC)").strong()).changed() {
                            self.process_samples();
                        }
                        if self.agc_enabled {
                            ui.label("Nivel Objetivo:");
                            if ui.add(egui::Slider::new(&mut self.agc_target_level, 0.2..=1.0)).changed() {
                                self.process_samples();
                            }
                        }
                    });
                    ui.label(
                        RichText::new("Normaliza dinámicamente la envolvente a un valor constante para que los puntos de la constelación coincidan con las fronteras de decisión estándar.")
                            .size(11.0)
                            .color(theme.text_secondary()),
                    );
                },
            );

            ui.add_space(10.0);

            // Barra de acciones y estado
            ui.horizontal_wrapped(|ui| {
                let apply_btn = egui::Button::new(
                    RichText::new(format!("{} Aplicar Procesamiento", crate::icons::ICON_TUNE.codepoint))
                        .strong()
                        .color(theme.on_accent_primary()),
                )
                .fill(theme.accent_primary())
                .corner_radius(6.0);

                if ui.add(apply_btn).clicked() {
                    self.process_samples();
                }

                if !self.raw_iq_samples.is_empty() {
                    let next_label = format!("Continuar a Efectos de Canal {}", crate::icons::ICON_ARROW_FORWARD.codepoint);
                    if ui.button(RichText::new(next_label).strong()).clicked() {
                        self.current_step = 2;
                    }

                    let skip_label = format!("Omitir a Transmisión {}", crate::icons::ICON_SETTINGS_INPUT_ANTENNA.codepoint);
                    if ui.button(RichText::new(skip_label)).on_hover_text("Pasa directamente a la transmisión con SDR sin aplicar efectos de canal.").clicked() {
                        self.current_step = 3;
                    }
                }
            });

                ui.add_space(6.0);
                ui.label(RichText::new(&self.status_message).size(12.0).color(theme.text_secondary()));
            }

            let active_samples = if self.processing_mode == GenericIqProcessingMode::WithProcessing && !self.processed_iq_samples.is_empty() {
                &self.processed_iq_samples
            } else {
                &self.raw_iq_samples
            };

            if !active_samples.is_empty() {
                ui.add_space(10.0);
                accordion_section(
                    ui,
                    theme,
                    "generic_iq_osc",
                    AccordionOptions::new("Osciloscopio I/Q (Dominio del Tiempo)").default_open(false),
                    |ui| {
                        crate::ui::spectrum::render_signal_visualizer(
                            ui,
                            theme,
                            active_samples,
                            self.sample_rate,
                        );
                    },
                );

                ui.add_space(8.0);
                accordion_section(
                    ui,
                    theme,
                    "generic_iq_spec",
                    AccordionOptions::new("Espectrograma / Cascada RF").default_open(false),
                    |ui| {
                        let out_dir = config.get_pipeline_dir("generic_iq");
                        crate::ui::spectrogram::render_spectrogram_widget(
                            ui,
                            theme,
                            &mut self.spectrogram_state,
                            active_samples,
                            self.sample_rate,
                            "generic_iq",
                            Some(&out_dir),
                        );
                    },
                );
            }
        });
    }

    #[allow(dead_code)]
    fn load_selected_file(&mut self) {
        if self.cached_file_bytes.is_some() {
            self.decode_cached_bytes();
        } else if let Some(path) = &self.input_file_path {
            match read_iq_file(path, self.input_format) {
                Ok((samples, detected_sr)) => {
                    self.sample_rate = detected_sr;
                    let count = samples.len();
                    self.raw_iq_samples = samples;
                    self.process_samples();
                    self.status_message = format!(
                        "Archivo cargado exitosamente: {} muestras a {} Hz ({:.2} seg).",
                        count,
                        self.sample_rate,
                        count as f32 / self.sample_rate as f32
                    );
                }
                Err(e) => {
                    self.status_message = format!("Error al cargar archivo I/Q: {}", e);
                }
            }
        }
    }

    fn generate_synthetic_iq(&mut self) {
        let sr = self.sample_rate;
        let duration = self.synth_duration_secs.clamp(0.5, 60.0);
        let freq = self.synth_tone_freq_hz;
        let count = (sr as f32 * duration) as usize;
        let mut samples = Vec::with_capacity(count);

        for n in 0..count {
            let t = n as f32 / sr as f32;
            let phase = 2.0 * std::f32::consts::PI * freq * t;
            let i = phase.cos() * 0.7;
            let q = phase.sin() * 0.7;
            samples.push((i, q));
        }

        self.input_file_path = Some(PathBuf::from(format!("Sintético (Portadora compleja {:.0} Hz)", freq)));
        self.cached_file_bytes = None;
        self.raw_iq_samples = samples;
        self.process_samples();
        self.status_message = format!("Generadas {} muestras I/Q de tono sintético ({:.0} Hz, {:.1} s).", count, freq, duration);
    }

    fn process_samples(&mut self) {
        if self.raw_iq_samples.is_empty() {
            self.processed_iq_samples.clear();
            return;
        }

        let total = self.raw_iq_samples.len();

        // 1. Cancelación de DC Offset
        let mut dc_i = 0.0f32;
        let mut dc_q = 0.0f32;
        if self.remove_dc {
            let count = total as f32;
            let sum_i: f32 = self.raw_iq_samples.iter().map(|s| s.0).sum();
            let sum_q: f32 = self.raw_iq_samples.iter().map(|s| s.1).sum();
            dc_i = sum_i / count;
            dc_q = sum_q / count;
        }

        // 2. Extracción base con DC offset removido
        let mut samples: Vec<(f32, f32)> = self.raw_iq_samples
            .iter()
            .map(|&(r_i, r_q)| (r_i - dc_i, r_q - dc_q))
            .collect();

        // 3. Inversión Espectral (Invert I/Q / Conjugate)
        if self.invert_iq {
            for s in &mut samples {
                s.1 = -s.1;
            }
        }

        // 4. Corrección de Desbalance de Ganancia y Ortogonalidad I/Q
        if self.iq_balance_correction && total > 64 {
            let p_i: f32 = samples.iter().map(|s| s.0 * s.0).sum::<f32>() / (total as f32);
            let p_q: f32 = samples.iter().map(|s| s.1 * s.1).sum::<f32>() / (total as f32);
            let p_iq: f32 = samples.iter().map(|s| s.0 * s.1).sum::<f32>() / (total as f32);

            if p_i > 1e-9 && p_q > 1e-9 {
                let gain_ratio = (p_i / p_q).sqrt();
                let sin_phi = (p_iq / (p_i * p_q).sqrt()).clamp(-0.95, 0.95);
                let cos_phi = (1.0 - sin_phi * sin_phi).sqrt().max(0.01);

                for s in &mut samples {
                    let i = s.0;
                    let q = s.1;
                    // Corrección ortogonal Gram-Schmidt con compensación de ganancia
                    let q_ortho = (q - i * sin_phi) / cos_phi * gain_ratio;
                    s.1 = q_ortho;
                }
            }
        }

        // 5. Filtro FIR Pasa-Bajos (Denoising fuera de banda)
        if self.lpf_enabled {
            let taps = design_fir_lpf(self.lpf_cutoff_hz, self.sample_rate as f32, 31);
            apply_fir_filter(&mut samples, &taps);
        }

        // 6. Desplazamiento de Frecuencia (Frequency Shift)
        if self.freq_shift_hz.abs() > 0.01 {
            let shift_angular = 2.0 * std::f32::consts::PI * self.freq_shift_hz / (self.sample_rate as f32);
            for (idx, s) in samples.iter_mut().enumerate() {
                let angle = shift_angular * (idx as f32);
                let (sin_val, cos_val) = angle.sin_cos();
                let rot_i = s.0 * cos_val - s.1 * sin_val;
                let rot_q = s.0 * sin_val + s.1 * cos_val;
                s.0 = rot_i;
                s.1 = rot_q;
            }
        }

        // 7. Supresor de Ruido / Squelch
        if self.squelch_enabled {
            let thresh = 10.0f32.powf(self.squelch_threshold_db / 20.0);
            let thresh_sq = thresh * thresh;
            for s in &mut samples {
                let mag_sq = s.0 * s.0 + s.1 * s.1;
                if mag_sq < thresh_sq {
                    s.0 = 0.0;
                    s.1 = 0.0;
                }
            }
        }

        // 8. Control Automático de Ganancia (AGC) o Factor de Escala Manual
        if self.agc_enabled {
            let max_mag = samples.iter().map(|s| (s.0 * s.0 + s.1 * s.1).sqrt()).fold(0.0f32, f32::max);
            if max_mag > 1e-6 {
                let scale = (self.agc_target_level / max_mag).clamp(0.01, 100.0);
                for s in &mut samples {
                    s.0 = (s.0 * scale).clamp(-1.0, 1.0);
                    s.1 = (s.1 * scale).clamp(-1.0, 1.0);
                }
            }
        } else {
            for s in &mut samples {
                s.0 = (s.0 * self.gain_factor).clamp(-1.0, 1.0);
                s.1 = (s.1 * self.gain_factor).clamp(-1.0, 1.0);
            }
        }

        self.processed_iq_samples = samples;
        self.channel_effects_state.is_dirty = true;
        self.channel_effects_state.processed_iq.clear();

        let mut flags = Vec::new();
        if self.remove_dc { flags.push("DC"); }
        if self.invert_iq { flags.push("Invert-Q"); }
        if self.iq_balance_correction { flags.push("I/Q-Balance"); }
        if self.lpf_enabled { flags.push("FIR-LPF"); }
        if self.freq_shift_hz.abs() > 0.01 { flags.push("Shift"); }
        if self.squelch_enabled { flags.push("Squelch"); }
        if self.agc_enabled { flags.push("AGC"); } else { flags.push("Gain"); }

        self.status_message = format!(
            "Procesamiento aplicado [{}]: {} muestras listas a {} Hz.",
            flags.join(", "),
            self.processed_iq_samples.len(),
            self.sample_rate
        );
    }
}

/// Diseña coeficientes de un filtro FIR Pasa-Bajos simétrico con ventana de Hann
fn design_fir_lpf(cutoff_hz: f32, sample_rate: f32, num_taps: usize) -> Vec<f32> {
    let mut taps = vec![0.0f32; num_taps];
    let fc = (cutoff_hz / sample_rate).clamp(0.001, 0.499);
    let m = (num_taps - 1) as f32 / 2.0;

    for k in 0..num_taps {
        let n = k as f32 - m;
        let sinc = if n.abs() < 1e-6 {
            2.0 * fc
        } else {
            (2.0 * std::f32::consts::PI * fc * n).sin() / (std::f32::consts::PI * n)
        };
        // Ventana de Hann
        let window = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * k as f32 / (num_taps - 1) as f32).cos());
        taps[k] = sinc * window;
    }

    let sum: f32 = taps.iter().sum();
    if sum.abs() > 1e-6 {
        for t in &mut taps {
            *t /= sum;
        }
    }
    taps
}

/// Aplica convolución FIR a las muestras I y Q
fn apply_fir_filter(samples: &mut [(f32, f32)], taps: &[f32]) {
    if taps.is_empty() || samples.is_empty() {
        return;
    }
    let n_taps = taps.len();
    let half_taps = n_taps / 2;
    let n = samples.len();
    let mut filtered = Vec::with_capacity(n);

    for i in 0..n {
        let mut acc_i = 0.0f32;
        let mut acc_q = 0.0f32;
        for (k, &tap) in taps.iter().enumerate() {
            let sample_idx = (i + n + k).saturating_sub(half_taps) % n;
            acc_i += samples[sample_idx].0 * tap;
            acc_q += samples[sample_idx].1 * tap;
        }
        filtered.push((acc_i, acc_q));
    }
    samples.copy_from_slice(&filtered);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generic_iq_cached_bytes_format_change() {
        let mut pipeline = GenericIqPipeline::default();
        let samples: Vec<(f32, f32)> = vec![(0.5, -0.5), (0.2, -0.8)];
        let bytes = iq_files::write_iq_memory(&samples, 288_000, IqExportFormat::RawSc16Full).unwrap();

        // Inicialmente carga con extensión no unívoca (.dat) usando el formato inicial (RawSc16Q11)
        pipeline.input_format = IqExportFormat::RawSc16Q11;
        pipeline.load_iq_bytes("custom_signal.dat", bytes);
        assert_eq!(pipeline.raw_iq_samples.len(), 2);
        assert_eq!(pipeline.input_format, IqExportFormat::RawSc16Q11);

        // Cambiar formato en caliente a RawSc16Full usando la caché de bytes en memoria
        pipeline.input_format = IqExportFormat::RawSc16Full;
        pipeline.load_selected_file();
        assert_eq!(pipeline.raw_iq_samples.len(), 2);
        assert!((pipeline.raw_iq_samples[0].0 - 0.5).abs() < 0.001);
        assert!((pipeline.raw_iq_samples[0].1 - (-0.5)).abs() < 0.001);
    }

    #[test]
    fn test_generic_iq_unconventional_extension_detection() {
        let mut pipeline = GenericIqPipeline::default();
        let samples: Vec<(f32, f32)> = vec![(0.25, -0.25)];
        let bytes = iq_files::write_iq_memory(&samples, 288_000, IqExportFormat::RawSc16Q11).unwrap();

        pipeline.load_iq_bytes("capture_meteor.sc16q11", bytes);
        assert_eq!(pipeline.input_format, IqExportFormat::RawSc16Q11);
        assert_eq!(pipeline.raw_iq_samples.len(), 1);
        assert!((pipeline.raw_iq_samples[0].0 - 0.25).abs() < 0.002);
    }
}
