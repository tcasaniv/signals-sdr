use crate::config::{AppConfig, ThemeId, WaterfallPalette};
use crate::pipelines::{PipelineId, PipelinesState};
use crate::sdr::SdrTransmissionController;
use crate::theme::AppTheme;
use crate::ui::desktop_nav::{
    render_desktop_pipeline_list, render_desktop_rail, render_desktop_settings_list, DesktopNavState,
    NavSection, SettingsTab,
};
use crate::ui::mobile_nav::{
    render_mobile_bottom_bar, render_mobile_header, render_mobile_pipeline_grid, MobileNavState,
};
use egui::{
    CentralPanel, Color32, Frame, Panel, RichText, ScrollArea, Stroke, Ui, Vec2,
};

pub struct SignalsSdrApp {
    pub config: AppConfig,
    pub dark_mode: bool,
    pub selected_pipeline: PipelineId,
    pub previous_pipeline: Option<PipelineId>,
    pub desktop_nav: DesktopNavState,
    pub mobile_nav: MobileNavState,
    pub pipelines: PipelinesState,
    pub sdr_controller: SdrTransmissionController,
}

impl Default for SignalsSdrApp {
    fn default() -> Self {
        let config = AppConfig::load();
        let dark_mode = config.is_dark_mode;
        let mut desktop_nav = DesktopNavState::default();
        if let Some(ref path) = config.soapy_search_path {
            desktop_nav.soapy_path_input = path.clone();
        }
        Self {
            config,
            dark_mode,
            selected_pipeline: PipelineId::NoaaApt,
            previous_pipeline: Some(PipelineId::NoaaApt),
            desktop_nav,
            mobile_nav: MobileNavState::default(),
            pipelines: PipelinesState::default(),
            sdr_controller: SdrTransmissionController::new(),
        }
    }
}

impl eframe::App for SignalsSdrApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let theme = self.config.current_theme();
        let c = theme.bg_canvas();
        [
            c.r() as f32 / 255.0,
            c.g() as f32 / 255.0,
            c.b() as f32 / 255.0,
            1.0,
        ]
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Conmutación rápida inteligente al pulsar el botón del Navigation Rail
        if self.dark_mode != self.config.active_theme.is_dark() {
            self.toggle_dark_light();
        }

        let theme = self.config.current_theme();
        theme.apply_to_context(ui.ctx());

        // Liberar recursos de pipelines inactivos si cambió el pipeline seleccionado
        if self.previous_pipeline != Some(self.selected_pipeline) {
            self.pipelines.release_inactive(self.selected_pipeline);
            self.previous_pipeline = Some(self.selected_pipeline);
        }

        let screen_width = ui.ctx().viewport_rect().width();
        let is_mobile = screen_width < 840.0;

        if is_mobile {
            self.render_mobile_ui(ui, &theme);
        } else {
            self.render_desktop_ui(ui, &theme);
        }
    }
}

