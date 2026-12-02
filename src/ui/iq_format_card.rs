use crate::icons;
use crate::theme::AppTheme;
use egui::{Frame, RichText, Stroke, Ui};
use iq_files::IqFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalSoftwareTool {
    Matlab,
    Python,
    GnuRadio,
    Rust,
    SdrHardware,
}

impl ExternalSoftwareTool {
    pub fn label(&self) -> &'static str {
        match self {
            ExternalSoftwareTool::Matlab => "MATLAB / GNU Octave",
            ExternalSoftwareTool::Python => "Python (NumPy / SciPy)",
            ExternalSoftwareTool::GnuRadio => "GNU Radio Companion",
            ExternalSoftwareTool::Rust => "Rust (iq-files crate)",
            ExternalSoftwareTool::SdrHardware => "Hardware SDR (CLI)",
        }
    }
}

/// Selector rápido por software/hardware de origen ("¿De dónde proviene tu señal?").
/// Permite que un usuario que sólo grabó en SDR#, hackrf_transfer, rtl_sdr o GNU Radio configure el formato al instante.
pub fn render_quick_origin_selector(ui: &mut Ui, theme: &AppTheme, current_format: &mut IqFormat) {
    Frame::new()
        .fill(theme.surface_subtle())
        .stroke(Stroke::new(1.0, theme.card_border()))
        .corner_radius(6.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{} Asistente rápido de origen:", icons::ICON_SEARCH.codepoint))
                        .strong()
                        .size(12.0)
                        .color(theme.accent_blue()),
                );

                let presets = [
                    ("SDR# / SDR++ (WAV)", IqFormat::WavIq16),
                    ("GNU Radio (File Sink)", IqFormat::RawFloat32),
                    ("HackRF (hackrf_transfer)", IqFormat::RawInt8),
                    ("RTL-SDR (rtl_sdr)", IqFormat::RawCu8),
                    ("USRP / Pluto / Airspy", IqFormat::RawSc16Full),
                    ("bladeRF (Q11)", IqFormat::RawSc16Q11),
                    ("SigMF Dataset", IqFormat::SigMf),
                    ("WAV >4 GB (RF64)", IqFormat::WavRf64),
                ];

                for (name, fmt) in presets {
                    let is_active = *current_format == fmt;
                    let text_color = if is_active {
                        theme.on_accent_primary()
                    } else {
                        theme.text_primary()
                    };
                    if ui
                        .selectable_label(
                            is_active,
                            RichText::new(name).size(11.0).color(text_color),
                        )
                        .clicked()
                    {
                        *current_format = fmt;
                    }
                }
            });
        });
}

/// Renderiza la ficha técnica detallada del formato de señal I/Q seleccionado.
pub fn render_iq_format_spec_card(ui: &mut Ui, theme: &AppTheme, format: IqFormat) {
    Frame::new()
        .fill(theme.surface_subtle())
        .stroke(Stroke::new(1.0, theme.card_border()))
        .corner_radius(6.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} Especificación Técnica: {} ({})",
                        icons::ICON_INFO.codepoint,
                        format.short_name(),
                        format.category()
                    ))
                    .strong()
                    .size(12.5)
                    .color(theme.accent_blue()),
                );
            });

            ui.add_space(4.0);
            egui::ScrollArea::horizontal()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("iq_format_spec_grid")
                        .num_columns(2)
                        .min_col_width(140.0)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Ecosistema / Hardware:").size(11.5).color(theme.text_secondary()).strong());
                            ui.label(RichText::new(format.primary_hardware_ecosystem()).size(11.5).strong().color(theme.accent_green()));
                            ui.end_row();

                            ui.label(RichText::new("Tipo de dato elemental:").size(11.5).color(theme.text_secondary()).strong());
                            ui.label(RichText::new(format.data_type_desc()).size(11.5).strong().color(theme.text_primary()));
                            ui.end_row();

                            ui.label(RichText::new("Disposición de muestras:").size(11.5).color(theme.text_secondary()).strong());
                            ui.label(RichText::new(format!("{} ({} B/muestra)", format.interleaving_desc(), format.bytes_per_sample())).size(11.5).strong().color(theme.text_primary()));
                            ui.end_row();

                            ui.label(RichText::new("Rango y normalización:").size(11.5).color(theme.text_secondary()).strong());
                            ui.label(RichText::new(format.dynamic_range_desc()).size(11.5).strong().color(theme.text_primary()));
                            ui.end_row();

                            ui.label(RichText::new("Punto cero de tensión:").size(11.5).color(theme.text_secondary()).strong());
                            ui.label(RichText::new(format.zero_point_desc()).size(11.5).strong().color(theme.text_primary()));
                            ui.end_row();

                            if let Some(cmd) = format.typical_capture_command() {
                                ui.label(RichText::new("Comando de captura típico:").size(11.5).color(theme.text_secondary()).strong());
                                ui.label(RichText::new(cmd).monospace().size(11.0).color(theme.accent_blue()));
                                ui.end_row();
                            }

                            ui.label(RichText::new("Software compatible:").size(11.5).color(theme.text_secondary()).strong());
                            ui.label(RichText::new(format.compatible_software().join(", ")).size(11.5).color(theme.text_primary()));
                            ui.end_row();
                        });
                });
        });
}

