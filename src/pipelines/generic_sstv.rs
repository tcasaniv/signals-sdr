use crate::channel::ChannelEffectsState;
use crate::config::AppConfig;
use crate::sdr::SdrTransmissionController;
use crate::theme::AppTheme;
use crate::ui::channel_effects::render_channel_effects_tab;
use crate::ui::components::{accordion_section, image_input_card, info_card, intermediate_preview_card, step_bar, AccordionOptions, ChannelColor, ImageSlot};
use crate::ui::spectrum::render_audio_waveform_i16;
use crate::ui::transmission::{render_transmission_tab, TransmissionTabState};
use egui::{Color32, Frame, RichText, Stroke, Ui, Vec2};
use fm_modulator::fm_modulate;
use image::{DynamicImage, RgbImage};
use sstv_encoder::{encode_sstv, Mode};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GenericSstvAsyncPhase {
    Phase2EncodeAudio,
    Phase3ModulateFm,
    AllPhases,
}

pub enum GenericSstvTaskOutput {
    Phase2 {
        samples: Vec<i16>,
        bytes_wav: Option<Vec<u8>>,
        path: PathBuf,
    },
    Phase3 {
        iq: Vec<(f32, f32)>,
    },
    AllPhases {
        samples: Vec<i16>,
        bytes_wav: Option<Vec<u8>>,
        path: Option<PathBuf>,
        iq: Vec<(f32, f32)>,
    },
}

pub struct GenericSstvPipeline {
    pub current_step: usize,
    pub img: ImageSlot,
    pub selected_mode: Mode,
    pub preprocessed_dynamic: Option<DynamicImage>,
    pub preprocessed_color: Option<egui::ColorImage>,
    pub path_preprocessed: Option<PathBuf>,
    pub bytes_preprocessed: Option<Vec<u8>>,
    pub fm_deviation_hz: f32,
    pub audio_samples: Option<Vec<i16>>,
    pub audio_wav_path: Option<PathBuf>,
    pub bytes_wav: Option<Vec<u8>>,
    pub audio_player: crate::ui::audio_player::AudioPlayerWidget,
    pub is_playing_audio: bool,
    #[cfg(target_arch = "wasm32")]
    pub active_audio_blob_url: Option<String>,
    pub iq_samples: Vec<(f32, f32)>,
    pub active_async_phase: Option<GenericSstvAsyncPhase>,
    pub task_thread_result: Option<std::sync::Arc<std::sync::Mutex<Option<GenericSstvTaskOutput>>>>,
    pub status_message: String,
    pub spectrogram_state: crate::ui::spectrogram::SpectrogramState,
    pub channel_effects_state: ChannelEffectsState,
    pub sdr_sample_rate: u32,
    pub transmission_state: TransmissionTabState,
    pub image_modal: crate::ui::image_modal::ImageViewerModal,
    pub output_files_modal: crate::ui::output_files_modal::OutputFilesModal,
}

impl Default for GenericSstvPipeline {
    fn default() -> Self {
        Self {
            current_step: 0,
            img: ImageSlot::new(),
            selected_mode: Mode::Martin1,
            preprocessed_dynamic: None,
            preprocessed_color: None,
            path_preprocessed: None,
            bytes_preprocessed: None,
            fm_deviation_hz: 5_000.0,
            audio_samples: None,
            audio_wav_path: None,
            bytes_wav: None,
            audio_player: crate::ui::audio_player::AudioPlayerWidget::new(),
            is_playing_audio: false,
            #[cfg(target_arch = "wasm32")]
            active_audio_blob_url: None,
            iq_samples: Vec::new(),
            active_async_phase: None,
            task_thread_result: None,
            status_message: "Listo para seleccionar imagen para modulación SSTV multiprotocolo.".to_string(),
            spectrogram_state: crate::ui::spectrogram::SpectrogramState::default(),
            channel_effects_state: ChannelEffectsState::new_for_pipeline("generic_sstv", 14.23),
            sdr_sample_rate: 48_000,
            transmission_state: TransmissionTabState::default(),
            image_modal: crate::ui::image_modal::ImageViewerModal::new(),
            output_files_modal: crate::ui::output_files_modal::OutputFilesModal::new(),
        }
    }
}