impl SignalsSdrApp {
    fn render_mobile_ui(&mut self, ui: &mut Ui, theme: &AppTheme) {
        // Barra superior móvil con relleno continuo del tema (sin áreas negras)
        Panel::top("mobile_header")
            .frame(
                Frame::new()
                    .fill(theme.surface_container_low())
                    .stroke(Stroke::new(1.0_f32, theme.card_border()))
                    .inner_margin(8.0),
            )
            .show(ui, |ui| {
                render_mobile_header(
                    ui,
                    theme,
                    &mut self.mobile_nav,
                    self.desktop_nav.active_section,
                    self.selected_pipeline,
                    self.desktop_nav.active_settings_tab,
                );
            });

        // Barra inferior móvil con relleno continuo del tema
        Panel::bottom("mobile_bottom")
            .frame(
                Frame::new()
                    .fill(theme.surface_container_low())
                    .stroke(Stroke::new(1.0_f32, theme.card_border()))
                    .inner_margin(4.0),
            )
            .show(ui, |ui| {
                render_mobile_bottom_bar(
                    ui,
                    theme,
                    &mut self.desktop_nav.active_section,
                    &mut self.mobile_nav,
                );
            });

        // Contenido central móvil
        CentralPanel::default()
            .frame(Frame::new().fill(theme.bg_canvas()).inner_margin(10.0))
            .show(ui, |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match self.desktop_nav.active_section {
                        NavSection::Settings => {
                            if self.mobile_nav.showing_detail {
                                self.render_settings_detail(ui, theme);
                            } else {
                                crate::ui::mobile_nav::render_mobile_settings_grid(
                                    ui,
                                    theme,
                                    &mut self.desktop_nav,
                                    &mut self.mobile_nav,
                                );
                            }
                        }
                        NavSection::Pipelines => {
                            if self.mobile_nav.showing_detail {
                                self.render_active_pipeline(ui, theme);
                            } else {
                                render_mobile_pipeline_grid(
                                    ui,
                                    theme,
                                    &mut self.selected_pipeline,
                                    &mut self.mobile_nav,
                                    &mut self.desktop_nav,
                                );
                            }
                        }
                    }
                });
            });
    }

    fn render_desktop_ui(&mut self, ui: &mut Ui, theme: &AppTheme) {
        // 1. Navigation Rail estrecho (ancho fijo 72px estilo Material 3)
        Panel::left("desktop_nav_rail")
            .resizable(false)
            .exact_size(72.0)
            .frame(
                Frame::new()
                    .fill(theme.surface_container_low())
                    .stroke(Stroke::new(1.0_f32, theme.card_border()))
                    .inner_margin(6.0),
            )
            .show(ui, |ui| {
                render_desktop_rail(ui, theme, &mut self.desktop_nav, &mut self.dark_mode);
            });

        // 2. Panel flexible secundario (solo si side_panel_expanded es true)
        if self.desktop_nav.side_panel_expanded {
            let total_width = ui.ctx().viewport_rect().width();
            let rail_width = 72.0;
            let central_min_width = 380.0;
            let max_catalog_width = (total_width - rail_width - central_min_width).max(180.0);

            // Sincronizar ancho funcional flexible
            let current_target_w = self.desktop_nav.catalog_width.clamp(120.0, max_catalog_width);

            Panel::left("desktop_catalog")
                .resizable(true)
                .default_size(current_target_w)
                .min_size(0.0)
                .max_size(max_catalog_width)
                .frame(
                    Frame::new()
                        .fill(theme.surface_container_low())
                        .stroke(Stroke::new(1.0_f32, theme.card_border()))
                        .inner_margin(10.0),
                )
                .show(ui, |ui| {
                    let observed_w = ui.available_width();
                    // Snap-to-close si el usuario arrastra hacia la izquierda por debajo del umbral mínimo
                    if observed_w < 80.0 {
                        self.desktop_nav.side_panel_expanded = false;
                        if self.desktop_nav.catalog_width < 180.0 {
                            self.desktop_nav.catalog_width = 260.0;
                        }
                    } else {
                        self.desktop_nav.catalog_width = observed_w.clamp(120.0, max_catalog_width);
                        match self.desktop_nav.active_section {
                            NavSection::Pipelines => {
                                render_desktop_pipeline_list(
                                    ui,
                                    theme,
                                    &mut self.desktop_nav,
                                    &mut self.selected_pipeline,
                                );
                            }
                            NavSection::Settings => {
                                render_desktop_settings_list(
                                    ui,
                                    theme,
                                    &mut self.desktop_nav,
                                );
                            }
                        }
                    }
                });
        }

        // 3. Panel central principal (ocupa toda la altura y el ancho restante del viewport)
        CentralPanel::default()
            .frame(Frame::new().fill(theme.bg_canvas()).inner_margin(16.0))
            .show(ui, |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match self.desktop_nav.active_section {
                        NavSection::Settings => self.render_settings_detail(ui, theme),
                        NavSection::Pipelines => self.render_active_pipeline(ui, theme),
                    }
                });
            });
    }

    fn render_active_pipeline(&mut self, ui: &mut Ui, theme: &AppTheme) {
        match self.selected_pipeline {
            PipelineId::NoaaApt => {
                self.pipelines.apt.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::MeteorLrpt => {
                self.pipelines.lrpt.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::IssSstv => {
                self.pipelines.iss_sstv.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::GenericSstv => {
                self.pipelines.generic_sstv.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::GenericFm => {
                self.pipelines.generic_fm.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::GenericAm => {
                self.pipelines.generic_am.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::GenericIq => {
                self.pipelines.generic_iq.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::NoaaHrpt => {
                self.pipelines.hrpt.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::DigitalMod => {
                self.pipelines.digital_mod.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::MorseCw => {
                self.pipelines.morse_cw.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
            PipelineId::SignalGenerator => {
                self.pipelines.signal_gen.render(ui, theme, &self.config, &mut self.sdr_controller);
            }
        }
    }

    fn render_settings_detail(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            match self.desktop_nav.active_settings_tab {
                SettingsTab::General => self.render_settings_general(ui, theme),
                SettingsTab::Appearance => self.render_settings_appearance(ui, theme),
                SettingsTab::SoapySdr => self.render_settings_soapy(ui, theme),
                SettingsTab::License => self.render_settings_license(ui, theme),
                SettingsTab::About => self.render_settings_about(ui, theme),
            }
        });
    }

    pub fn toggle_dark_light(&mut self) {
        if self.config.active_theme.is_dark() {
            self.config.last_dark_theme = self.config.active_theme;
            self.config.active_theme = self.config.last_light_theme;
            self.config.is_dark_mode = false;
            self.dark_mode = false;
        } else {
            self.config.last_light_theme = self.config.active_theme;
            self.config.active_theme = self.config.last_dark_theme;
            self.config.is_dark_mode = true;
            self.dark_mode = true;
        }
        self.config.save();
    }

    pub fn set_active_theme(&mut self, theme_id: ThemeId) {
        self.config.active_theme = theme_id;
        self.config.is_dark_mode = theme_id.is_dark();
        self.dark_mode = theme_id.is_dark();
        if theme_id.is_dark() {
            self.config.last_dark_theme = theme_id;
        } else {
            self.config.last_light_theme = theme_id;
        }
        self.config.save();
    }

    pub fn set_waterfall_palette(&mut self, palette: WaterfallPalette) {
        self.config.waterfall_palette = palette;
        self.config.save();
    }

    fn render_settings_appearance(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Apariencia y Combinaciones de Colores").strong().size(18.0).color(theme.text_primary()));
            ui.label(
                RichText::new("Personalice el tema visual, los contrastes cromáticos y las paletas de instrumentación de laboratorio.")
                    .size(13.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(14.0);

            // =================================================================
            // 1. TARJETA DE PREVISUALIZACIÓN EN VIVO (LIVE COMPONENT PREVIEW)
            // =================================================================
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(10.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        let card_w = ui.available_width();
                        let is_compact_header = card_w < 440.0;

                        if is_compact_header {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                                    ui.painter().circle_filled(dot_rect.center(), 4.5, theme.accent_primary());
                                    ui.label(
                                        RichText::new(format!("Previsualización en Vivo: {}", self.config.active_theme.display_name()))
                                            .strong()
                                            .size(13.5)
                                            .color(theme.accent_primary()),
                                    );
                                });
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(if theme.is_dark() { "Entorno Oscuro" } else { "Entorno Claro" })
                                        .size(11.0)
                                        .color(theme.text_secondary()),
                                );
                            });
                        } else {
                            ui.horizontal(|ui| {
                                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 4.5, theme.accent_primary());
                                ui.label(
                                    RichText::new(format!("Previsualización en Vivo: {}", self.config.active_theme.display_name()))
                                        .strong()
                                        .size(13.5)
                                        .color(theme.accent_primary()),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(if theme.is_dark() { "Entorno Oscuro" } else { "Entorno Claro" })
                                            .size(11.0)
                                            .color(theme.text_secondary()),
                                    );
                                });
                            });
                        }
                        ui.add_space(8.0);

                        // Miniatura de Osciloscopio con Trazas I/Q reales del tema
                        let preview_h = 76.0;
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), preview_h), egui::Sense::hover());
                        let p = ui.painter();

                        // Fondo y Borde del Lienzo
                        p.rect_filled(rect, 6.0, theme.plot_bg());
                        p.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, theme.card_border()), egui::StrokeKind::Inside);

                        // Cuadrícula central de nivel
                        let cy = rect.top() + (preview_h * 0.58) as f32;
                        p.line_segment([egui::Pos2::new(rect.left(), cy), egui::Pos2::new(rect.right(), cy)], Stroke::new(1.0_f32, theme.plot_grid()));

                        let step_pts = 64;
                        let i_col = theme.trace_i();
                        let q_col = theme.trace_q();
                        let amp = (preview_h * 0.28) as f32;

                        let mut prev_i = None;
                        let mut prev_q = None;
                        for k in 0..=step_pts {
                            let frac = k as f32 / step_pts as f32;
                            let x = rect.left() + frac * rect.width();
                            let angle = frac * std::f32::consts::PI * 4.0;
                            let y_i = cy - angle.cos() * amp;
                            let y_q = cy - angle.sin() * amp;

                            let cur_i = egui::Pos2::new(x, y_i);
                            let cur_q = egui::Pos2::new(x, y_q);

                            if let Some(pi) = prev_i {
                                p.line_segment([pi, cur_i], Stroke::new(1.8_f32, i_col));
                            }
                            if let Some(pq) = prev_q {
                                p.line_segment([pq, cur_q], Stroke::new(1.4_f32, q_col));
                            }
                            prev_i = Some(cur_i);
                            prev_q = Some(cur_q);
                        }

                        // Leyenda de trazas con cápsula de respaldo protectora (evita solapamiento con la onda)
                        let badge_i = egui::Rect::from_min_size(egui::pos2(rect.left() + 6.0, rect.top() + 5.0), Vec2::new(104.0, 18.0));
                        p.rect_filled(badge_i, 4.0, theme.card_bg());
                        p.rect_stroke(badge_i, 4.0, Stroke::new(1.0, theme.card_border()), egui::StrokeKind::Inside);
                        p.text(
                            badge_i.center(),
                            egui::Align2::CENTER_CENTER,
                            "Canal I (En fase)",
                            egui::FontId::proportional(10.5),
                            i_col,
                        );

                        let badge_q = egui::Rect::from_min_size(egui::pos2(rect.right() - 126.0, rect.top() + 5.0), Vec2::new(120.0, 18.0));
                        p.rect_filled(badge_q, 4.0, theme.card_bg());
                        p.rect_stroke(badge_q, 4.0, Stroke::new(1.0, theme.card_border()), egui::StrokeKind::Inside);
                        p.text(
                            badge_q.center(),
                            egui::Align2::CENTER_CENTER,
                            "Canal Q (Cuadratura)",
                            egui::FontId::proportional(10.5),
                            q_col,
                        );

                        ui.add_space(8.0);

                        // Fila de controles de muestra responsiva (baja a la siguiente línea si el ancho es reducido)
                        ui.horizontal_wrapped(|ui| {
                            let btn = egui::Button::new(
                                RichText::new("▶ Iniciar Transmisión SDR")
                                    .size(11.5)
                                    .strong()
                                    .color(theme.on_accent_primary()),
                            )
                            .fill(theme.accent_primary())
                            .corner_radius(6.0);
                            let _ = ui.add(btn);

                            let pill_btn = egui::Button::new(
                                RichText::new("1. Elegir fuente")
                                    .size(11.5)
                                    .color(theme.accent_primary()),
                            )
                            .fill(theme.active_pill())
                            .stroke(Stroke::new(1.0_f32, theme.accent_primary()))
                            .corner_radius(6.0);
                            let _ = ui.add(pill_btn);

                            let badge_text = RichText::new("Fs: 250 kHz • Envolvente Activa")
                                .size(11.0)
                                .color(theme.text_secondary());
                            ui.label(badge_text);
                        });
                    });
                });
            ui.add_space(14.0);

            // =================================================================
            // 2. CONMUTADOR RÁPIDO DE MODO BASE (OSCURO / CLARO)
            // =================================================================
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Modo Rápido de Contraste").strong().size(14.0).color(theme.accent_primary()));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Alterne rápidamente entre el último tema oscuro y el último tema claro seleccionado:")
                                .size(12.0)
                                .color(theme.text_secondary()),
                        );
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            let dark_label = format!("{} Modo Oscuro", crate::icons::ICON_DARK_MODE.codepoint);
                            let dark_color = if self.dark_mode { theme.on_accent_primary() } else { theme.text_primary() };
                            if ui.selectable_label(self.dark_mode, RichText::new(dark_label).color(dark_color)).clicked() && !self.dark_mode {
                                self.toggle_dark_light();
                            }
                            let light_label = format!("{} Modo Claro", crate::icons::ICON_LIGHT_MODE.codepoint);
                            let light_color = if !self.dark_mode { theme.on_accent_primary() } else { theme.text_primary() };
                            if ui.selectable_label(!self.dark_mode, RichText::new(light_label).color(light_color)).clicked() && self.dark_mode {
                                self.toggle_dark_light();
                            }
                        });
                    });
                });
            ui.add_space(14.0);

            // =================================================================
            // 3. GALERÍA DE COMBINACIONES DE COLORES: TEMAS OSCUROS
            // =================================================================
            ui.label(RichText::new("Temas Oscuros").strong().size(15.0).color(theme.text_primary()));
            ui.label(
                RichText::new("Paletas de fondo oscuro diseñadas para trabajo nocturno y estaciones de radio:")
                    .size(12.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(8.0);

            for &t_id in ThemeId::all_dark() {
                let is_active = self.config.active_theme == t_id;
                let th_instance = AppTheme::new(t_id);

                Frame::new()
                    .fill(if is_active { theme.active_pill() } else { theme.card_bg() })
                    .stroke(Stroke::new(
                        if is_active { 1.5_f32 } else { 1.0_f32 },
                        if is_active { theme.accent_primary() } else { theme.card_border() },
                    ))
                    .corner_radius(8.0)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let card_w = ui.available_width();
                        let is_compact = card_w < 380.0;

                        if is_compact {
                            // En modo compacto, los botones bajan a la siguiente línea
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    // Muestras de color
                                    let swatches = th_instance.swatch_colors();
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        for col in swatches {
                                            let (sw_rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                                            ui.painter().rect_filled(sw_rect, 3.0, col);
                                            ui.painter().rect_stroke(sw_rect, 3.0, Stroke::new(1.0, Color32::from_black_alpha(40)), egui::StrokeKind::Inside);
                                        }
                                    });
                                    ui.add_space(6.0);
                                    ui.label(RichText::new(t_id.display_name()).strong().size(13.0).color(theme.text_primary()));
                                });
                                ui.add_space(4.0);
                                ui.label(RichText::new(t_id.description()).size(11.0).color(theme.text_secondary()));
                                ui.add_space(6.0);

                                if is_active {
                                    Self::render_active_badge(ui, theme);
                                } else {
                                    let btn = egui::Button::new(RichText::new("Seleccionar").size(11.5).color(theme.text_primary()))
                                        .fill(theme.surface_subtle())
                                        .stroke(Stroke::new(1.0, theme.card_border()))
                                        .min_size(Vec2::new(card_w, 28.0))
                                        .corner_radius(6.0);
                                    if ui.add(btn).clicked() {
                                        self.set_active_theme(t_id);
                                    }
                                }
                            });
                        } else {
                            ui.horizontal(|ui| {
                                // Tira de Muestras de Color (Color Swatch Strip)
                                let swatches = th_instance.swatch_colors();
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    for col in swatches {
                                        let (sw_rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), egui::Sense::hover());
                                        ui.painter().rect_filled(sw_rect, 3.0, col);
                                        ui.painter().rect_stroke(sw_rect, 3.0, Stroke::new(1.0, Color32::from_black_alpha(40)), egui::StrokeKind::Inside);
                                    }
                                });
                                ui.add_space(10.0);

                                // Nombre y Descripción con ancho flexible
                                let text_w = (card_w - 240.0).max(100.0);
                                ui.allocate_ui_with_layout(Vec2::new(text_w, 36.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.label(RichText::new(t_id.display_name()).strong().size(13.0).color(theme.text_primary()));
                                    ui.label(RichText::new(t_id.description()).size(11.5).color(theme.text_secondary()));
                                });

                                // Botón de Selección / Indicador de Activo a la derecha
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_active {
                                        Self::render_active_badge(ui, theme);
                                    } else {
                                        let btn = egui::Button::new(RichText::new("Seleccionar").size(11.5).color(theme.text_primary()))
                                            .fill(theme.surface_subtle())
                                            .stroke(Stroke::new(1.0, theme.card_border()))
                                            .min_size(Vec2::new(88.0, 26.0))
                                            .corner_radius(6.0);
                                        if ui.add(btn).clicked() {
                                            self.set_active_theme(t_id);
                                        }
                                    }
                                });
                            });
                        }
                    });
                ui.add_space(6.0);
            }
            ui.add_space(14.0);

            // =================================================================
            // 4. GALERÍA DE COMBINACIONES DE COLORES: TEMAS CLAROS
            // =================================================================
            ui.label(RichText::new("Temas Claros").strong().size(15.0).color(theme.text_primary()));
            ui.label(
                RichText::new("Paletas claras calibradas con alto contraste para aulas, proyecciones y ambientes iluminados:")
                    .size(12.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(8.0);

            for &t_id in ThemeId::all_light() {
                let is_active = self.config.active_theme == t_id;
                let th_instance = AppTheme::new(t_id);

                Frame::new()
                    .fill(if is_active { theme.active_pill() } else { theme.card_bg() })
                    .stroke(Stroke::new(
                        if is_active { 1.5_f32 } else { 1.0_f32 },
                        if is_active { theme.accent_primary() } else { theme.card_border() },
                    ))
                    .corner_radius(8.0)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let card_w = ui.available_width();
                        let is_compact = card_w < 380.0;

                        if is_compact {
                            // En modo compacto, los botones bajan a la siguiente línea
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    // Muestras de color
                                    let swatches = th_instance.swatch_colors();
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        for col in swatches {
                                            let (sw_rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                                            ui.painter().rect_filled(sw_rect, 3.0, col);
                                            ui.painter().rect_stroke(sw_rect, 3.0, Stroke::new(1.0, Color32::from_black_alpha(40)), egui::StrokeKind::Inside);
                                        }
                                    });
                                    ui.add_space(6.0);
                                    ui.label(RichText::new(t_id.display_name()).strong().size(13.0).color(theme.text_primary()));
                                });
                                ui.add_space(4.0);
                                ui.label(RichText::new(t_id.description()).size(11.0).color(theme.text_secondary()));
                                ui.add_space(6.0);

                                if is_active {
                                    Self::render_active_badge(ui, theme);
                                } else {
                                    let btn = egui::Button::new(RichText::new("Seleccionar").size(11.5).color(theme.text_primary()))
                                        .fill(theme.surface_subtle())
                                        .stroke(Stroke::new(1.0, theme.card_border()))
                                        .min_size(Vec2::new(card_w, 28.0))
                                        .corner_radius(6.0);
                                    if ui.add(btn).clicked() {
                                        self.set_active_theme(t_id);
                                    }
                                }
                            });
                        } else {
                            ui.horizontal(|ui| {
                                // Tira de Muestras de Color (Color Swatch Strip)
                                let swatches = th_instance.swatch_colors();
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    for col in swatches {
                                        let (sw_rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), egui::Sense::hover());
                                        ui.painter().rect_filled(sw_rect, 3.0, col);
                                        ui.painter().rect_stroke(sw_rect, 3.0, Stroke::new(1.0, Color32::from_black_alpha(40)), egui::StrokeKind::Inside);
                                    }
                                });
                                ui.add_space(10.0);

                                // Nombre y Descripción con ancho flexible
                                let text_w = (card_w - 240.0).max(100.0);
                                ui.allocate_ui_with_layout(Vec2::new(text_w, 36.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.label(RichText::new(t_id.display_name()).strong().size(13.0).color(theme.text_primary()));
                                    ui.label(RichText::new(t_id.description()).size(11.5).color(theme.text_secondary()));
                                });

                                // Botón de Selección / Indicador de Activo a la derecha
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_active {
                                        Self::render_active_badge(ui, theme);
                                    } else {
                                        let btn = egui::Button::new(RichText::new("Seleccionar").size(11.5).color(theme.text_primary()))
                                            .fill(theme.surface_subtle())
                                            .stroke(Stroke::new(1.0, theme.card_border()))
                                            .min_size(Vec2::new(88.0, 26.0))
                                            .corner_radius(6.0);
                                        if ui.add(btn).clicked() {
                                            self.set_active_theme(t_id);
                                        }
                                    }
                                });
                            });
                        }
                    });
                ui.add_space(6.0);
            }
            ui.add_space(14.0);

            // =================================================================
            // 5. PALETAS DE CASCADA ESPECTRAL / WATERFALL
            // =================================================================
            ui.label(RichText::new("Paleta de Cascada Espectral (Waterfall RF)").strong().size(15.0).color(theme.text_primary()));
            ui.label(
                RichText::new("Mapa de color térmico utilizado para representar la densidad espectral de potencia:")
                    .size(12.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(8.0);

            for &palette in WaterfallPalette::all() {
                let is_active = self.config.waterfall_palette == palette;

                Frame::new()
                    .fill(if is_active { theme.active_pill() } else { theme.card_bg() })
                    .stroke(Stroke::new(
                        if is_active { 1.5_f32 } else { 1.0_f32 },
                        if is_active { theme.accent_primary() } else { theme.card_border() },
                    ))
                    .corner_radius(8.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let card_w = ui.available_width();
                        let is_compact = card_w < 380.0;

                        if is_compact {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    // Miniatura de Gradiente en tiempo real
                                    let (grad_rect, _) = ui.allocate_exact_size(Vec2::new(80.0, 16.0), egui::Sense::hover());
                                    let p = ui.painter();
                                    let steps = 30;
                                    let w_step = grad_rect.width() / steps as f32;
                                    for s in 0..steps {
                                        let t_val = s as f32 / (steps - 1) as f32;
                                        let [r, g, b, _] = palette.color(t_val);
                                        let x0 = grad_rect.left() + s as f32 * w_step;
                                        let x1 = x0 + w_step + 0.5;
                                        p.rect_filled(
                                            egui::Rect::from_min_max(egui::Pos2::new(x0, grad_rect.top()), egui::Pos2::new(x1, grad_rect.bottom())),
                                            0.0,
                                            Color32::from_rgb(r, g, b),
                                        );
                                    }
                                    p.rect_stroke(grad_rect, 2.0, Stroke::new(1.0, Color32::from_black_alpha(60)), egui::StrokeKind::Inside);

                                    ui.add_space(8.0);
                                    ui.label(RichText::new(palette.name()).strong().size(12.5).color(theme.text_primary()));
                                });
                                ui.add_space(6.0);

                                if is_active {
                                    Self::render_active_badge(ui, theme);
                                } else {
                                    let btn = egui::Button::new(RichText::new("Seleccionar").size(11.5))
                                        .min_size(Vec2::new(card_w, 28.0))
                                        .corner_radius(6.0);
                                    if ui.add(btn).clicked() {
                                        self.set_waterfall_palette(palette);
                                    }
                                }
                            });
                        } else {
                            ui.horizontal(|ui| {
                                // Miniatura de Gradiente en tiempo real
                                let (grad_rect, _) = ui.allocate_exact_size(Vec2::new(90.0, 16.0), egui::Sense::hover());
                                let p = ui.painter();
                                let steps = 40;
                                let w_step = grad_rect.width() / steps as f32;
                                for s in 0..steps {
                                    let t_val = s as f32 / (steps - 1) as f32;
                                    let [r, g, b, _] = palette.color(t_val);
                                    let x0 = grad_rect.left() + s as f32 * w_step;
                                    let x1 = x0 + w_step + 0.5;
                                    p.rect_filled(
                                        egui::Rect::from_min_max(egui::Pos2::new(x0, grad_rect.top()), egui::Pos2::new(x1, grad_rect.bottom())),
                                        0.0,
                                        Color32::from_rgb(r, g, b),
                                    );
                                }
                                p.rect_stroke(grad_rect, 2.0, Stroke::new(1.0, Color32::from_black_alpha(60)), egui::StrokeKind::Inside);

                                ui.add_space(10.0);
                                ui.label(RichText::new(palette.name()).strong().size(12.5).color(theme.text_primary()));

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_active {
                                        Self::render_active_badge(ui, theme);
                                    } else {
                                        let btn = egui::Button::new(RichText::new("Seleccionar").size(11.5))
                                            .min_size(Vec2::new(88.0, 26.0))
                                            .corner_radius(6.0);
                                        if ui.add(btn).clicked() {
                                            self.set_waterfall_palette(palette);
                                        }
                                    }
                                });
                            });
                        }
                    });
                ui.add_space(6.0);
            }
        });
    }

    /// Dibuja el badge o píldora de "ACTIVO" con icono vectorial garantizado (evita glifos rotos □)
    fn render_active_badge(ui: &mut Ui, theme: &AppTheme) {
        let badge_size = Vec2::new(82.0, 24.0);
        let (rect, _) = ui.allocate_exact_size(badge_size, egui::Sense::hover());

        // Fondo y borde del badge activo con contraste sólido y legible
        let badge_bg = if theme.is_dark() {
            theme.accent_primary().gamma_multiply(0.22)
        } else {
            theme.accent_primary().gamma_multiply(0.14)
        };
        ui.painter().rect_filled(rect, 12.0, badge_bg);
        ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.2, theme.accent_primary()), egui::StrokeKind::Inside);

        // Icono vectorial de verificación (✓)
        let check_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 14.0, rect.center().y),
            Vec2::new(14.0, 14.0),
        );
        crate::icons::draw_check_icon(ui, check_rect, theme.accent_primary());

        // Texto ACTIVO con espaciado óptimo
        ui.painter().text(
            egui::pos2(rect.left() + 26.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "ACTIVO",
            egui::FontId::proportional(11.0),
            theme.accent_primary(),
        );
    }

    fn render_settings_general(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Rutas y Salidas").strong().size(18.0).color(theme.text_primary()));
            ui.label(
                RichText::new("Configure el almacenamiento de señales y exportaciones en disco.")
                    .size(13.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(14.0);

            // Tarjeta de almacenamiento
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Carpeta Base de Exportación y Señales").strong().size(14.0).color(theme.accent_blue()));
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Los archivos preprocesados, audios intermedios y archivos I/Q se organizarán automáticamente en subcarpetas dentro de esta ruta:",
                            )
                            .size(12.0)
                            .color(theme.text_secondary()),
                        );
                        ui.add_space(8.0);

                        ui.add(
                            egui::Label::new(
                                RichText::new(self.config.default_output_dir.display().to_string())
                                    .monospace()
                                    .size(11.5)
                                    .color(theme.text_primary()),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);

                        ui.horizontal_wrapped(|ui| {
                            if ui.button(format!("{} Cambiar Carpeta...", crate::icons::ICON_FOLDER_OPEN.codepoint)).clicked() {
                                if let Some(new_dir) = crate::file_dialog::FileDialog::new().pick_folder() {
                                    self.config.default_output_dir = new_dir;
                                    self.config.ensure_directories_exist();
                                    self.config.save();
                                }
                            }

                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                if ui.button(format!("{} Abrir Carpeta Base", crate::icons::ICON_FOLDER.codepoint)).clicked() {
                                    let _ = crate::utils::open_folder(&self.config.default_output_dir);
                                }
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(RichText::new("Estructura de subcarpetas creadas automáticamente:").strong().size(12.0));
                        let subdirs = [
                            ("noaa_apt/", "Imágenes preprocesadas a 909px, compuestos APT y audios AM 2400 Hz"),
                            ("meteor_lrpt/", "Imágenes RGB/IR, tramas CCSDS 72k y archivos I/Q OQPSK"),
                            ("iss_sstv/", "Imágenes de la ISS y señales moduladas en Robot 36 / PD 120"),
                            ("generic_sstv/", "Imágenes y audios SSTV en modos Martin, Scottie, Robot, PD, BW"),
                            ("generic_fm/", "Señales FM banda ancha y banda estrecha"),
                            ("generic_am/", "Señales AM DSB-FC, DSB-SC y SSB"),
                            ("generic_iq/", "Archivos I/Q convertidos o acondicionados"),
                        ];

                        for (sub, desc) in subdirs {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("* {}", sub)).monospace().strong().color(theme.accent_blue()));
                                ui.add(egui::Label::new(RichText::new(desc).size(11.5).color(theme.text_secondary())).wrap());
                            });
                            ui.add_space(2.0);
                        }
                    });
                });

            ui.add_space(14.0);

            // Tarjeta de aspectos legales y didácticos de transmisión SDR
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Aviso Legal y Uso Responsable de Radiofrecuencia").strong().size(14.0).color(theme.accent_blue()));
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Signals SDR ha sido diseñado exclusivamente para fines formativos, de investigación académica \
                                     y experimentación de radioaficionados autorizados. \
                                     Al transmitir con dispositivos SDR (HackRF, bladeRF, USRP):",
                                )
                                .size(12.0),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(RichText::new("- Verifique las regulaciones de telecomunicaciones de su país.").size(12.0)).wrap());
                        ui.add(egui::Label::new(RichText::new("- Para pruebas de laboratorio sin licencia, utilice siempre cargas ficticias (Dummy Load) o atenuadores coaxiales directos.").size(12.0)).wrap());
                        ui.add(egui::Label::new(RichText::new("- No transmita en frecuencias satelitales oficiales sobre el aire sin la debida coordinación.").size(12.0)).wrap());
                    });
                });
        });
    }

    fn render_settings_soapy(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            let (title_text, subtitle_text, card_title, card_desc, scan_btn_text, not_found_msg) = if cfg!(target_os = "windows") {
                (
                    "Controlador SoapySDR (Radioconda / PothosSDR)",
                    "Configuración de rutas dinámicas de SoapySDR para la detección de dispositivos SDR en Windows.",
                    "Ruta de Bibliotecas SoapySDR (Windows)",
                    "En Windows, los controladores SDR de SoapySDR se instalan habitualmente a través de PothosSDR \
                     (ej. 'C:\\Program Files\\PothosSDR\\bin') o Radioconda (ej. 'C:\\Users\\<usuario>\\radioconda\\Library\\bin'). \
                     Estas carpetas contienen SoapySDR.dll y los módulos para PlutoSDR, LimeSDR, HackRF, Airspy, RTL-SDR y bladeRF. \
                     Si no están en el PATH global, Signals SDR puede detectarlas y cargarlas automáticamente en tiempo de ejecución.",
                    "Detectar Radioconda y PothosSDR en el Sistema",
                    "No se encontraron instalaciones automáticas de Radioconda ni PothosSDR en las rutas estándar. Puedes indicar la carpeta manualmente abajo.",
                )
            } else {
                (
                    "Controlador SoapySDR (Sistema / Radioconda)",
                    "Configuración de rutas y módulos de SoapySDR para la detección de dispositivos SDR en Linux.",
                    "Ruta de Bibliotecas y Módulos SoapySDR",
                    "En Linux, SoapySDR se instala habitualmente mediante el gestor de paquetes \
                     (ej. Fedora/RHEL: 'SoapySDR', 'soapy-*'; Ubuntu/Debian: 'libsoapysdr-dev', 'soapysdr-tools', 'soapysdr-module-*') \
                     o mediante Radioconda (ej. '~/radioconda/lib'). Esta configuración permite localizar libSoapySDR.so, SoapySDRUtil o carpetas de módulos personalizados.",
                    "Detectar SoapySDR y Radioconda en el Sistema",
                    "No se encontraron instalaciones de SoapySDR en las rutas estándar del sistema ni en Radioconda. Puedes indicar la carpeta manualmente abajo.",
                )
            };

            ui.label(RichText::new(title_text).strong().size(18.0).color(theme.text_primary()));
            ui.label(
                RichText::new(subtitle_text)
                    .size(13.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(14.0);

            let is_available = crate::sdr::is_soapy_available();
            let status_bg = if is_available {
                if theme.is_dark() { Color32::from_rgb(10, 32, 18) } else { Color32::from_rgb(235, 250, 240) }
            } else {
                theme.status_warning_bg()
            };
            let status_stroke = if is_available {
                theme.status_success()
            } else {
                theme.status_warning()
            };

            Frame::new()
                .fill(status_bg)
                .stroke(Stroke::new(1.0, status_stroke))
                .corner_radius(8.0)
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let icon = if is_available { crate::icons::ICON_CHECK_CIRCLE.codepoint } else { crate::icons::ICON_INFO.codepoint };
                        ui.label(RichText::new(icon).size(18.0).color(status_stroke));
                        ui.vertical(|ui| {
                            if is_available {
                                ui.label(RichText::new("SoapySDR activo y vinculado correctamente").strong().color(status_stroke));
                                ui.label(RichText::new("Las librerías dinámicas están disponibles en memoria. Seify puede detectar y transmitir con PlutoSDR, LimeSDR, bladeRF y USRP.").size(12.0).color(theme.text_secondary()));
                            } else {
                                ui.label(RichText::new("SoapySDR no detectado en el sistema actualmente").strong().color(status_stroke));
                                ui.label(RichText::new("No se encontró SoapySDR.dll en el PATH ni en las carpetas estándar. Si vas a usar transceptores SoapySDR (PlutoSDR, LimeSDR, bladeRF), instala PothosSDR o Radioconda con 'scripts/instalar-controladores-sdr.bat' o indica la ruta abajo. Para HackRF One nativo por USB, simulador Dummy y RTL-TCP por red, ¡no necesitas instalar nada!").size(12.0).color(theme.text_secondary()));
                            }
                        });
                    });
                });

            ui.add_space(12.0);

            // Auto-escanear instalaciones SoapySDR la primera vez que se abre esta pestaña
            if !self.desktop_nav.soapy_scan_done {
                self.desktop_nav.soapy_scan_done = true;
                let active_ref = self.config.soapy_search_path.as_deref();
                self.desktop_nav.detected_soapy_installations = scan_all_soapy_installations(active_ref);
            }

            // Diagnóstico de versión y módulos SoapySDR
            if is_available && self.desktop_nav.soapy_diagnostics.is_none() {
                self.desktop_nav.soapy_diagnostics = Some(inspect_soapy_diagnostics(
                    self.config.soapy_search_path.as_deref(),
                ));
            }
            if let Some(diag) = &self.desktop_nav.soapy_diagnostics {
                Frame::new()
                    .fill(theme.card_bg())
                    .stroke(Stroke::new(1.0_f32, theme.card_border()))
                    .corner_radius(8.0)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Diagnóstico de Módulos SoapySDR").strong().size(13.0).color(theme.text_primary()));
                                if let Some(ver) = &diag.version {
                                    ui.label(RichText::new(format!("(v{})", ver.trim_start_matches('v'))).size(12.0).monospace().color(theme.accent_blue()));
                                }
                            });
                            ui.add_space(4.0);
                            if diag.modules.is_empty() {
                                let hint = if cfg!(target_os = "windows") {
                                    "No se detectaron módulos de hardware (drivers) en SoapySDR. Asegúrate de que la carpeta de módulos esté vinculada."
                                } else {
                                    "No se detectaron módulos de hardware (No modules found). Instala drivers como 'soapy-rtlsdr', 'soapy-hackrf' (Fedora/DNF) o 'soapysdr-module-*' (Ubuntu/Debian), o usa Radioconda."
                                };
                                ui.label(RichText::new(hint).size(11.5).color(theme.status_warning()));
                            } else {
                                ui.label(
                                    RichText::new(format!("Módulos detectados ({}): {}", diag.modules.len(), diag.modules.join(", ")))
                                        .size(11.5)
                                        .color(theme.text_secondary()),
                                );
                            }
                            if !diag.search_paths.is_empty() {
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(format!("Rutas de módulos: {}", diag.search_paths.join(" | ")))
                                        .size(11.0)
                                        .monospace()
                                        .color(theme.text_secondary()),
                                );
                            }
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                const SDR_DRIVERS: &[(&str, &[&str])] = &[
                                    ("RTL-SDR", &["rtlsdr"]),
                                    ("HackRF", &["hackrf"]),
                                    ("PlutoSDR", &["pluto"]),
                                    ("LimeSDR", &["lms7", "lime"]),
                                    ("bladeRF", &["bladerf"]),
                                    ("USRP", &["uhd"]),
                                    ("Airspy", &["airspy"]),
                                ];
                                for &(label, patterns) in SDR_DRIVERS {
                                    let present = diag.modules.iter().any(|m| {
                                        let lower = m.to_lowercase();
                                        patterns.iter().any(|p| lower.contains(p))
                                    });
                                    let (icon, color) = if present {
                                        (crate::icons::ICON_CHECK_CIRCLE.codepoint, theme.status_success())
                                    } else {
                                        (crate::icons::ICON_INFO.codepoint, theme.text_secondary())
                                    };
                                    Frame::new()
                                        .fill(theme.surface_container_high())
                                        .stroke(Stroke::new(1.0, if present { color } else { theme.card_border() }))
                                        .corner_radius(6.0)
                                        .inner_margin(egui::Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                ui.label(RichText::new(icon).size(13.0).color(color));
                                                ui.label(RichText::new(label).size(11.5).color(if present { theme.text_primary() } else { theme.text_secondary() }));
                                            });
                                        });
                                }
                            });
                        });
                    });
                ui.add_space(12.0);
            }

            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new(card_title).strong().size(14.0).color(theme.accent_blue()));
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(card_desc)
                                .size(12.0)
                                .color(theme.text_secondary())
                            )
                            .wrap()
                        );
                        ui.add_space(10.0);

                        // Botón principal destacado para detectar SoapySDR
                        ui.horizontal_wrapped(|ui| {
                            let scan_btn = egui::Button::new(
                                RichText::new(format!("{} {}", crate::icons::ICON_SEARCH.codepoint, scan_btn_text))
                                    .size(13.0)
                                    .strong()
                                    .color(Color32::WHITE)
                            )
                            .fill(theme.accent_blue())
                            .corner_radius(6.0);

                            if ui.add(scan_btn).clicked() {
                                let active_ref = self.config.soapy_search_path.as_deref();
                                self.desktop_nav.detected_soapy_installations = scan_all_soapy_installations(active_ref);
                                self.desktop_nav.soapy_diagnostics = Some(inspect_soapy_diagnostics(active_ref));
                                if self.desktop_nav.detected_soapy_installations.is_empty() {
                                    self.desktop_nav.soapy_test_status = Some((
                                        not_found_msg.to_string(),
                                        false,
                                    ));
                                } else {
                                    self.desktop_nav.soapy_test_status = Some((
                                        format!("¡Se encontraron {} instalación(es) de SoapySDR en su equipo! Seleccione cuál desea utilizar.", self.desktop_nav.detected_soapy_installations.len()),
                                        true,
                                    ));
                                }
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(RichText::new("Instalaciones Detectadas en el Sistema").strong().size(13.5).color(theme.accent_blue()));
                        ui.add_space(4.0);

                        // Escaneo automático inicial
                        if !self.desktop_nav.soapy_scan_done {
                            self.desktop_nav.soapy_scan_done = true;
                            let active_ref = self.config.soapy_search_path.as_deref();
                            self.desktop_nav.detected_soapy_installations = scan_all_soapy_installations(active_ref);
                        }

                        let mut selected_to_use: Option<(String, String)> = None;

                        if self.desktop_nav.detected_soapy_installations.is_empty() {
                            ui.label(
                                RichText::new("No se han escaneado instalaciones aún o no se encontraron en las rutas habituales. Haz clic en 'Detectar Radioconda y PothosSDR en el Sistema' o ingresa la ruta manual abajo.")
                                    .size(11.5)
                                    .color(theme.text_secondary())
                            );
                        } else {
                            ui.label(
                                RichText::new("Selecciona cuál de las instalaciones detectadas deseas activar para transmitir con SoapySDR:")
                                    .size(11.5)
                                    .color(theme.text_secondary())
                            );
                            ui.add_space(4.0);

                            for inst in &self.desktop_nav.detected_soapy_installations {
                                let is_active = inst.is_active || self.config.soapy_search_path.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(&inst.path));
                                Frame::new()
                                    .fill(if is_active { theme.active_pill() } else { theme.card_bg() })
                                    .stroke(Stroke::new(1.0, if is_active { theme.accent_primary() } else { theme.card_border() }))
                                    .corner_radius(6.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let card_w = ui.available_width();
                                        let is_compact = card_w < 440.0;

                                        let icon = if inst.name.to_lowercase().contains("pothos") {
                                            crate::icons::ICON_RADIO.codepoint
                                        } else {
                                            crate::icons::ICON_TUNE.codepoint
                                        };

                                        if is_compact {
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new(icon).size(18.0).color(if is_active { theme.accent_primary() } else { theme.text_secondary() }));
                                                    ui.label(RichText::new(&inst.name).strong().size(13.0).color(theme.text_primary()));
                                                });
                                                ui.add_space(2.0);
                                                ui.label(RichText::new(&inst.path).size(11.0).monospace().color(theme.text_secondary()));
                                                ui.add_space(6.0);

                                                if is_active {
                                                    Self::render_active_badge(ui, theme);
                                                } else {
                                                    let use_btn = egui::Button::new(
                                                        RichText::new("Seleccionar y Usar").size(11.5).strong().color(theme.on_accent_primary())
                                                    )
                                                    .fill(theme.accent_primary())
                                                    .min_size(Vec2::new(card_w, 28.0))
                                                    .corner_radius(6.0);

                                                    if ui.add(use_btn).clicked() {
                                                        selected_to_use = Some((inst.name.clone(), inst.path.clone()));
                                                    }
                                                }
                                            });
                                        } else {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(icon).size(18.0).color(if is_active { theme.accent_primary() } else { theme.text_secondary() }));

                                                let text_w = (card_w - 180.0).max(120.0);
                                                ui.allocate_ui_with_layout(Vec2::new(text_w, 36.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                                    ui.label(RichText::new(&inst.name).strong().size(13.0).color(theme.text_primary()));
                                                    ui.label(RichText::new(&inst.path).size(11.0).monospace().color(theme.text_secondary()));
                                                });

                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if is_active {
                                                        Self::render_active_badge(ui, theme);
                                                    } else {
                                                        let use_btn = egui::Button::new(
                                                            RichText::new("Seleccionar y Usar").size(11.5).strong().color(theme.on_accent_primary())
                                                        )
                                                        .fill(theme.accent_primary())
                                                        .min_size(Vec2::new(130.0, 26.0))
                                                        .corner_radius(6.0);

                                                        if ui.add(use_btn).clicked() {
                                                            selected_to_use = Some((inst.name.clone(), inst.path.clone()));
                                                        }
                                                    }
                                                });
                                            });
                                        }
                                    });
                                ui.add_space(6.0);
                            }
                        }

                        if let Some((name, path)) = selected_to_use {
                            self.desktop_nav.soapy_path_input = path.clone();
                            self.config.soapy_search_path = Some(path.clone());
                            self.config.apply_environment();
                            self.config.save();
                            self.desktop_nav.soapy_diagnostics = Some(inspect_soapy_diagnostics(Some(&path)));
                            for item in &mut self.desktop_nav.detected_soapy_installations {
                                item.is_active = item.path.eq_ignore_ascii_case(&path);
                            }
                            self.desktop_nav.soapy_test_status = Some((
                                format!("¡Controlador cambiado a {} y aplicado al entorno de ejecución con éxito!: {}", name, path),
                                true,
                            ));
                        }

                        ui.add_space(10.0);
                        ui.label(RichText::new("Ruta manual personalizada:").strong().size(12.5).color(theme.text_primary()));
                        ui.label(RichText::new("Si tienes una versión personalizada de SoapySDR en otra carpeta o disco:").size(11.5).color(theme.text_secondary()));
                        ui.add_space(4.0);

                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.desktop_nav.soapy_path_input)
                                    .hint_text(if cfg!(target_os = "windows") {
                                        "Ej: C:\\Program Files\\PothosSDR\\bin o C:\\Users\\USUARIO\\radioconda\\Library\\bin"
                                    } else {
                                        "Ej: /usr/lib/x86_64-linux-gnu o ~/radioconda/lib"
                                    })
                                    .desired_width((ui.available_width() - 320.0).clamp(180.0, 420.0)),
                            );

                            let browse_btn = egui::Button::new(
                                RichText::new(format!("{} Examinar Carpeta...", crate::icons::ICON_FOLDER_OPEN.codepoint))
                                    .size(12.0)
                                    .color(theme.text_primary())
                            )
                            .fill(theme.surface_container_high())
                            .stroke(Stroke::new(1.0_f32, theme.card_border()))
                            .corner_radius(6.0);

                            if ui.add(browse_btn).clicked() {
                                if let Some(folder) = crate::file_dialog::FileDialog::new().pick_folder() {
                                    let mut resolved = folder;
                                    if !resolved.join("SoapySDR.dll").exists() && !resolved.join("SoapySDRUtil.exe").exists() {
                                        if resolved.join("Library").join("bin").join("SoapySDR.dll").exists() {
                                            resolved = resolved.join("Library").join("bin");
                                        } else if resolved.join("bin").join("SoapySDR.dll").exists() {
                                            resolved = resolved.join("bin");
                                        }
                                    }
                                    self.desktop_nav.soapy_path_input = resolved.display().to_string();
                                }
                            }

                            let save_btn = egui::Button::new(
                                RichText::new(format!("{} Guardar y Aplicar", crate::icons::ICON_SAVE.codepoint))
                                    .strong()
                                    .size(12.0)
                                    .color(theme.on_accent_primary())
                            )
                            .fill(theme.accent_primary())
                            .corner_radius(6.0);

                            if ui.add(save_btn).clicked() {
                                let mut path_to_save = self.desktop_nav.soapy_path_input.trim().to_string();
                                if !path_to_save.is_empty() {
                                    let p = std::path::PathBuf::from(&path_to_save);
                                    if !p.join("SoapySDR.dll").exists() && !p.join("SoapySDRUtil.exe").exists() {
                                        if p.join("Library").join("bin").join("SoapySDR.dll").exists() {
                                            path_to_save = p.join("Library").join("bin").display().to_string();
                                            self.desktop_nav.soapy_path_input = path_to_save.clone();
                                        } else if p.join("bin").join("SoapySDR.dll").exists() {
                                            path_to_save = p.join("bin").display().to_string();
                                            self.desktop_nav.soapy_path_input = path_to_save.clone();
                                        }
                                    }
                                    self.config.soapy_search_path = Some(path_to_save);
                                } else {
                                    self.config.soapy_search_path = None;
                                }
                                self.config.apply_environment();
                                self.config.save();
                                self.desktop_nav.soapy_diagnostics = Some(inspect_soapy_diagnostics(
                                    self.config.soapy_search_path.as_deref(),
                                ));
                                self.desktop_nav.soapy_test_status = Some(("Ruta guardada y aplicada al entorno de ejecución.".to_string(), true));
                            }

                            if self.config.soapy_search_path.is_some() {
                                let reset_btn = egui::Button::new(
                                    RichText::new("Restablecer automático")
                                        .size(12.0)
                                        .color(theme.text_secondary())
                                )
                                .fill(theme.surface_container_high())
                                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                                .corner_radius(6.0);

                                if ui.add(reset_btn).clicked() {
                                    self.config.soapy_search_path = None;
                                    self.desktop_nav.soapy_path_input.clear();
                                    self.config.apply_environment();
                                    self.config.save();
                                    self.desktop_nav.soapy_diagnostics = Some(inspect_soapy_diagnostics(None));
                                    self.desktop_nav.soapy_test_status = Some(("Configuración restablecida a detección automática del sistema.".to_string(), true));
                                }
                            }

                            let test_btn = egui::Button::new(
                                RichText::new(format!("{} Probar Detección", crate::icons::ICON_TUNE.codepoint))
                                    .size(12.0)
                                    .color(theme.text_primary())
                            )
                            .fill(theme.surface_container_high())
                            .stroke(Stroke::new(1.0_f32, theme.card_border()))
                            .corner_radius(6.0);

                            if ui.add(test_btn).clicked() {
                                let (msg, is_ok) = test_soapy_detection(&self.desktop_nav.soapy_path_input);
                                self.desktop_nav.soapy_test_status = Some((msg, is_ok));
                            }
                        });

                        if let Some((ref msg, is_ok)) = self.desktop_nav.soapy_test_status {
                            ui.add_space(10.0);
                            let color = if is_ok {
                                theme.status_success()
                            } else {
                                theme.accent_red()
                            };
                            let box_bg = if is_ok {
                                if theme.is_dark() { Color32::from_rgb(10, 30, 20) } else { Color32::from_rgb(235, 250, 240) }
                            } else {
                                if theme.is_dark() { Color32::from_rgb(35, 15, 15) } else { Color32::from_rgb(254, 242, 242) }
                            };
                            Frame::new()
                                .fill(box_bg)
                                .stroke(Stroke::new(1.0_f32, color))
                                .corner_radius(6.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.add(egui::Label::new(RichText::new(msg).size(12.0).color(color)).wrap());
                                });
                        }
                    });
                });
        });
    }

    fn render_settings_license(&mut self, ui: &mut Ui, theme: &AppTheme) {
        const LICENSE_TEXT: &str = include_str!("../LICENSE");

        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Licencia de Software").strong().size(18.0).color(theme.text_primary()));
            ui.label(
                RichText::new("Signals SDR es software libre distribuido bajo los términos de la GNU General Public License v3 (GPLv3).")
                    .size(13.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(14.0);

            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{} GNU General Public License v3", crate::icons::ICON_DESCRIPTION.codepoint))
                                    .strong()
                                    .size(15.0)
                                    .color(theme.accent_blue()),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let copy_btn = egui::Button::new(
                                    RichText::new(format!("{} Copiar Licencia Completa", crate::icons::ICON_CONTENT_COPY.codepoint)).size(12.0)
                                )
                                .fill(theme.surface_subtle())
                                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                                .corner_radius(6.0);

                                if ui.add(copy_btn).clicked() {
                                    ui.ctx().copy_text(LICENSE_TEXT.to_string());
                                    self.desktop_nav.license_copied_feedback = true;
                                }
                            });
                        });

                        if self.desktop_nav.license_copied_feedback {
                            ui.add_space(4.0);
                            ui.label(RichText::new("¡Texto completo de la licencia GPLv3 copiado al portapapeles!").size(12.0).color(theme.status_success()));
                        }

                        ui.add_space(10.0);

                        let bg_box = if theme.is_dark() { theme.surface_subtle() } else { Color32::from_rgb(243, 244, 246) };
                        Frame::new()
                            .fill(bg_box)
                            .stroke(Stroke::new(1.0_f32, theme.card_border()))
                            .corner_radius(6.0)
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ScrollArea::vertical()
                                    .max_height(480.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(LICENSE_TEXT)
                                                    .monospace()
                                                    .size(11.5)
                                                    .color(theme.text_primary())
                                            )
                                            .wrap()
                                        );
                                    });
                            });
                    });
                });
        });
    }

    fn render_settings_about(&mut self, ui: &mut Ui, theme: &AppTheme) {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Acerca de Signals SDR").strong().size(18.0).color(theme.text_primary()));
            ui.label(
                RichText::new("Información del proyecto, repositorio de código abierto y contribuciones.")
                    .size(13.0)
                    .color(theme.text_secondary()),
            );
            ui.add_space(14.0);

            // Tarjeta de identidad
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(16.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Image::new(egui::include_image!("../assets/icon_256.png"))
                                .fit_to_exact_size(egui::vec2(64.0, 64.0))
                                .corner_radius(10.0),
                        );
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Signals SDR").strong().size(19.0).color(theme.text_primary()));
                                ui.label(
                                    RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                        .size(11.5)
                                        .color(theme.accent_blue())
                                        .monospace(),
                                );
                            });
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new("Suite integral de DSP, telemetría satelital y transmisión SDR para radioaficionados y docencia.")
                                    .size(12.5)
                                    .color(theme.text_secondary()),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Licencia: GPLv3").size(11.5).color(theme.text_secondary()));
                                ui.label(RichText::new("•").size(10.0).color(theme.text_secondary()));
                                ui.label(RichText::new("Escrito en Rust").size(11.5).color(theme.text_secondary()));
                            });
                        });
                    });
                });

            ui.add_space(14.0);

            // Tarjeta de enlaces GitHub
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0_f32, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(14.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Repositorio y Código Fuente").strong().size(14.0).color(theme.accent_blue()));
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("El código fuente completo de Signals SDR está disponible públicamente en GitHub:")
                                .size(12.0)
                                .color(theme.text_secondary()),
                        );
                        ui.add_space(10.0);

                        ui.horizontal_wrapped(|ui| {
                            let repo_btn = egui::Button::new(
                                RichText::new(format!("{} Abrir Repositorio en GitHub", crate::icons::ICON_OPEN_IN_NEW.codepoint))
                                    .strong()
                                    .size(12.5)
                                    .color(theme.on_accent_primary()),
                            )
                            .fill(theme.accent_blue())
                            .corner_radius(6.0)
                            .min_size(Vec2::new(220.0, 34.0));

                            if ui.add(repo_btn).clicked() {
                                crate::utils::open_path_or_url("https://github.com/tcasaniv/signals-sdr");
                            }

                            let issues_btn = egui::Button::new(
                                RichText::new(format!("{} Reportar Problema en GitHub Issues", crate::icons::ICON_FEEDBACK.codepoint))
                                    .size(12.5)
                                    .color(theme.text_primary()),
                            )
                            .fill(theme.surface_subtle())
                            .stroke(Stroke::new(1.0_f32, theme.card_border()))
                            .corner_radius(6.0)
                            .min_size(Vec2::new(220.0, 34.0));

                            if ui.add(issues_btn).clicked() {
                                crate::utils::open_path_or_url("https://github.com/tcasaniv/signals-sdr/issues");
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("URL:").size(11.5).color(theme.text_secondary()));
                            if ui.link("https://github.com/tcasaniv/signals-sdr").clicked() {
                                crate::utils::open_path_or_url("https://github.com/tcasaniv/signals-sdr");
                            }
                        });
                    });
                });
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn inspect_soapy_diagnostics(active_path: Option<&str>) -> crate::ui::desktop_nav::SoapyDiagnostics {
    let mut diag = crate::ui::desktop_nav::SoapyDiagnostics::default();

    // 1. Intentar ejecutar SoapySDRUtil --info para obtener versión y rutas de búsqueda
    let util_cmd = if let Some(p) = active_path {
        let candidate = std::path::PathBuf::from(p).join(if cfg!(target_os = "windows") { "SoapySDRUtil.exe" } else { "SoapySDRUtil" });
        if candidate.exists() { candidate.display().to_string() } else { "SoapySDRUtil".to_string() }
    } else {
        "SoapySDRUtil".to_string()
    };

    if let Ok(output) = std::process::Command::new(&util_cmd).arg("--info").output() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("Lib Version:") {
                diag.version = Some(rest.trim().to_string());
            } else if let Some(rest) = trimmed.strip_prefix("Search path:") {
                let path_str = rest.trim().to_string();
                if !path_str.is_empty() && !path_str.ends_with("(missing)") && !diag.search_paths.contains(&path_str) {
                    diag.search_paths.push(path_str);
                }
            }
        }
    }

    // 2. Escanear módulos en los Search paths reportados y en <active_path>/SoapySDR/modules*
    let mut module_dirs: Vec<std::path::PathBuf> = diag
        .search_paths
        .iter()
        .map(|s| s.split(" (").next().unwrap_or(s).trim())
        .map(std::path::PathBuf::from)
        .collect();

    let resolved_active = active_path
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(crate::config::AppConfig::find_system_soapy_path);

    if let Some(p) = resolved_active {
        let soapy_dir = p.join("SoapySDR");
        if soapy_dir.is_dir() && !module_dirs.contains(&soapy_dir) {
            module_dirs.push(soapy_dir.clone());
        }
        if let Ok(entries) = std::fs::read_dir(&soapy_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && !module_dirs.contains(&path) {
                    module_dirs.push(path);
                }
            }
        }
    }

    let mut seen_mods = std::collections::HashSet::new();
    for dir in module_dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        let is_mod = name.ends_with(".so") || name.ends_with(".dll") || name.ends_with(".dylib");
                        if is_mod && seen_mods.insert(name.to_string()) {
                            diag.modules.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    diag.modules.sort();
    diag
}

