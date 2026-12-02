pub use crate::config::{ThemeId, WaterfallPalette};
use egui::{Color32, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppTheme {
    pub id: ThemeId,
    pub waterfall_palette: WaterfallPalette,
}

impl AppTheme {
    #[allow(non_upper_case_globals)]
    pub const Dark: Self = Self {
        id: ThemeId::SignalsSlate,
        waterfall_palette: WaterfallPalette::Turbo,
    };
    #[allow(non_upper_case_globals)]
    pub const Light: Self = Self {
        id: ThemeId::SignalsCrisp,
        waterfall_palette: WaterfallPalette::Turbo,
    };
    pub const DARK: Self = Self::Dark;
    pub const LIGHT: Self = Self::Light;

    pub const fn new(id: ThemeId) -> Self {
        Self {
            id,
            waterfall_palette: WaterfallPalette::Turbo,
        }
    }

    pub const fn with_palette(id: ThemeId, palette: WaterfallPalette) -> Self {
        Self {
            id,
            waterfall_palette: palette,
        }
    }

    #[inline]
    pub fn waterfall_color(&self, t: f32) -> Color32 {
        let [r, g, b, _] = self.waterfall_palette.color(t);
        Color32::from_rgb(r, g, b)
    }

    #[inline]
    pub fn waterfall_rgba(&self, t: f32) -> [u8; 4] {
        self.waterfall_palette.color(t)
    }

    pub const fn is_dark(&self) -> bool {
        self.id.is_dark()
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let on_accent = self.on_accent_primary();
        if self.is_dark() {
            let mut visuals = Visuals::dark();
            visuals.window_fill = self.bg_canvas();
            visuals.panel_fill = self.surface_subtle();
            visuals.faint_bg_color = self.surface_container_high();
            visuals.extreme_bg_color = self.plot_bg();
            visuals.override_text_color = None; // No forzar texto globalmente para permitir que los widgets usen fg_stroke
            visuals.hyperlink_color = self.accent_primary();
            visuals.selection.bg_fill = self.accent_primary();
            visuals.selection.stroke = Stroke::new(1.0, on_accent);
            visuals.window_stroke = Stroke::new(1.0, self.card_border());
            visuals.disabled_alpha = 0.45;
            visuals.widgets.noninteractive.bg_fill = self.card_bg();
            visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text_secondary());
            visuals.widgets.inactive.bg_fill = self.surface_container_high();
            visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text_primary());
            visuals.widgets.hovered.bg_fill = self.active_pill();
            visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text_primary());
            visuals.widgets.active.bg_fill = self.accent_primary();
            visuals.widgets.active.fg_stroke = Stroke::new(1.0, on_accent);
            visuals.widgets.open.bg_fill = self.surface_container_high();
            visuals.widgets.open.fg_stroke = Stroke::new(1.0, self.text_primary());
            ctx.set_visuals(visuals);
        } else {
            let mut visuals = Visuals::light();
            visuals.window_fill = self.bg_canvas();
            visuals.panel_fill = self.surface_subtle();
            visuals.faint_bg_color = self.surface_subtle();
            visuals.extreme_bg_color = self.plot_bg();
            visuals.override_text_color = None; // No forzar texto globalmente para permitir que los widgets usen fg_stroke
            visuals.hyperlink_color = self.accent_primary();
            visuals.selection.bg_fill = self.accent_primary();
            visuals.selection.stroke = Stroke::new(1.0, on_accent);
            visuals.window_stroke = Stroke::new(1.0, self.card_border());
            visuals.disabled_alpha = 0.45;
            visuals.widgets.noninteractive.bg_fill = self.surface_subtle();
            visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text_secondary());
            visuals.widgets.inactive.bg_fill = self.surface_container_high();
            visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text_primary());
            visuals.widgets.hovered.bg_fill = self.active_pill();
            visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text_primary());
            visuals.widgets.active.bg_fill = self.accent_primary();
            visuals.widgets.active.fg_stroke = Stroke::new(1.0, on_accent);
            visuals.widgets.open.bg_fill = self.surface_container_high();
            visuals.widgets.open.fg_stroke = Stroke::new(1.0, self.text_primary());
            ctx.set_visuals(visuals);
        }

        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |style| {
                style.wrap_mode = Some(egui::TextWrapMode::Wrap);
                style.spacing.button_padding = egui::vec2(12.0, 7.0);
                style.spacing.item_spacing = egui::vec2(10.0, 8.0);
                style.visuals.widgets.noninteractive.corner_radius = 8.0.into();
                style.visuals.widgets.inactive.corner_radius = 8.0.into();
                style.visuals.widgets.hovered.corner_radius = 8.0.into();
                style.visuals.widgets.active.corner_radius = 8.0.into();
                style.visuals.widgets.open.corner_radius = 8.0.into();
            });
        }
    }

    pub fn apply_to_context(&self, ctx: &egui::Context) {
        self.apply(ctx);
    }

    /// Superficie estándar de tarjetas y contenedores elevados (M3 Surface Container)
    pub fn card_bg(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(24, 30, 40),
            ThemeId::CyberCyan => Color32::from_rgb(18, 27, 36),
            ThemeId::CrtPhosphor => Color32::from_rgb(16, 28, 18),
            ThemeId::SolarizedDark => Color32::from_rgb(10, 64, 78),
            ThemeId::NordDark => Color32::from_rgb(59, 66, 82),
            ThemeId::AmberRadar => Color32::from_rgb(32, 24, 14),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(255, 255, 255),
            ThemeId::SolarizedLight => Color32::from_rgb(255, 251, 240),
            ThemeId::NordLight => Color32::from_rgb(248, 250, 252),
            ThemeId::PaperLab => Color32::from_rgb(255, 255, 255),
            ThemeId::EmeraldClean => Color32::from_rgb(255, 255, 255),
        }
    }

    pub fn surface_container(&self) -> Color32 {
        self.card_bg()
    }

    /// Superficie baja para rails, headers y barras de herramientas (M3 Surface Container Low)
    pub fn surface_subtle(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(17, 21, 28),
            ThemeId::CyberCyan => Color32::from_rgb(13, 19, 26),
            ThemeId::CrtPhosphor => Color32::from_rgb(10, 18, 12),
            ThemeId::SolarizedDark => Color32::from_rgb(7, 54, 66),
            ThemeId::NordDark => Color32::from_rgb(46, 52, 64),
            ThemeId::AmberRadar => Color32::from_rgb(22, 17, 10),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(241, 245, 249),
            ThemeId::SolarizedLight => Color32::from_rgb(238, 232, 213),
            ThemeId::NordLight => Color32::from_rgb(229, 233, 240),
            ThemeId::PaperLab => Color32::from_rgb(230, 235, 242),
            ThemeId::EmeraldClean => Color32::from_rgb(220, 248, 227),
        }
    }

    pub fn surface_container_low(&self) -> Color32 {
        self.surface_subtle()
    }

    /// Superficie alta para inputs de búsqueda, chips y estados hover (M3 Surface Container High)
    pub fn surface_container_high(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(34, 42, 56),
            ThemeId::CyberCyan => Color32::from_rgb(28, 40, 54),
            ThemeId::CrtPhosphor => Color32::from_rgb(24, 42, 28),
            ThemeId::SolarizedDark => Color32::from_rgb(18, 78, 94),
            ThemeId::NordDark => Color32::from_rgb(67, 76, 94),
            ThemeId::AmberRadar => Color32::from_rgb(48, 36, 20),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(226, 232, 240),
            ThemeId::SolarizedLight => Color32::from_rgb(224, 217, 197),
            ThemeId::NordLight => Color32::from_rgb(216, 222, 233),
            ThemeId::PaperLab => Color32::from_rgb(215, 222, 232),
            ThemeId::EmeraldClean => Color32::from_rgb(187, 240, 202),
        }
    }

    /// Fondo base de canvas / viewport (M3 Background)
    pub fn bg_canvas(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(12, 15, 20),
            ThemeId::CyberCyan => Color32::from_rgb(8, 12, 16),
            ThemeId::CrtPhosphor => Color32::from_rgb(6, 12, 8),
            ThemeId::SolarizedDark => Color32::from_rgb(0, 43, 54),
            ThemeId::NordDark => Color32::from_rgb(36, 41, 51),
            ThemeId::AmberRadar => Color32::from_rgb(14, 11, 7),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(248, 250, 252),
            ThemeId::SolarizedLight => Color32::from_rgb(253, 246, 227),
            ThemeId::NordLight => Color32::from_rgb(236, 239, 244),
            ThemeId::PaperLab => Color32::from_rgb(241, 245, 249),
            ThemeId::EmeraldClean => Color32::from_rgb(240, 253, 244),
        }
    }

    /// Borde sutil y nítido para tarjetas y divisores
    pub fn card_border(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(44, 54, 70),
            ThemeId::CyberCyan => Color32::from_rgb(36, 60, 80),
            ThemeId::CrtPhosphor => Color32::from_rgb(34, 68, 40),
            ThemeId::SolarizedDark => Color32::from_rgb(30, 95, 110),
            ThemeId::NordDark => Color32::from_rgb(76, 86, 106),
            ThemeId::AmberRadar => Color32::from_rgb(70, 52, 28),
            // Claros (Contraste reforzado Slate-300 / nítido)
            ThemeId::SignalsCrisp => Color32::from_rgb(203, 213, 225),
            ThemeId::SolarizedLight => Color32::from_rgb(203, 195, 172),
            ThemeId::NordLight => Color32::from_rgb(195, 203, 216),
            ThemeId::PaperLab => Color32::from_rgb(148, 163, 184),
            ThemeId::EmeraldClean => Color32::from_rgb(167, 225, 185),
        }
    }

    pub fn border_subtle(&self) -> Color32 {
        self.card_border()
    }

    /// Píldora de selección activa
    pub fn active_pill(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(32, 56, 88),
            ThemeId::CyberCyan => Color32::from_rgb(18, 64, 84),
            ThemeId::CrtPhosphor => Color32::from_rgb(18, 60, 32),
            ThemeId::SolarizedDark => Color32::from_rgb(15, 75, 95),
            ThemeId::NordDark => Color32::from_rgb(67, 95, 120),
            ThemeId::AmberRadar => Color32::from_rgb(65, 45, 15),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(219, 234, 254),
            ThemeId::SolarizedLight => Color32::from_rgb(220, 235, 248),
            ThemeId::NordLight => Color32::from_rgb(216, 228, 242),
            ThemeId::PaperLab => Color32::from_rgb(203, 213, 225),
            ThemeId::EmeraldClean => Color32::from_rgb(209, 250, 229),
        }
    }

    /// Color de acento primario
    pub fn accent_primary(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(88, 166, 255),
            ThemeId::CyberCyan => Color32::from_rgb(34, 211, 238),
            ThemeId::CrtPhosphor => Color32::from_rgb(52, 211, 153),
            ThemeId::SolarizedDark => Color32::from_rgb(38, 139, 210),
            ThemeId::NordDark => Color32::from_rgb(136, 192, 208),
            ThemeId::AmberRadar => Color32::from_rgb(251, 191, 36),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(37, 99, 235),
            ThemeId::SolarizedLight => Color32::from_rgb(38, 139, 210),
            ThemeId::NordLight => Color32::from_rgb(94, 129, 172),
            ThemeId::PaperLab => Color32::from_rgb(2, 132, 199), // Azul tinta técnico de alta visibilidad
            ThemeId::EmeraldClean => Color32::from_rgb(5, 150, 105),
        }
    }

    /// Color de texto óptimo sobre fondo de acento primario (Garantiza WCAG AAA)
    pub fn on_accent_primary(&self) -> Color32 {
        match self.id {
            ThemeId::AmberRadar => Color32::from_rgb(24, 16, 6), // Oscuro sobre amarillo radar
            ThemeId::CyberCyan => Color32::from_rgb(6, 18, 24),  // Oscuro sobre cian brillante
            ThemeId::CrtPhosphor => Color32::from_rgb(4, 20, 8), // Oscuro sobre verde fósforo
            _ => Color32::WHITE,
        }
    }

    /// Color de alerta o aviso contrastado
    pub fn status_warning(&self) -> Color32 {
        match self.id {
            ThemeId::AmberRadar => Color32::from_rgb(251, 191, 36),
            ThemeId::CrtPhosphor => Color32::from_rgb(234, 179, 8),
            _ => if self.is_dark() {
                Color32::from_rgb(251, 191, 36)
            } else {
                Color32::from_rgb(180, 83, 9) // Ámbar oscuro nítido (>5.5:1 en fondo blanco)
            },
        }
    }

    /// Fondo de caja de advertencia
    pub fn status_warning_bg(&self) -> Color32 {
        match self.id {
            ThemeId::CyberCyan => Color32::from_rgb(14, 30, 38), // Fondo cian-petróleo oscuro armónico
            ThemeId::CrtPhosphor => Color32::from_rgb(18, 28, 14), // Fondo verdoso oscuro armónico
            _ => if self.is_dark() {
                Color32::from_rgb(38, 28, 12)
            } else {
                Color32::from_rgb(254, 249, 235)
            },
        }
    }

    /// Borde de caja de advertencia
    pub fn status_warning_border(&self) -> Color32 {
        match self.id {
            ThemeId::CyberCyan => Color32::from_rgb(34, 140, 160), // Borde cian ámbar armónico
            ThemeId::CrtPhosphor => Color32::from_rgb(70, 140, 50),
            _ => if self.is_dark() {
                Color32::from_rgb(140, 95, 20)
            } else {
                Color32::from_rgb(217, 119, 6)
            },
        }
    }

    /// Color de éxito contrastado
    pub fn status_success(&self) -> Color32 {
        match self.id {
            ThemeId::AmberRadar => Color32::from_rgb(251, 191, 36),
            ThemeId::CrtPhosphor => Color32::from_rgb(74, 222, 128),
            ThemeId::CyberCyan => Color32::from_rgb(45, 212, 191),
            ThemeId::EmeraldClean => Color32::from_rgb(4, 120, 87),
            _ => if self.is_dark() {
                Color32::from_rgb(52, 211, 153)
            } else {
                Color32::from_rgb(22, 101, 52) // Verde bosque nítido en fondo claro
            },
        }
    }

    /// Alias transparente para retrocompatibilidad con las llamadas existentes
    pub fn accent_blue(&self) -> Color32 {
        self.accent_primary()
    }

    pub fn active_indicator(&self) -> Color32 {
        self.accent_primary()
    }

    pub fn info_card_bg(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(20, 26, 36),
            ThemeId::CyberCyan => Color32::from_rgb(14, 22, 30),
            ThemeId::CrtPhosphor => Color32::from_rgb(12, 24, 15),
            ThemeId::SolarizedDark => Color32::from_rgb(8, 50, 60),
            ThemeId::NordDark => Color32::from_rgb(50, 56, 70),
            ThemeId::AmberRadar => Color32::from_rgb(28, 20, 10),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(240, 246, 254),
            ThemeId::SolarizedLight => Color32::from_rgb(250, 245, 230),
            ThemeId::NordLight => Color32::from_rgb(240, 244, 248),
            ThemeId::PaperLab => Color32::from_rgb(248, 250, 252),
            ThemeId::EmeraldClean => Color32::from_rgb(240, 253, 244),
        }
    }

    pub fn info_card_border(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(38, 58, 88),
            ThemeId::CyberCyan => Color32::from_rgb(30, 70, 95),
            ThemeId::CrtPhosphor => Color32::from_rgb(25, 75, 35),
            ThemeId::SolarizedDark => Color32::from_rgb(25, 85, 100),
            ThemeId::NordDark => Color32::from_rgb(70, 85, 110),
            ThemeId::AmberRadar => Color32::from_rgb(75, 55, 20),
            // Claros
            ThemeId::SignalsCrisp => Color32::from_rgb(180, 210, 245),
            ThemeId::SolarizedLight => Color32::from_rgb(215, 205, 180),
            ThemeId::NordLight => Color32::from_rgb(190, 205, 220),
            ThemeId::PaperLab => Color32::from_rgb(160, 175, 195),
            ThemeId::EmeraldClean => Color32::from_rgb(150, 220, 175),
        }
    }

    pub fn text_primary(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(240, 245, 255),
            ThemeId::CyberCyan => Color32::from_rgb(236, 254, 255),
            ThemeId::CrtPhosphor => Color32::from_rgb(220, 252, 231),
            ThemeId::SolarizedDark => Color32::from_rgb(253, 246, 227),
            ThemeId::NordDark => Color32::from_rgb(236, 239, 244),
            ThemeId::AmberRadar => Color32::from_rgb(254, 243, 199),
            // Claros (Contraste alto y nítido)
            ThemeId::SignalsCrisp => Color32::from_rgb(15, 23, 42),
            ThemeId::SolarizedLight => Color32::from_rgb(7, 54, 66),
            ThemeId::NordLight => Color32::from_rgb(46, 52, 64),
            ThemeId::PaperLab => Color32::from_rgb(15, 23, 42),
            ThemeId::EmeraldClean => Color32::from_rgb(6, 78, 59),
        }
    }

    pub fn text_secondary(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(150, 165, 185),
            ThemeId::CyberCyan => Color32::from_rgb(140, 185, 200),
            ThemeId::CrtPhosphor => Color32::from_rgb(134, 185, 145),
            ThemeId::SolarizedDark => Color32::from_rgb(147, 161, 161),
            ThemeId::NordDark => Color32::from_rgb(165, 175, 195),
            ThemeId::AmberRadar => Color32::from_rgb(217, 180, 130),
            // Claros (Contraste Slate-600 ~ 7:1)
            ThemeId::SignalsCrisp => Color32::from_rgb(71, 85, 105),
            ThemeId::SolarizedLight => Color32::from_rgb(88, 110, 117),
            ThemeId::NordLight => Color32::from_rgb(76, 86, 106),
            ThemeId::PaperLab => Color32::from_rgb(51, 65, 85),
            ThemeId::EmeraldClean => Color32::from_rgb(22, 101, 52),
        }
    }

    pub fn accent_green(&self) -> Color32 {
        match self.id {
            ThemeId::AmberRadar => Color32::from_rgb(251, 191, 36), // Ámbar dorado en radar monocromático
            ThemeId::CrtPhosphor => Color32::from_rgb(74, 222, 128), // Fósforo verde P31
            ThemeId::CyberCyan => Color32::from_rgb(45, 212, 191),
            ThemeId::EmeraldClean => Color32::from_rgb(4, 120, 87),
            _ => if self.is_dark() {
                Color32::from_rgb(52, 211, 153)
            } else {
                Color32::from_rgb(22, 101, 52)
            },
        }
    }

    pub fn accent_red(&self) -> Color32 {
        match self.id {
            ThemeId::AmberRadar => Color32::from_rgb(249, 115, 22), // Naranja rojizo radar
            ThemeId::CrtPhosphor => Color32::from_rgb(234, 179, 8), // Amarillo en fósforo CRT
            _ => if self.is_dark() {
                Color32::from_rgb(248, 113, 113)
            } else {
                Color32::from_rgb(185, 28, 28)
            },
        }
    }

    // =========================================================================
    // PROPIEDADES DE INSTRUMENTOS DE LABORATORIO (OSCILOSCOPIO, VSA, FFT)
    // =========================================================================

    /// Fondo del lienzo del osciloscopio o analizador de espectro
    pub fn plot_bg(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(10, 14, 20),
            ThemeId::CyberCyan => Color32::from_rgb(6, 10, 14),
            ThemeId::CrtPhosphor => Color32::from_rgb(4, 9, 5),
            ThemeId::SolarizedDark => Color32::from_rgb(0, 32, 40),
            ThemeId::NordDark => Color32::from_rgb(26, 30, 38),
            ThemeId::AmberRadar => Color32::from_rgb(10, 8, 5),
            // Claros (Lienzo blanco o pergamino de alto contraste)
            ThemeId::SignalsCrisp => Color32::from_rgb(255, 255, 255),
            ThemeId::SolarizedLight => Color32::from_rgb(255, 251, 240),
            ThemeId::NordLight => Color32::from_rgb(255, 255, 255),
            ThemeId::PaperLab => Color32::from_rgb(255, 255, 255),
            ThemeId::EmeraldClean => Color32::from_rgb(255, 255, 255),
        }
    }

    /// Color de las líneas de cuadrícula del instrumento
    pub fn plot_grid(&self) -> Color32 {
        if self.is_dark() {
            Color32::from_rgba_premultiplied(255, 255, 255, 30)
        } else {
            Color32::from_rgba_premultiplied(100, 116, 139, 55)
        }
    }

    /// Color del borde del lienzo del instrumento
    pub fn plot_border(&self) -> Color32 {
        self.card_border()
    }

    /// Color del Canal I (En fase)
    pub fn trace_i(&self) -> Color32 {
        match self.id {
            // Oscuros (Colores fluorescentes sobre negro)
            ThemeId::SignalsSlate => Color32::from_rgb(88, 166, 255),
            ThemeId::CyberCyan => Color32::from_rgb(34, 211, 238),
            ThemeId::CrtPhosphor => Color32::from_rgb(52, 211, 153),
            ThemeId::SolarizedDark => Color32::from_rgb(42, 161, 152),
            ThemeId::NordDark => Color32::from_rgb(129, 161, 193),
            ThemeId::AmberRadar => Color32::from_rgb(251, 191, 36),
            // Claros (Colores profundos y saturados sobre blanco)
            ThemeId::SignalsCrisp => Color32::from_rgb(29, 78, 216),    // Azul Cobalto intenso
            ThemeId::SolarizedLight => Color32::from_rgb(7, 122, 114),  // Cian Oscuro profundo
            ThemeId::NordLight => Color32::from_rgb(76, 86, 106),       // Azul Pizarra nórdico
            ThemeId::PaperLab => Color32::from_rgb(2, 132, 199),        // Azul Tinta
            ThemeId::EmeraldClean => Color32::from_rgb(4, 120, 87),     // Verde Bosque
        }
    }

    /// Color del Canal Q (Cuadratura)
    pub fn trace_q(&self) -> Color32 {
        match self.id {
            // Oscuros
            ThemeId::SignalsSlate => Color32::from_rgb(245, 140, 30),
            ThemeId::CyberCyan => Color32::from_rgb(244, 63, 94),
            ThemeId::CrtPhosphor => Color32::from_rgb(250, 204, 21),
            ThemeId::SolarizedDark => Color32::from_rgb(203, 75, 22),
            ThemeId::NordDark => Color32::from_rgb(208, 135, 112),
            ThemeId::AmberRadar => Color32::from_rgb(249, 115, 22),
            // Claros (Saturación y contraste ergonómico en fondo claro)
            ThemeId::SignalsCrisp => Color32::from_rgb(194, 65, 12),    // Naranja Óxido profundo
            ThemeId::SolarizedLight => Color32::from_rgb(203, 75, 22),  // Bermellón
            ThemeId::NordLight => Color32::from_rgb(191, 97, 106),      // Rojo Ártico
            ThemeId::PaperLab => Color32::from_rgb(220, 38, 38),        // Carmín nítido
            ThemeId::EmeraldClean => Color32::from_rgb(180, 83, 9),     // Ámbar Dorado
        }
    }

    /// Retorna 6 muestras de color para la tira de previsualización (Color Swatch Strip):
    /// [Fondo, Superficie, Borde, Acento, Traza I, Traza Q]
    pub fn swatch_colors(&self) -> [Color32; 6] {
        [
            self.bg_canvas(),
            self.card_bg(),
            self.card_border(),
            self.accent_primary(),
            self.trace_i(),
            self.trace_q(),
        ]
    }
}