/// Renderiza la guía interactiva para generar señales I/Q en software externo
/// con información técnica y enlaces al monorepo iq-files.
pub fn render_external_software_guide(
    ui: &mut Ui,
    theme: &AppTheme,
    selected_tool: &mut ExternalSoftwareTool,
) {
    Frame::new()
        .fill(theme.card_bg())
        .stroke(Stroke::new(1.0, theme.card_border()))
        .corner_radius(8.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Generar Señal I/Q en Software Externo")
                        .strong()
                        .size(14.0)
                        .color(theme.accent_blue()),
                );
                ui.label(
                    RichText::new("Crea o exporta tus señales I/Q en tu entorno habitual para luego importarlas y analizarlas en Signals SDR.")
                        .size(12.0)
                        .color(theme.text_secondary()),
                );

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Seleccionar software:").strong().size(12.5));
                    let tools = [
                        ExternalSoftwareTool::Matlab,
                        ExternalSoftwareTool::Python,
                        ExternalSoftwareTool::GnuRadio,
                        ExternalSoftwareTool::Rust,
                        ExternalSoftwareTool::SdrHardware,
                    ];
                    for tool in tools {
                        let is_selected = *selected_tool == tool;
                        if ui.selectable_label(is_selected, RichText::new(tool.label()).size(12.0)).clicked() {
                            *selected_tool = tool;
                        }
                    }
                });

                ui.add_space(8.0);
                match selected_tool {
                    ExternalSoftwareTool::Matlab => {
                        Frame::new()
                            .fill(theme.surface_subtle())
                            .stroke(Stroke::new(1.0, theme.card_border()))
                            .corner_radius(6.0)
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("Generación con MATLAB o GNU Octave").strong().size(12.5).color(theme.accent_green()));
                                ui.add_space(4.0);
                                ui.label("Para guardar señales generadas en MATLAB (arrays complejos con rango [-1.0, 1.0]), utiliza los formatos recomendados:");
                                ui.label("• RTL-SDR CU8: save_cu8(filename, signal)");
                                ui.label("• HackRF Int8: save_int8(filename, signal)");
                                ui.label("• bladeRF SC16 Q11: save_sc16q11(filename, signal)");
                                ui.label("• GNU Radio float32: save_grcomplex(filename, signal)");
                                ui.label("• WAV I/Q estéreo: save_wav_iq(filename, signal, sample_rate)");
                                ui.label("• Librería unificada: iq_files('write', filename, signal, fs, 'cu8')");
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    let repo_url = "https://github.com/tcasaniv/iq-files/tree/main/matlab";
                                    let link_btn = ui.link(
                                        RichText::new(format!("{} Abrir subcarpeta de MATLAB en GitHub (iq-files/matlab)", icons::ICON_OPEN_IN_NEW.codepoint))
                                            .strong()
                                            .color(theme.accent_blue()),
                                    );
                                    if link_btn.clicked() {
                                        crate::utils::open_path_or_url(repo_url);
                                    }
                                });
                            });
                    }
                    ExternalSoftwareTool::Python => {
                        Frame::new()
                            .fill(theme.surface_subtle())
                            .stroke(Stroke::new(1.0, theme.card_border()))
                            .corner_radius(6.0)
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("Generación con Python (NumPy / SciPy)").strong().size(12.5).color(theme.accent_green()));
                                ui.add_space(4.0);
                                ui.label("Crea tu señal como array numpy.complex64 y guárdala con scripts independientes o la librería iq_files:");
                                ui.label("• RTL-SDR CU8: load_cu8.save_cu8(filename, signal)");
                                ui.label("• HackRF Int8: save_int8.save_int8(filename, signal)");
                                ui.label("• GNU Radio float32: signal.astype(np.complex64).tofile(filename)");
                                ui.label("• Librería unificada: iq_files.write_iq(filename, signal, fs, 'cu8')");
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    let repo_url = "https://github.com/tcasaniv/iq-files/tree/main/python";
                                    let link_btn = ui.link(
                                        RichText::new(format!("{} Abrir subcarpeta de Python en GitHub (iq-files/python)", icons::ICON_OPEN_IN_NEW.codepoint))
                                            .strong()
                                            .color(theme.accent_blue()),
                                    );
                                    if link_btn.clicked() {
                                        crate::utils::open_path_or_url(repo_url);
                                    }
                                });
                            });
                    }
                    ExternalSoftwareTool::GnuRadio => {
                        Frame::new()
                            .fill(theme.surface_subtle())
                            .stroke(Stroke::new(1.0, theme.card_border()))
                            .corner_radius(6.0)
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("Guardar señales desde GNU Radio Companion").strong().size(12.5).color(theme.accent_green()));
                                ui.add_space(4.0);
                                ui.label("Para guardar una señal (generada mediante bloques o capturada desde tu receptor SDR):");
                                ui.label("• Añade el bloque File Sink al final de tu diagrama de flujo.");
                                ui.label("• Establece Input Type en 'Complex' (guarda directamente en formato RAW float32 IEEE 754).");
                                ui.label("• Configura 'Unbuffered = Off' para escritura rápida en disco.");
                                ui.label("• En Signals SDR selecciona formato: 'RAW Float32 (GNU Radio / SigMF)'.");
                                ui.add_space(6.0);
                                ui.label(RichText::new("Consejo: Si usas el bloque 'Wav File Sink', configúralo con 2 canales (L=I, R=Q) a 16 bits y léelo en Signals SDR como 'WAV I/Q Estéreo'.").size(11.5).color(theme.text_secondary()));
                            });
                    }
                    ExternalSoftwareTool::Rust => {
                        Frame::new()
                            .fill(theme.surface_subtle())
                            .stroke(Stroke::new(1.0, theme.card_border()))
                            .corner_radius(6.0)
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("Generación con Rust (Crate iq-files)").strong().size(12.5).color(theme.accent_green()));
                                ui.add_space(4.0);
                                ui.label("Agrega el crate iq-files a tu Cargo.toml y guarda las muestras complejas fácilmente:");
                                ui.monospace("use iq_files::{write_iq_file, IqFormat};");
                                ui.monospace("write_iq_file(\"signal.bin\", &samples, 288_000, IqFormat::RawCu8)?;");
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    let repo_url = "https://github.com/tcasaniv/iq-files/tree/main/rust";
                                    let link_btn = ui.link(
                                        RichText::new(format!("{} Abrir subcarpeta de Rust en GitHub (iq-files/rust)", icons::ICON_OPEN_IN_NEW.codepoint))
                                            .strong()
                                            .color(theme.accent_blue()),
                                    );
                                    if link_btn.clicked() {
                                        crate::utils::open_path_or_url(repo_url);
                                    }
                                });
                            });
                    }
                    ExternalSoftwareTool::SdrHardware => {
                        Frame::new()
                            .fill(theme.surface_subtle())
                            .stroke(Stroke::new(1.0, theme.card_border()))
                            .corner_radius(6.0)
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("Captura directa desde la Terminal").strong().size(12.5).color(theme.accent_green()));
                                ui.add_space(4.0);
                                ui.label("• RTL-SDR: rtl_sdr captura.cu8 -f 433920000 -s 2048000 -> Formato RAW CU8");
                                ui.label("• HackRF: hackrf_transfer -r captura.raw -f 433000000 -s 2000000 -> Formato RAW Int8");
                                ui.label("• bladeRF: bladeRF-cli -e 'rx config file=captura.bin format=sc16_q11' -> Formato RAW SC16 Q11");
                                ui.label("• USRP: rx_samples_to_file --file captura.bin --type short -> Formato RAW SC16 Full Scale");
                            });
                    }
                }
            });
        });
}