#[cfg(target_arch = "wasm32")]
fn inspect_soapy_diagnostics(_active_path: Option<&str>) -> crate::ui::desktop_nav::SoapyDiagnostics {
    crate::ui::desktop_nav::SoapyDiagnostics::default()
}

#[cfg(not(target_arch = "wasm32"))]
fn dir_has_soapy_binaries(dir: &std::path::Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    if dir.join("SoapySDR.dll").exists()
        || dir.join("SoapySDRUtil.exe").exists()
        || dir.join("SoapySDRUtil").exists()
        || dir.join("libSoapySDR.so").exists()
        || dir.join("libSoapySDR.dylib").exists()
    {
        return true;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.starts_with("libSoapySDR.so.") {
                    return true;
                }
            }
        }
    }
    false
}

fn scan_all_soapy_installations(current_active: Option<&str>) -> Vec<crate::ui::desktop_nav::SoapyInstallation> {
    let mut results = Vec::new();

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut seen = std::collections::HashSet::new();
        let mut candidates: Vec<(std::path::PathBuf, &'static str)> = Vec::new();

        #[cfg(target_os = "windows")]
        {
            if let Ok(pothos_root) = std::env::var("POTHOS_ROOT") {
                candidates.push((std::path::PathBuf::from(pothos_root).join("bin"), "PothosSDR (Variable POTHOS_ROOT)"));
            }
            if let Ok(pf) = std::env::var("ProgramFiles") {
                candidates.push((std::path::PathBuf::from(pf).join("PothosSDR").join("bin"), "PothosSDR (Oficial 64-bit)"));
            }
            if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
                candidates.push((std::path::PathBuf::from(pf86).join("PothosSDR").join("bin"), "PothosSDR (Oficial 32-bit)"));
            }

            if let Ok(userprofile) = std::env::var("USERPROFILE") {
                let up = std::path::PathBuf::from(userprofile);
                candidates.push((up.join("radioconda").join("Library").join("bin"), "Radioconda (Usuario - Recomendado)"));
                candidates.push((up.join("miniconda3").join("Library").join("bin"), "Miniconda (Usuario)"));
                candidates.push((up.join("anaconda3").join("Library").join("bin"), "Anaconda (Usuario)"));
                candidates.push((up.join("PothosSDR").join("bin"), "PothosSDR (Usuario)"));
            }

            candidates.push((std::path::PathBuf::from(r"C:\Program Files\PothosSDR\bin"), "PothosSDR (C:\\Program Files)"));
            candidates.push((std::path::PathBuf::from(r"C:\Program Files (x86)\PothosSDR\bin"), "PothosSDR (32-bit)"));
            candidates.push((std::path::PathBuf::from(r"C:\PothosSDR\bin"), "PothosSDR (Raíz C:)"));
            candidates.push((std::path::PathBuf::from(r"D:\Program Files\PothosSDR\bin"), "PothosSDR (D:\\Program Files)"));
            candidates.push((std::path::PathBuf::from(r"D:\PothosSDR\bin"), "PothosSDR (Raíz D:)"));
            candidates.push((std::path::PathBuf::from(r"C:\radioconda\Library\bin"), "Radioconda (Raíz C:)"));
            candidates.push((std::path::PathBuf::from(r"D:\radioconda\Library\bin"), "Radioconda (Raíz D:)"));
            candidates.push((std::path::PathBuf::from(r"C:\miniconda3\Library\bin"), "Conda (Raíz C:)"));
            candidates.push((std::path::PathBuf::from(r"C:\anaconda3\Library\bin"), "Anaconda (Raíz C:)"));
        }

        #[cfg(not(target_os = "windows"))]
        {
            if let Ok(appdir) = std::env::var("APPDIR") {
                candidates.push((
                    std::path::PathBuf::from(appdir).join("usr").join("lib"),
                    "AppImage - Integrado (Portable)",
                ));
            }
            if let Ok(home) = std::env::var("HOME") {
                let home_path = std::path::PathBuf::from(home);
                candidates.push((home_path.join("radioconda").join("lib"), "Radioconda - Bibliotecas (~/radioconda/lib)"));
                candidates.push((home_path.join("miniconda3").join("lib"), "Miniconda - Bibliotecas (~/miniconda3/lib)"));
                candidates.push((home_path.join("anaconda3").join("lib"), "Anaconda - Bibliotecas (~/anaconda3/lib)"));
                candidates.push((home_path.join(".local").join("lib"), "Usuario - Bibliotecas (~/.local/lib)"));
            }
            candidates.push((std::path::PathBuf::from("/usr/lib64"), "Sistema - Bibliotecas (/usr/lib64)"));
            candidates.push((std::path::PathBuf::from("/usr/lib/x86_64-linux-gnu"), "Sistema - Bibliotecas (x86_64-linux-gnu)"));
            candidates.push((std::path::PathBuf::from("/usr/lib/aarch64-linux-gnu"), "Sistema - Bibliotecas (aarch64-linux-gnu)"));
            candidates.push((std::path::PathBuf::from("/usr/lib"), "Sistema - Bibliotecas (/usr/lib)"));
            candidates.push((std::path::PathBuf::from("/usr/local/lib64"), "Local - Bibliotecas (/usr/local/lib64)"));
            candidates.push((std::path::PathBuf::from("/usr/local/lib"), "Local - Bibliotecas (/usr/local/lib)"));
            candidates.push((std::path::PathBuf::from("/opt/radioconda/lib"), "Radioconda - Bibliotecas (/opt/radioconda/lib)"));
            candidates.push((std::path::PathBuf::from("/opt/homebrew/lib"), "Homebrew - Bibliotecas (/opt/homebrew/lib)"));
        }

        // Inspeccionar el PATH global de forma multiplataforma
        if let Some(path_var) = std::env::var_os("PATH") {
            for entry in std::env::split_paths(&path_var) {
                let lower = entry.display().to_string().to_lowercase();
                if lower.contains("pothos") {
                    candidates.push((entry, "PothosSDR (Detectado en PATH)"));
                } else if lower.contains("radioconda") {
                    candidates.push((entry, "Radioconda (Detectado en PATH)"));
                } else if lower.contains("conda") {
                    candidates.push((entry, "Conda / Soapy (Detectado en PATH)"));
                }
            }
        }

        for (mut p, flavor) in candidates {
            if !dir_has_soapy_binaries(&p) {
                if dir_has_soapy_binaries(&p.join("Library").join("bin")) {
                    p = p.join("Library").join("bin");
                } else if dir_has_soapy_binaries(&p.join("bin")) {
                    p = p.join("bin");
                } else if dir_has_soapy_binaries(&p.join("lib")) {
                    p = p.join("lib");
                }
            }

            if dir_has_soapy_binaries(&p) {
                let p_str = p.display().to_string();
                let norm = if cfg!(target_os = "windows") {
                    p_str.to_lowercase().replace('/', "\\")
                } else {
                    p_str.clone()
                };
                if seen.insert(norm) {
                    let is_active = if let Some(active) = current_active {
                        if cfg!(target_os = "windows") {
                            active.trim().eq_ignore_ascii_case(&p_str)
                        } else {
                            active.trim() == p_str
                        }
                    } else {
                        results.is_empty()
                    };

                    results.push(crate::ui::desktop_nav::SoapyInstallation {
                        name: flavor.to_string(),
                        path: p_str,
                        is_active,
                    });
                }
            }
        }
    }

    results
}