impl GenericSstvPipeline {
    pub fn release_heavy_memory(&mut self) {
        self.iq_samples.clear();
        self.iq_samples.shrink_to_fit();
        self.spectrogram_state.release_memory();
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
        // Verificar si la ejecución asíncrona en segundo plano de Generic SSTV finalizó
        if self.active_async_phase.is_some() {
            let mut finished = false;
            if let Some(ref res_arc) = self.task_thread_result {
                if let Ok(mut guard) = res_arc.try_lock() {
                    if let Some(output) = guard.take() {
                        let (name, res, _) = Self::mode_info_label(self.selected_mode);
                        match output {
                            GenericSstvTaskOutput::Phase2 { samples, bytes_wav, path } => {
                                self.audio_samples = Some(samples);
                                self.bytes_wav = bytes_wav.clone();
                                self.audio_wav_path = Some(path);
                                if let Some(ref b) = bytes_wav {
                                    self.audio_player.load_bytes("audio_generic_sstv.wav", b.clone());
                                    self.output_files_modal.push_file(crate::ui::output_files_modal::OutputFile::audio(
                                        "audio_generic_sstv.wav",
                                        b.clone(),
                                        format!("Audio SSTV ({:?}, 48 kHz)", self.selected_mode),
                                    ));
                                }
                                self.status_message = format!(
                                    "Fase 2 completada: Audio SSTV codificado en modo {} ({}) (WAV guardado a 48 kHz).",
                                    name,
                                    res
                                );
                            }
                            GenericSstvTaskOutput::Phase3 { iq } => {
                                self.iq_samples = iq;
                                self.channel_effects_state.is_dirty = true;
                                self.channel_effects_state.processed_iq.clear();
                                self.status_message = format!(
                                    "Fase 3 completada: Señal FM RF modulada a {} kHz ({} muestras complejas, Delta f = {:.1} kHz).",
                                    self.sdr_sample_rate / 1000,
                                    self.iq_samples.len(),
                                    self.fm_deviation_hz / 1000.0
                                );
                            }
                            GenericSstvTaskOutput::AllPhases { samples, bytes_wav, path, iq } => {
                                self.audio_samples = Some(samples);
                                self.bytes_wav = bytes_wav.clone();
                                self.audio_wav_path = path;
                                if let Some(ref b) = bytes_wav {
                                    self.audio_player.load_bytes("audio_generic_sstv.wav", b.clone());
                                    self.output_files_modal.push_file(crate::ui::output_files_modal::OutputFile::audio(
                                        "audio_generic_sstv.wav",
                                        b.clone(),
                                        format!("Audio SSTV ({:?}, 48 kHz)", self.selected_mode),
                                    ));
                                }
                                self.iq_samples = iq;
                                self.channel_effects_state.is_dirty = true;
                                self.channel_effects_state.processed_iq.clear();
                                self.status_message = format!(
                                    "Codificación completa SSTV generada con éxito ({} muestras I/Q a {} kHz).",
                                    self.iq_samples.len(),
                                    self.sdr_sample_rate / 1000
                                );
                            }
                        }
                        finished = true;
                    }
                }
            }
            if finished {
                self.active_async_phase = None;
                self.task_thread_result = None;
            }
        }

        ui.vertical(|ui| {
            info_card(
                ui,
                theme,
                "Generic SSTV (Televisión de Barrido Lento Multiprotocolo)",
                "Generador de señales SSTV para todos los estándares analógicos de radioaficionados: Martin, Scottie, \
                 Robot, PD y B/W. La imagen se remuestrea a la resolución nativa del modo, se sintetizan los tonos de \
                 sincronismo (1200 Hz), porche (1500 Hz) y luminancia/crominancia (1500 - 2300 Hz) con cabecera VIS y finalmente se modulan en FM.",
            );

            ui.add_space(8.0);
            step_bar(ui, theme, &mut self.current_step, "2. Codificar");

            match self.current_step {
                0 => self.render_step_source(ui, theme),
                1 => self.render_step_encode(ui, theme, config),
                2 => {
                    let mut next_step = false;
                    render_channel_effects_tab(
                        ui,
                        theme,
                        config,
                        "generic_sstv",
                        self.sdr_sample_rate,
                        14_230_000.0,
                        &self.iq_samples,
                        &mut self.channel_effects_state,
                        || next_step = true,
                    );
                    if next_step {
                        self.current_step = 3;
                    }
                }
                3 => {
                    let effective_iq = crate::channel::select_effective_iq(
                        self.channel_effects_state.active_tab,
                        &self.iq_samples,
                        &self.channel_effects_state.processed_iq,
                    );

                    render_transmission_tab(
                        ui,
                        theme,
                        config,
                        "generic_sstv",
                        14_230_000.0, // 14.230 MHz (Frecuencia internacional SSTV en 20 metros USB/FM)
                        &mut self.transmission_state,
                        sdr_controller,
                        effective_iq,
                        self.sdr_sample_rate,
                    );
                }
                _ => {}
            }

            if self.transmission_state.request_open_output_files {
                self.transmission_state.request_open_output_files = false;
                self.output_files_modal.sync_from_directory(&config.default_output_dir.join("sstv"));
                self.output_files_modal.open = true;
            }

            self.output_files_modal.show(ui.ctx(), theme, &mut self.image_modal);
            self.image_modal.show(ui.ctx(), theme);
        });
    }

    fn render_step_source(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            let resp = image_input_card(
                ui,
                theme,
                "Imagen Fuente para SSTV",
                &mut self.img,
                crate::ui::components::ChannelColor::Blue,
            );

            if resp.clicked {
                if let Some(ref ci) = self.img.color_image {
                    self.image_modal.open_with_color_image(
                        "Imagen Fuente SSTV",
                        ci.clone(),
                        self.img.display_name.clone().unwrap_or_else(|| "sstv_fuente.png".to_string()),
                        self.img.bytes.clone(),
                    );
                }
            }

            ui.add_space(12.0);

            if self.img.is_some() {
                Frame::new()
                    .fill(theme.card_bg())
                    .stroke(Stroke::new(1.0_f32, theme.card_border()))
                    .corner_radius(8.0)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Imagen seleccionada:").strong().color(theme.accent_blue()));
                        let name = self.img.display_name.as_deref().unwrap_or("Imagen en memoria");
                        ui.label(RichText::new(name).monospace().size(12.0));
                    });