/// Renderiza la guía para cargar en software externo la señal exportada desde Signals SDR.
pub fn render_load_in_external_software_guide(
    ui: &mut Ui,
    theme: &AppTheme,
    selected_tool: &mut ExternalSoftwareTool,
    current_format: IqFormat,
) {
    Frame::new()
        .fill(theme.surface_subtle())
        .stroke(Stroke::new(1.0, theme.card_border()))
        .corner_radius(6.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} ¿Cómo cargar esta señal en tu software externo?",
                            icons::ICON_HELP_OUTLINE.codepoint
                        ))
                        .strong()
                        .size(12.5)
                        .color(theme.accent_blue()),
                    );
                });
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    let tools = [
                        ExternalSoftwareTool::Matlab,
                        ExternalSoftwareTool::Python,
                        ExternalSoftwareTool::GnuRadio,
                        ExternalSoftwareTool::Rust,
                    ];
                    for tool in tools {
                        let is_selected = *selected_tool == tool;
                        let text_color = if is_selected {
                            theme.on_accent_primary()
                        } else {
                            theme.text_primary()
                        };
                        if ui.selectable_label(is_selected, RichText::new(tool.label()).size(11.5).color(text_color)).clicked() {
                            *selected_tool = tool;
                        }
                    }
                });

                ui.add_space(6.0);
                match selected_tool {
                    ExternalSoftwareTool::Matlab => {
                        let (load_fn, _) = current_format.standalone_function_names();
                        ui.label(RichText::new(format!("En MATLAB: Usa '{}.m' o la función unificadora 'iq_files':", load_fn)).size(11.5).strong());
                        ui.monospace(format!("[signal, fs] = {}(\"nombre_archivo.{}\");", load_fn, current_format.default_extension()));
                        let link_btn = ui.link(
                            RichText::new("Ver funciones en GitHub (iq-files/matlab)").size(11.0).color(theme.accent_blue()),
                        );
                        if link_btn.clicked() {
                            crate::utils::open_path_or_url("https://github.com/tcasaniv/iq-files/tree/main/matlab");
                        }
                    }
                    ExternalSoftwareTool::Python => {
                        let (load_fn, _) = current_format.standalone_function_names();
                        ui.label(RichText::new(format!("En Python: Usa '{}.py' o la librería 'iq_files':", load_fn)).size(11.5).strong());
                        ui.monospace(format!("import {}; signal = {}.{}(\"nombre_archivo.{}\")", load_fn, load_fn, load_fn, current_format.default_extension()));
                        let link_btn = ui.link(
                            RichText::new("Ver módulos en GitHub (iq-files/python)").size(11.0).color(theme.accent_blue()),
                        );
                        if link_btn.clicked() {
                            crate::utils::open_path_or_url("https://github.com/tcasaniv/iq-files/tree/main/python");
                        }
                    }
                    ExternalSoftwareTool::GnuRadio => {
                        ui.label(RichText::new("En GNU Radio:").size(11.5).strong());
                        match current_format {
                            IqFormat::RawFloat32 => {
                                ui.label("• Usa el bloque File Source con Output Type = 'Complex'.");
                            }
                            IqFormat::WavIq16 | IqFormat::WavRf64 => {
                                ui.label("• Usa el bloque Wav File Source de 2 canales y convierte a complejo (Float to Complex).");
                            }
                            IqFormat::RawSc16Full | IqFormat::RawSc16Q11 => {
                                ui.label("• Usa el bloque File Source con Output Type = 'Short' y divide con Multiply Const.");
                            }
                            IqFormat::RawInt8 => {
                                ui.label("• Usa el bloque File Source con Output Type = 'Byte' / 'Char'.");
                            }
                            IqFormat::RawCu8 => {
                                ui.label("• Usa el bloque File Source con Output Type = 'Byte' / 'UChar' y resta 127.5.");
                            }
                            _ => {
                                ui.label("• Conecta el bloque File Source con el tipo de muestra adecuado.");
                            }
                        }
                    }
                    ExternalSoftwareTool::Rust => {
                        ui.label(RichText::new("En Rust:").size(11.5).strong());
                        ui.monospace(format!("let (samples, fs) = iq_files::read_iq_file(\"archivo.{}\", IqFormat::{:?})?;", current_format.default_extension(), current_format));
                        let link_btn = ui.link(
                            RichText::new("Ver crate en GitHub (iq-files/rust)").size(11.0).color(theme.accent_blue()),
                        );
                        if link_btn.clicked() {
                            crate::utils::open_path_or_url("https://github.com/tcasaniv/iq-files/tree/main/rust");
                        }
                    }
                    _ => {}
                }
            });
        });
}