fn test_soapy_detection(path_input: &str) -> (String, bool) {
    let trimmed = path_input.trim();
    if trimmed.is_empty() {
        return ("Ingresa una ruta primero.".to_string(), false);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut p = std::path::PathBuf::from(trimmed);
        if !p.exists() || !p.is_dir() {
            return (format!("La ruta especificada no existe o no es una carpeta: {}", trimmed), false);
        }

        if !dir_has_soapy_binaries(&p) {
            if dir_has_soapy_binaries(&p.join("Library").join("bin")) {
                p = p.join("Library").join("bin");
            } else if dir_has_soapy_binaries(&p.join("bin")) {
                p = p.join("bin");
            } else if dir_has_soapy_binaries(&p.join("lib")) {
                p = p.join("lib");
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let has_lib = p.join("libSoapySDR.so").exists()
                || p.join("libSoapySDR.dylib").exists()
                || p.join("SoapySDR").is_dir()
                || std::fs::read_dir(&p)
                    .map(|entries| entries.flatten().any(|e| {
                        e.file_name().to_str().is_some_and(|n| n.starts_with("libSoapySDR.so."))
                    }))
                    .unwrap_or(false);

            if !has_lib && p.join("SoapySDRUtil").exists() {
                return (format!(
                    "Aviso: '{}' solo contiene la herramienta 'SoapySDRUtil', no las bibliotecas ni módulos. En Linux debes indicar la carpeta de bibliotecas (ej. '/usr/lib64' o '~/radioconda/lib').",
                    p.display()
                ), false);
            }
        }

        if dir_has_soapy_binaries(&p) {
            let resolved_str = p.display().to_string();
            if let Some(current_path) = std::env::var_os("PATH") {
                let mut paths: Vec<std::path::PathBuf> = std::env::split_paths(&current_path)
                    .filter(|item| item != &p)
                    .collect();
                paths.insert(0, p.clone());
                if let Ok(new_path) = std::env::join_paths(paths) {
                    std::env::set_var("PATH", new_path);
                }
            }
            (format!("¡Éxito! SoapySDR detectado en: {} (Binarios encontrados y vinculados correctamente)", resolved_str), true)
        } else if cfg!(target_os = "windows") {
            (format!("Aviso: No se encontraron 'SoapySDR.dll' ni 'SoapySDRUtil.exe' en la carpeta indicada ({}). Verifica que sea la carpeta bin (ej. 'PothosSDR\\bin' o 'radioconda\\Library\\bin').", trimmed), false)
        } else {
            (format!("Aviso: No se encontraron 'libSoapySDR.so' ni 'SoapySDRUtil' en la carpeta indicada ({}). Verifica que sea una ruta válida (ej. '/usr/lib/x86_64-linux-gnu' o '~/radioconda/lib').", trimmed), false)
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        ("La detección de SoapySDR local no aplica en entorno WebAssembly.".to_string(), true)
    }
}