                ui.add_space(16.0);
                let next_btn = egui::Button::new(
                    RichText::new(format!("Continuar a Selección de Modo {}", crate::icons::ICON_ARROW_FORWARD.codepoint))
                        .strong()
                        .size(13.5)
                        .color(theme.on_accent_primary()),
                )
                .fill(theme.accent_blue())
                .corner_radius(8.0)
                .min_size(Vec2::new(260.0, 38.0));

                if ui.add(next_btn).clicked() {
                    self.current_step = 1;
                }
            } else {
                ui.label(
                    RichText::new("Selecciona una imagen o presiona Continuar para usar un patrón de prueba sintético.")
                        .size(12.0)
                        .color(theme.text_secondary()),
                );
                ui.add_space(10.0);

                let dummy_btn = egui::Button::new(
                    RichText::new(format!("Continuar con patrón de prueba {}", crate::icons::ICON_ARROW_FORWARD.codepoint))
                        .strong()
                        .size(13.5)
                        .color(theme.on_accent_primary()),
                )
                .fill(theme.accent_blue())
                .corner_radius(8.0)
                .min_size(Vec2::new(260.0, 38.0));

                if ui.add(dummy_btn).clicked() {
                    self.current_step = 1;
                }
            }
        });
    }

    fn mode_dimensions(mode: Mode) -> (u32, u32, bool) {
        match mode {
            Mode::Martin1 | Mode::Martin2 | Mode::Scottie1 | Mode::Scottie2 | Mode::ScottieDx => (320, 256, false),
            Mode::Robot36 | Mode::Robot72 => (320, 240, false),
            Mode::Pd120 | Mode::Pd180 => (640, 496, false),
            Mode::Pd290 => (800, 616, false),
            Mode::Bw8 | Mode::Bw12 => (160, 120, true),
        }
    }

    #[allow(unused_variables)]
    pub fn step_preprocess(&mut self, config: &AppConfig) {
        let (w, h, is_mono) = Self::mode_dimensions(self.selected_mode);
        let source = self.img.get_image().cloned().unwrap_or_else(|| {
            let mut rgb = RgbImage::new(640, 480);
            for (x, _, pixel) in rgb.enumerate_pixels_mut() {
                let band = (x / 80) % 8;
                *pixel = match band {
                    0 => image::Rgb([255, 255, 255]),
                    1 => image::Rgb([255, 255, 0]),
                    2 => image::Rgb([0, 255, 255]),
                    3 => image::Rgb([0, 255, 0]),
                    4 => image::Rgb([255, 0, 255]),
                    5 => image::Rgb([255, 0, 0]),
                    6 => image::Rgb([0, 0, 255]),
                    _ => image::Rgb([0, 0, 0]),
                };
            }
            DynamicImage::ImageRgb8(rgb)
        });

        let resized = source.resize_exact(w, h, image::imageops::FilterType::Lanczos3);
        let processed = if is_mono {
            DynamicImage::ImageLuma8(resized.to_luma8())
        } else {
            DynamicImage::ImageRgb8(resized.to_rgb8())
        };

        let rgba = processed.to_rgba8();
        let color_img = egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            rgba.as_raw(),
        );

        let mut png_bytes = Vec::new();
        let _ = processed.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png);

        #[cfg(not(target_arch = "wasm32"))]
        {
            let out_dir = config.get_pipeline_dir("generic_sstv");
            let out_path = out_dir.join("imagen_sstv_preprocesada.png");
            if let Ok(()) = std::fs::write(&out_path, &png_bytes) {
                self.path_preprocessed = Some(out_path);
            }
        }

        self.preprocessed_dynamic = Some(processed);
        self.preprocessed_color = Some(color_img);
        self.bytes_preprocessed = Some(png_bytes);
        let (name, _, _) = Self::mode_info_label(self.selected_mode);
        self.status_message = format!("Imagen preprocesada para {} ({}x{} px).", name, w, h);
    }

    fn mode_info_label(mode: Mode) -> (&'static str, &'static str, &'static str) {
        match mode {
            Mode::Martin1 => ("Martin 1", "320x256 RGB", "114 seg"),
            Mode::Martin2 => ("Martin 2", "320x256 RGB", "57 seg"),
            Mode::Scottie1 => ("Scottie 1", "320x256 RGB", "110 seg"),
            Mode::Scottie2 => ("Scottie 2", "320x256 RGB", "71 seg"),
            Mode::ScottieDx => ("Scottie DX", "320x256 RGB", "269 seg"),
            Mode::Robot36 => ("Robot 36", "320x240 YUV", "36 seg"),
            Mode::Robot72 => ("Robot 72", "320x240 YUV", "72 seg"),
            Mode::Pd120 => ("PD 120", "640x496 YUV", "126 seg"),
            Mode::Pd180 => ("PD 180", "640x496 YUV", "187 seg"),
            Mode::Pd290 => ("PD 290", "800x616 YUV", "289 seg"),
            Mode::Bw8 => ("BW 8", "160x120 Monocromo", "8 seg"),
            Mode::Bw12 => ("BW 12", "160x120 Monocromo", "12 seg"),
        }
    }

    fn render_step_encode(&mut self, ui: &mut Ui, theme: &AppTheme, config: &AppConfig) {
        let (current_name, current_res, current_dur) = Self::mode_info_label(self.selected_mode);

        ui.vertical(|ui| {
            // Cabecera superior didáctica
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(10.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    let is_busy = self.active_async_phase.is_some();
                    let is_running_all = self.active_async_phase == Some(GenericSstvAsyncPhase::AllPhases);
                    let is_narrow_flujo = ui.available_width() < 500.0;
                    if is_narrow_flujo {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Flujo Didáctico Paso a Paso Generic SSTV").strong().size(14.5).color(theme.accent_blue()));
                            ui.add_space(4.0);
                            if is_running_all {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new("Procesando codificación completa SSTV...").color(theme.accent_blue()).strong().size(13.0));
                                });
                            } else {
                                let auto_btn = egui::Button::new(
                                    RichText::new("Procesar Todo").strong().color(theme.on_accent_primary()),
                                )
                                .fill(if is_busy { theme.surface_subtle() } else { theme.accent_blue() })
                                .corner_radius(8.0)
                                .min_size(Vec2::new(0.0, 32.0));

                                if ui.add_enabled(!is_busy, auto_btn).clicked() {
                                    self.execute_pipeline(config);
                                }
                            }
                        });
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Flujo Didáctico Paso a Paso Generic SSTV").strong().size(15.0).color(theme.accent_blue()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if is_running_all {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(RichText::new("Procesando en segundo plano...").color(theme.accent_blue()).strong().size(13.0));
                                    });
                                } else {
                                    let auto_btn = egui::Button::new(
                                        RichText::new("Procesar Todo").strong().color(theme.on_accent_primary()),
                                    )
                                    .fill(if is_busy { theme.surface_subtle() } else { theme.accent_blue() })
                                    .corner_radius(8.0)
                                    .min_size(Vec2::new(0.0, 32.0));

                                    if ui.add_enabled(!is_busy, auto_btn).clicked() {
                                        self.execute_pipeline(config);
                                    }
                                }
                            });
                        });
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(&self.status_message).size(12.0).color(theme.text_secondary()));
                });

            ui.add_space(12.0);

            // ==========================================
            // FASE 1: SELECCIÓN DEL MODO SSTV Y PREPROCESAMIENTO
            // ==========================================
            let (badge_text_1, badge_color_1) = if self.preprocessed_color.is_some() {
                ("LISTO", Color32::from_rgb(34, 197, 94))
            } else {
                ("PENDIENTE", Color32::from_rgb(156, 163, 175))
            };
            let (target_w, target_h, is_mono) = Self::mode_dimensions(self.selected_mode);

            accordion_section(
                ui,
                theme,
                "generic_sstv_phase_1",
                AccordionOptions::new("Fase 1: Configuración del Modo y Preprocesamiento")
                    .with_badge(badge_text_1, badge_color_1)
                    .default_open(false),
                |ui| {
                    let prev_mode = self.selected_mode;
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Modo de Transmisión:");
                        egui::ComboBox::from_id_salt("generic_sstv_mode_combo")
                            .selected_text(format!("{} ({} - {})", current_name, current_res, current_dur))
                            .show_ui(ui, |ui| {
                                let all_modes = [
                                    Mode::Martin1,
                                    Mode::Martin2,
                                    Mode::Scottie1,
                                    Mode::Scottie2,
                                    Mode::ScottieDx,
                                    Mode::Robot36,
                                    Mode::Robot72,
                                    Mode::Pd120,
                                    Mode::Pd180,
                                    Mode::Pd290,
                                    Mode::Bw8,
                                    Mode::Bw12,
                                ];

                                for mode in all_modes {
                                    let (name, res, dur) = Self::mode_info_label(mode);
                                    let label_text = format!("{} ({} - {})", name, res, dur);
                                    ui.selectable_value(&mut self.selected_mode, mode, label_text);
                                }
                            });
                    });
                    if self.selected_mode != prev_mode {
                        self.preprocessed_dynamic = None;
                        self.preprocessed_color = None;
                        self.bytes_preprocessed = None;
                    }

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Resolución requerida: {} | Duración estimada de escaneo: {}", current_res, current_dur))
                            .size(11.5)
                            .color(theme.text_secondary()),
                    );
                    ui.add_space(8.0);

                    let is_busy = self.active_async_phase.is_some();
                    let pre_fg = if is_busy { theme.text_secondary() } else { theme.on_accent_primary() };
                    let pre_btn = egui::Button::new(
                        RichText::new(format!("1. Preprocesar imagen ({}x{} px)", target_w, target_h))
                            .strong()
                            .color(pre_fg),
                    )
                    .fill(if is_busy { theme.surface_subtle() } else { theme.accent_blue() })
                    .corner_radius(8.0)
                    .min_size(Vec2::new(0.0, 34.0));

                    if ui.add_enabled(!is_busy, pre_btn).clicked() {
                        self.step_preprocess(config);
                    }

                    ui.add_space(8.0);
                    let desc = if self.preprocessed_color.is_some() {
                        format!(
                            "Dimensiones: {} × {} px | {}",
                            target_w,
                            target_h,
                            if is_mono { "Monocromo" } else { "Color RGB" }
                        )
                    } else {
                        format!("{} × {} px (pendiente)", target_w, target_h)
                    };

                    let action = intermediate_preview_card(
                        ui,
                        theme,
                        "Imagen Preprocesada SSTV",
                        &desc,
                        self.path_preprocessed.as_deref(),
                        self.preprocessed_color.is_some(),
                        ChannelColor::Blue,
                        self.preprocessed_color.as_ref(),
                    );
                    if action.view_fullscreen {
                        if let Some(ref ci) = self.preprocessed_color {
                            self.image_modal.open_with_color_image(
                                "Imagen Preprocesada SSTV",
                                ci.clone(),
                                "imagen_sstv_preprocesada.png",
                                self.bytes_preprocessed.clone(),
                            );
                        }
                    }
                    if action.download {
                        #[allow(unused_variables)]
                        if let Some(ref bytes) = self.bytes_preprocessed {
                            #[cfg(not(target_arch = "wasm32"))]
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name("imagen_sstv_preprocesada.png")
                                .add_filter("PNG", &["png"])
                                .save_file()
                            {
                                let _ = std::fs::write(&path, bytes);
                            }
                        }
                    }
                },
            );

            ui.add_space(10.0);

            // ==========================================
            // FASE 2: CODIFICACIÓN ANALÓGICA SSTV A AUDIO
            // ==========================================
            let is_p2_active = self.active_async_phase == Some(GenericSstvAsyncPhase::Phase2EncodeAudio)
                || self.active_async_phase == Some(GenericSstvAsyncPhase::AllPhases) && self.audio_samples.is_none();

            let (badge_text_2, badge_color_2) = if is_p2_active {
                ("PROCESANDO", Color32::from_rgb(59, 130, 246))
            } else if self.audio_samples.is_some() {
                ("LISTO", Color32::from_rgb(34, 197, 94))
            } else {
                ("PENDIENTE", Color32::from_rgb(156, 163, 175))
            };

            accordion_section(
                ui,
                theme,
                "generic_sstv_phase_2",
                AccordionOptions::new("Fase 2: Estructura de la Señal SSTV (Audio a 48 kHz)")
                    .with_badge(badge_text_2, badge_color_2)
                    .default_open(false),
                |ui| {
                    ui.label(
                        RichText::new("Encabezado VIS: Tono de calibración a 1900 Hz (300 ms), Tono de ruptura a 1200 Hz (10 ms), Código VIS digital de 8 bits con bit de paridad. Líneas de imagen: Tono de sincro a 1200 Hz, Porche negro a 1500 Hz, y barrido analógico de luminancia/color (1500-2300 Hz). Se genera y guarda como archivo WAV a 48 kHz.")
                            .size(11.5)
                            .color(theme.text_secondary()),
                    );
                    ui.add_space(8.0);

                    ui.horizontal_wrapped(|ui| {
                        let is_busy = self.active_async_phase.is_some();
                        let is_this_p2 = self.active_async_phase == Some(GenericSstvAsyncPhase::Phase2EncodeAudio);

                        if is_this_p2 {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("Codificando audio SSTV (48 kHz)...").strong().color(theme.accent_blue()));
                            });
                        } else {
                            let btn = egui::Button::new(
                                RichText::new("2. Codificar Audio SSTV (Guardar WAV 48 kHz)").strong().color(theme.on_accent_primary()),
                            )
                            .fill(if is_busy { theme.surface_subtle() } else { theme.accent_blue() })
                            .corner_radius(8.0)
                            .min_size(Vec2::new(0.0, 34.0));

                            if ui.add_enabled(!is_busy, btn).clicked() {
                                self.step_encode_audio(config);
                            }
                        }
                    });

                    if let Some(ref audio) = self.audio_samples {
                        ui.add_space(8.0);
                        let dur_sec = audio.len() as f32 / 48_000.0;
                        ui.label(
                            RichText::new(format!(
                                "Métricas de Audio SSTV: Tasa 48,000 Hz | Total {} muestras PCM | Duración estimada: {:.1} segundos",
                                audio.len(),
                                dur_sec
                            ))
                            .size(12.0)
                            .color(theme.accent_green()),
                        );

                        ui.add_space(8.0);
                        accordion_section(
                            ui,
                            theme,
                            "generic_sstv_audio_osc",
                            AccordionOptions::new("Osciloscopio de Audio SSTV (48 kHz)").default_open(false),
                            |ui| {
                                render_audio_waveform_i16(
                                    ui,
                                    theme,
                                    audio,
                                    48_000,
                                    "Osciloscopio de Audio SSTV (48 kHz)",
                                );
                            },
                        );

                        ui.add_space(8.0);
                        self.audio_player.render(ui, theme, None);

                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            // Botón Descargar WAV
                            if self.bytes_wav.is_some() || self.audio_wav_path.is_some() {
                                let dl_label = format!("{} Descargar Audio (.wav)", crate::icons::ICON_DOWNLOAD.codepoint);
                                let dl_wav_btn = egui::Button::new(RichText::new(dl_label).size(12.5))
                                    .fill(theme.surface_subtle())
                                    .stroke(Stroke::new(1.0_f32, theme.card_border()))
                                    .corner_radius(6.0)
                                    .min_size(Vec2::new(0.0, 32.0));

                                if ui.add(dl_wav_btn).clicked() {
                                    if let Some(ref bytes) = self.bytes_wav {
                                        let _ = crate::file_dialog::save_or_download_file(
                                            "audio_sstv.wav",
                                            "Audio WAV (*.wav)",
                                            &["wav"],
                                            "audio/wav",
                                            bytes,
                                        );
                                    }
                                }
                            }

                            // Botón Archivos Generados
                            let files_label = format!("{} Archivos Generados ({})", crate::icons::ICON_FOLDER_OPEN.codepoint, self.output_files_modal.files.len());
                            let files_btn = egui::Button::new(
                                RichText::new(files_label).size(12.5)
                            )
                            .fill(theme.surface_subtle())
                            .stroke(Stroke::new(1.0_f32, theme.card_border()))
                            .corner_radius(6.0)
                            .min_size(Vec2::new(0.0, 32.0));

                            if ui.add(files_btn).clicked() {
                                self.output_files_modal.open = true;
                                #[cfg(not(target_arch = "wasm32"))]
                                {
                                    let out_dir = config.get_pipeline_dir("generic_sstv");
                                    crate::utils::open_folder(&out_dir);
                                }
                            }
                        });
                    }
                },
            );

            ui.add_space(10.0);

            // ==========================================
            // FASE 3: MODULACIÓN FM RF PARA SDR
            // ==========================================
            let is_p3_active = self.active_async_phase == Some(GenericSstvAsyncPhase::Phase3ModulateFm)
                || self.active_async_phase == Some(GenericSstvAsyncPhase::AllPhases) && self.audio_samples.is_some() && self.iq_samples.is_empty();

            let (badge_text_3, badge_color_3) = if is_p3_active {
                ("PROCESANDO", Color32::from_rgb(59, 130, 246))
            } else if !self.iq_samples.is_empty() {
                ("LISTO", Color32::from_rgb(34, 197, 94))
            } else {
                ("PENDIENTE", Color32::from_rgb(156, 163, 175))
            };

            accordion_section(
                ui,
                theme,
                "generic_sstv_phase_3",
                AccordionOptions::new("Fase 3: Modulación FM RF en Banda Base Nativa")
                    .with_badge(badge_text_3, badge_color_3)
                    .default_open(false),
                |ui| {
                    crate::ui::components::responsive_slider(
                        ui,
                        theme,
                        "Desviación de frecuencia FM:",
                        egui::Slider::new(&mut self.fm_deviation_hz, 2_500.0..=25_000.0).suffix(" Hz"),
                        None,
                    );

                    ui.add_space(6.0);
                    crate::ui::components::responsive_field(ui, "Tasa de Modulación Baseband Nativa:", theme, 420.0, |ui| {
                        egui::ComboBox::from_id_salt("generic_sstv_sdr_rate_combo")
                            .selected_text(format!("{} Sps ({} kHz)", self.sdr_sample_rate, self.sdr_sample_rate / 1000))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.sdr_sample_rate, 48_000, "48 kHz (Óptimo SSTV / audio)");
                                ui.selectable_value(&mut self.sdr_sample_rate, 96_000, "96 kHz (Alta resolución)");
                                ui.selectable_value(&mut self.sdr_sample_rate, 192_000, "192 kHz (Estudio)");
                                ui.selectable_value(&mut self.sdr_sample_rate, 250_000, "250 kHz (Extendido)");
                            });
                    });

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let is_busy = self.active_async_phase.is_some();
                        let is_this_p3 = self.active_async_phase == Some(GenericSstvAsyncPhase::Phase3ModulateFm);
                        let can_mod = (self.audio_samples.is_some() || self.img.is_some()) && !is_busy;

                        if is_this_p3 {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new(format!("Modulando FM RF a {} kHz...", self.sdr_sample_rate / 1000)).strong().color(theme.accent_blue()));
                            });
                        } else {
                            let btn_label = format!("3. Modular en FM RF ({} kHz)", self.sdr_sample_rate / 1000);
                            let start_fg = if can_mod { theme.on_accent_primary() } else { theme.text_secondary() };
                            let start_btn = egui::Button::new(
                                RichText::new(btn_label).strong().color(start_fg),
                            )
                            .fill(if can_mod { theme.accent_blue() } else { theme.surface_subtle() })
                            .corner_radius(8.0)
                            .min_size(Vec2::new(0.0, 34.0));

                            if ui.add_enabled(can_mod, start_btn).clicked() {
                                self.step_modulate_fm(config);
                            }
                        }

                        if !self.iq_samples.is_empty() {
                            let tx_btn = egui::Button::new(
                                RichText::new(format!("Continuar a Efectos de Canal {}", crate::icons::ICON_ARROW_FORWARD.codepoint)).strong().color(theme.on_accent_primary()),
                            )
                            .fill(theme.accent_blue())
                            .corner_radius(8.0)
                            .min_size(Vec2::new(0.0, 34.0));

                            if ui.add(tx_btn).clicked() {
                                self.current_step = 2;
                            }
                        }
                    });

                    if !self.iq_samples.is_empty() {
                        ui.add_space(8.0);
                        let dur_sec = self.iq_samples.len() as f32 / self.sdr_sample_rate as f32;
                        ui.label(
                            RichText::new(format!(
                                "Métricas de Señal I/Q: Tasa {} Sps | Total {} muestras complejas | Duración: {:.2} s",
                                self.sdr_sample_rate,
                                self.iq_samples.len(),
                                dur_sec
                            ))
                            .size(12.0)
                            .color(theme.accent_green()),
                        );

                        ui.add_space(8.0);
                        accordion_section(
                            ui,
                            theme,
                            "generic_sstv_iq_osc",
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
                            "generic_sstv_iq_spec",
                            AccordionOptions::new("Espectrograma / Cascada RF").default_open(false),
                            |ui| {
                                let out_dir = config.get_pipeline_dir("generic_sstv");
                                crate::ui::spectrogram::render_spectrogram_widget(
                                    ui,
                                    theme,
                                    &mut self.spectrogram_state,
                                    &self.iq_samples,
                                    self.sdr_sample_rate,
                                    "generic_sstv",
                                    Some(&out_dir),
                                );
                            },
                        );
                    }
                },
            );
        });
    }

    /// Paso 2: Codificación Analógica SSTV a PCM 16-bit 48 kHz y guardado en WAV
    pub fn step_encode_audio(&mut self, config: &AppConfig) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.preprocessed_dynamic.is_none() {
                self.step_preprocess(config);
            }
            let res_arc = std::sync::Arc::new(std::sync::Mutex::new(None));
            self.task_thread_result = Some(res_arc.clone());
            self.active_async_phase = Some(GenericSstvAsyncPhase::Phase2EncodeAudio);
            let (name, _, _) = Self::mode_info_label(self.selected_mode);
            self.status_message = format!("Codificando audio SSTV en modo {} (48 kHz) en segundo plano...", name);

            let img = self.preprocessed_dynamic.clone().unwrap();
            let mode = self.selected_mode;
            let out_dir = config.get_pipeline_dir("generic_sstv");

            std::thread::spawn(move || {
                match encode_sstv(&img, mode, 48_000) {
                    Ok(samples_i16) => {
                        let wav_path = out_dir.join("audio_sstv.wav");
                        let _ = save_wav_file(&wav_path, &samples_i16, 48_000);
                        let bytes_wav = encode_wav_to_bytes(&samples_i16, 48_000);

                        if let Ok(mut g) = res_arc.lock() {
                            *g = Some(GenericSstvTaskOutput::Phase2 {
                                samples: samples_i16,
                                bytes_wav,
                                path: wav_path,
                            });
                        }
                    }
                    Err(e) => {
                        log::error!("Error codificando SSTV: {}", e);
                    }
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (name, res, _) = Self::mode_info_label(self.selected_mode);
            let img = self.img.get_image().cloned()
                .unwrap_or_else(|| {
                    let mut rgb = RgbImage::new(640, 480);
                    for (x, _, pixel) in rgb.enumerate_pixels_mut() {
                        let band = (x / 80) % 8;
                        *pixel = match band {
                            0 => image::Rgb([255, 255, 255]),
                            1 => image::Rgb([255, 255, 0]),
                            2 => image::Rgb([0, 255, 255]),
                            3 => image::Rgb([0, 255, 0]),
                            4 => image::Rgb([255, 0, 255]),
                            5 => image::Rgb([255, 0, 0]),
                            6 => image::Rgb([0, 0, 255]),
                            _ => image::Rgb([0, 0, 0]),
                        };
                    }
                    DynamicImage::ImageRgb8(rgb)
                });

            match encode_sstv(&img, self.selected_mode, 48_000) {
                Ok(samples_i16) => {
                    let out_dir = config.get_pipeline_dir("generic_sstv");
                    let wav_path = out_dir.join("audio_sstv.wav");
                    let _ = save_wav_file(&wav_path, &samples_i16, 48_000);
                    self.bytes_wav = encode_wav_to_bytes(&samples_i16, 48_000);
                    if let Some(ref b) = self.bytes_wav {
                        self.audio_player.load_bytes("audio_sstv.wav", b.clone());
                        self.output_files_modal.push_file(crate::ui::output_files_modal::OutputFile::audio(
                            "audio_sstv.wav",
                            b.clone(),
                            format!("Audio SSTV ({:?}, 48 kHz)", self.selected_mode),
                        ));
                    }

                    self.audio_wav_path = Some(wav_path);
                    self.audio_samples = Some(samples_i16);
                    self.status_message = format!(
                        "Fase 2 completada: Audio SSTV codificado en modo {} ({}) (WAV guardado a 48 kHz).",
                        name,
                        res
                    );
                }
                Err(e) => {
                    self.status_message = format!("Error codificando SSTV: {}", e);
                }
            }
        }
    }

    /// Paso 3: Modulación FM con tasa SDR seleccionada
    pub fn step_modulate_fm(&mut self, _config: &AppConfig) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let res_arc = std::sync::Arc::new(std::sync::Mutex::new(None));
            self.task_thread_result = Some(res_arc.clone());
            self.active_async_phase = Some(GenericSstvAsyncPhase::Phase3ModulateFm);
            self.status_message = format!("Modulando FM RF a {} kHz en segundo plano...", self.sdr_sample_rate / 1000);

            let audio_samples_opt = self.audio_samples.clone();
            let img_fallback = self.img.get_image().cloned()
                .unwrap_or_else(|| {
                    let mut rgb = RgbImage::new(640, 480);
                    for (x, _, pixel) in rgb.enumerate_pixels_mut() {
                        let band = (x / 80) % 8;
                        *pixel = match band {
                            0 => image::Rgb([255, 255, 255]),
                            1 => image::Rgb([255, 255, 0]),
                            2 => image::Rgb([0, 255, 255]),
                            3 => image::Rgb([0, 255, 0]),
                            4 => image::Rgb([255, 0, 255]),
                            5 => image::Rgb([255, 0, 0]),
                            6 => image::Rgb([0, 0, 255]),
                            _ => image::Rgb([0, 0, 0]),
                        };
                    }
                    DynamicImage::ImageRgb8(rgb)
                });
            let mode = self.selected_mode;
            let sdr_rate = self.sdr_sample_rate;
            let dev = self.fm_deviation_hz;

            std::thread::spawn(move || {
                let samples_i16 = match audio_samples_opt {
                    Some(s) => s,
                    None => encode_sstv(&img_fallback, mode, 48_000).unwrap_or_default(),
                };

                let audio_f32: Vec<f32> = samples_i16.iter().map(|&s| s as f32 / 32768.0).collect();
                let iq = fm_modulate(&audio_f32, 48_000, sdr_rate, dev, 0.0);

                if let Ok(mut g) = res_arc.lock() {
                    *g = Some(GenericSstvTaskOutput::Phase3 { iq });
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            if self.audio_samples.is_none() {
                self.step_encode_audio(_config);
            }

            if let Some(ref samples_i16) = self.audio_samples {
                let audio_f32: Vec<f32> = samples_i16.iter().map(|&s| s as f32 / 32768.0).collect();

                let slice = if self.sdr_sample_rate >= 1_000_000 && audio_f32.len() > 48_000 * 3 {
                    &audio_f32[..48_000 * 3]
                } else {
                    &audio_f32[..]
                };

                self.iq_samples = fm_modulate(slice, 48_000, self.sdr_sample_rate, self.fm_deviation_hz, 0.0);
                self.channel_effects_state.is_dirty = true;
                self.channel_effects_state.processed_iq.clear();
                self.status_message = format!(
                    "Fase 3 completada: Señal FM RF modulada a {} kHz ({} muestras complejas, Delta f = {:.1} kHz).",
                    self.sdr_sample_rate / 1000,
                    self.iq_samples.len(),
                    self.fm_deviation_hz / 1000.0
                );
            }
        }
    }

    pub fn play_audio(&mut self) {
        if self.is_playing_audio {
            self.stop_audio();
            return;
        }

        if let Some(ref bytes) = self.bytes_wav {
            self.is_playing_audio = true;
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(old_url) = self.active_audio_blob_url.take() {
                    let _ = web_sys::Url::revoke_object_url(&old_url);
                }
                if let Ok(url) = crate::web_utils::create_audio_blob_url(bytes) {
                    let script = format!(
                        r#"(function(){{var a=document.getElementById('_gen_sstv_audio');if(a){{a.pause();a.remove();}}var el=document.createElement('audio');el.id='_gen_sstv_audio';el.src='{}';el.play();}})()"#,
                        url
                    );
                    let _ = js_sys::eval(&script);
                    self.active_audio_blob_url = Some(url);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = bytes;
                if let Some(ref p) = self.audio_wav_path {
                    if let Some(p_str) = p.to_str() {
                        crate::utils::open_path_or_url(p_str);
                    }
                }
            }
        }
    }

    pub fn stop_audio(&mut self) {
        self.is_playing_audio = false;
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(url) = self.active_audio_blob_url.take() {
                let _ = web_sys::Url::revoke_object_url(&url);
            }
            let _ = js_sys::eval(r#"(function(){var a=document.getElementById('_gen_sstv_audio');if(a){a.pause();a.remove();}})()"#);
        }
    }

    pub fn execute_pipeline(&mut self, config: &AppConfig) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.preprocessed_dynamic.is_none() {
                self.step_preprocess(config);
            }
            let res_arc = std::sync::Arc::new(std::sync::Mutex::new(None));
            self.task_thread_result = Some(res_arc.clone());
            self.active_async_phase = Some(GenericSstvAsyncPhase::AllPhases);
            self.status_message = "Procesando codificación completa SSTV en segundo plano...".to_string();

            let img = self.preprocessed_dynamic.clone().unwrap();
            let mode = self.selected_mode;
            let dev = self.fm_deviation_hz;
            let sdr_rate = self.sdr_sample_rate;
            let out_dir = config.get_pipeline_dir("generic_sstv");

            std::thread::spawn(move || {
                match encode_sstv(&img, mode, 48_000) {
                    Ok(samples_i16) => {
                        let wav_path = out_dir.join("audio_generic_sstv.wav");
                        let _ = save_wav_file(&wav_path, &samples_i16, 48_000);
                        let bytes_wav = encode_wav_to_bytes(&samples_i16, 48_000);

                        let audio_f32: Vec<f32> = samples_i16.iter().map(|&s| s as f32 / 32768.0).collect();
                        let iq = fm_modulate(&audio_f32, 48_000, sdr_rate, dev, 0.0);

                        if let Ok(mut g) = res_arc.lock() {
                            *g = Some(GenericSstvTaskOutput::AllPhases {
                                samples: samples_i16,
                                bytes_wav,
                                path: Some(wav_path),
                                iq,
                            });
                        }
                    }
                    Err(_) => {
                        if let Ok(mut g) = res_arc.lock() {
                            *g = Some(GenericSstvTaskOutput::AllPhases {
                                samples: Vec::new(),
                                bytes_wav: None,
                                path: None,
                                iq: Vec::new(),
                            });
                        }
                    }
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.step_encode_audio(config);
            self.step_modulate_fm(config);
        }
    }
}

fn save_wav_file(path: &std::path::Path, samples: &[i16], sample_rate: u32) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    for &s in samples {
        writer.write_sample(s).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    Ok(())
}

fn encode_wav_to_bytes(samples: &[i16], sample_rate: u32) -> Option<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec).ok()?;
        for &s in samples {
            writer.write_sample(s).ok()?;
        }
        writer.finalize().ok()?;
    }
    Some(cursor.into_inner())
}
